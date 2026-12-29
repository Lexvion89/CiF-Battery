use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cif_core::config;
use cif_core::model::{AppConfig, BatterySample, Language};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MsgWaitForMultipleObjectsEx, PeekMessageW, TranslateMessage, MSG,
    MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT,
};

use crate::platform;
use crate::platform::windows::{current_on_ac, AlarmState, WindowsToastNotifier};
use crate::polling::PollRunner;
use crate::unix_now;

struct TrayLabels {
    stop_alarm: &'static str,
    stop_alarm_active: &'static str,
    open_dashboard: &'static str,
    snooze: &'static str,
    cancel_snooze: &'static str,
    toggle_lang: &'static str,
    exit: &'static str,
}

fn labels(lang: Language) -> TrayLabels {
    match lang {
        Language::Id => TrayLabels {
            stop_alarm: "Matikan Alarm",
            stop_alarm_active: "Matikan Alarm (Aktif!)",
            open_dashboard: "Buka Dashboard",
            snooze: "Jeda Notifikasi 1 Jam",
            cancel_snooze: "Batalkan Jeda Notifikasi",
            toggle_lang: "Bahasa: ID → EN",
            exit: "Keluar",
        },
        Language::En => TrayLabels {
            stop_alarm: "Stop Alarm",
            stop_alarm_active: "Stop Alarm (Ringing!)",
            open_dashboard: "Open Dashboard",
            snooze: "Snooze Alerts 1 Hour",
            cancel_snooze: "Cancel Snooze",
            toggle_lang: "Language: EN → ID",
            exit: "Exit",
        },
    }
}

fn format_status(sample: Option<&BatterySample>, lang: Language) -> String {
    match (sample, lang) {
        (Some(s), Language::Id) => {
            let state = if s.is_charging {
                "Mengisi"
            } else if s.on_ac {
                "Terhubung AC"
            } else {
                "Baterai"
            };
            format!("Baterai: {}% ({})", s.percent, state)
        }
        (Some(s), Language::En) => {
            let state = if s.is_charging {
                "Charging"
            } else if s.on_ac {
                "Plugged In"
            } else {
                "On Battery"
            };
            format!("Battery: {}% ({})", s.percent, state)
        }
        (None, Language::Id) => "Baterai: Membaca...".to_string(),
        (None, Language::En) => "Battery: Reading...".to_string(),
    }
}

fn build_battery_icon() -> Option<Icon> {
    // Minimal 16x16 RGBA battery badge so the tray works standalone without external .ico files.
    let (w, h) = (16usize, 16usize);
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) * 4;
            let cap = (2..=4).contains(&y) && (6..=9).contains(&x);
            let border = ((y == 4 || y == 14) && (4..=11).contains(&x))
                || ((x == 4 || x == 11) && (4..=14).contains(&y));
            let fill = (6..=12).contains(&y) && (6..=9).contains(&x);

            if cap || border {
                rgba[idx..idx + 4].copy_from_slice(&[235, 240, 245, 255]);
            } else if fill {
                rgba[idx..idx + 4].copy_from_slice(&[52, 211, 153, 255]);
            }
        }
    }
    Icon::from_rgba(rgba, w as u32, h as u32).ok()
}

fn dashboard_executable() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("cif-dashboard.exe");
            if sibling.exists() {
                return sibling;
            }
        }
    }
    PathBuf::from("cif-dashboard.exe")
}

fn launch_dashboard(child: &mut Option<Child>) {
    if let Some(proc_handle) = child.as_mut() {
        if matches!(proc_handle.try_wait(), Ok(None)) {
            return;
        }
    }
    let exe = dashboard_executable();
    match Command::new(&exe).spawn() {
        Ok(handle) => *child = Some(handle),
        Err(err) => {
            tracing::warn!(path = %exe.display(), error = %err, "failed to launch dashboard")
        }
    }
}

struct TrayMenuHandles {
    status_item: MenuItem,
    stop_alarm_item: MenuItem,
    open_item: MenuItem,
    snooze_item: MenuItem,
    lang_item: MenuItem,
    exit_item: MenuItem,
    stop_alarm_id: MenuId,
    open_id: MenuId,
    snooze_id: MenuId,
    lang_id: MenuId,
    exit_id: MenuId,
}

fn create_tray(cfg: &AppConfig) -> Option<(TrayIcon, TrayMenuHandles)> {
    let lbl = labels(cfg.language);
    let status_item = MenuItem::new(format_status(None, cfg.language), false, None);
    let stop_alarm_item = MenuItem::new(lbl.stop_alarm, false, None);
    let open_item = MenuItem::new(lbl.open_dashboard, true, None);
    let snooze_item = MenuItem::new(lbl.snooze, true, None);
    let lang_item = MenuItem::new(lbl.toggle_lang, true, None);
    let exit_item = MenuItem::new(lbl.exit, true, None);

    let stop_alarm_id = stop_alarm_item.id().clone();
    let open_id = open_item.id().clone();
    let snooze_id = snooze_item.id().clone();
    let lang_id = lang_item.id().clone();
    let exit_id = exit_item.id().clone();

    let menu = Menu::new();
    let _ = menu.append_items(&[
        &status_item,
        &PredefinedMenuItem::separator(),
        &stop_alarm_item,
        &open_item,
        &snooze_item,
        &lang_item,
        &PredefinedMenuItem::separator(),
        &exit_item,
    ]);

    let mut builder = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("CiF Battery");
    if let Some(icon) = build_battery_icon() {
        builder = builder.with_icon(icon);
    }

    let tray = match builder.build() {
        Ok(t) => t,
        Err(err) => {
            tracing::error!(error = %err, "failed to build system tray icon");
            return None;
        }
    };

    Some((
        tray,
        TrayMenuHandles {
            status_item,
            stop_alarm_item,
            open_item,
            snooze_item,
            lang_item,
            exit_item,
            stop_alarm_id,
            open_id,
            snooze_id,
            lang_id,
            exit_id,
        },
    ))
}

fn sync_autostart(enabled: bool) {
    let Ok(exe) = std::env::current_exe() else {
        tracing::warn!("failed to resolve current_exe for auto-start");
        return;
    };
    if let Err(err) = config::sync_autostart(enabled, &exe) {
        tracing::warn!(error = %err, enabled, "failed to update HKCU auto-start entry");
    }
}

fn refresh_labels(
    handles: &TrayMenuHandles,
    tray: &TrayIcon,
    sample: Option<&BatterySample>,
    lang: Language,
    snoozed: bool,
    ringing: bool,
) {
    let lbl = labels(lang);
    let status_text = format_status(sample, lang);
    handles.status_item.set_text(&status_text);
    handles.stop_alarm_item.set_text(if ringing {
        lbl.stop_alarm_active
    } else {
        lbl.stop_alarm
    });
    handles.stop_alarm_item.set_enabled(ringing);
    handles.open_item.set_text(lbl.open_dashboard);
    handles.snooze_item.set_text(if snoozed {
        lbl.cancel_snooze
    } else {
        lbl.snooze
    });
    handles.lang_item.set_text(lbl.toggle_lang);
    handles.exit_item.set_text(lbl.exit);
    let tooltip = if ringing {
        format!("CiF Battery — [ALARM] {status_text}")
    } else {
        format!("CiF Battery — {status_text}")
    };
    let _ = tray.set_tooltip(Some(tooltip));
}

pub fn run_tray_loop(mut runner: PollRunner, mut cfg: AppConfig) {
    let Some((tray, handles)) = create_tray(&cfg) else {
        return;
    };

    // Clear any leftover marker from a previous unclean exit.
    let _ = std::fs::remove_file(config::alarm_state_path());

    let mut last_autostart = cfg.auto_start;
    if last_autostart {
        sync_autostart(true);
    }

    let alarm = Arc::new(AlarmState::default());
    let notifier = WindowsToastNotifier::new(Arc::clone(&alarm));
    let mut processes = platform::SysinfoProcessProvider::new();
    let battery = platform::default_battery_provider();
    let mut dashboard_child: Option<Child> = None;

    let now_unix = unix_now();
    let mut last_sample = runner.tick(now_unix, &cfg, battery.as_ref(), &mut processes, &notifier);
    let mut last_ringing = alarm.is_ringing();
    refresh_labels(
        &handles,
        &tray,
        last_sample.as_ref(),
        cfg.language,
        runner.alert_sm.is_snoozed(now_unix),
        last_ringing,
    );

    let mut next_poll = Instant::now() + Duration::from_secs(cfg.poll_interval_secs);

    loop {
        let now = Instant::now();
        if now >= next_poll {
            cfg = config::load_or_default(&config::config_path());
            if cfg.auto_start != last_autostart {
                last_autostart = cfg.auto_start;
                sync_autostart(last_autostart);
            }
            let ts = unix_now();
            last_sample = runner.tick(ts, &cfg, battery.as_ref(), &mut processes, &notifier);
            last_ringing = alarm.is_ringing();
            refresh_labels(
                &handles,
                &tray,
                last_sample.as_ref(),
                cfg.language,
                runner.alert_sm.is_snoozed(ts),
                last_ringing,
            );
            next_poll = Instant::now() + Duration::from_secs(cfg.poll_interval_secs);
        }

        // While ringing, wake every 500ms so stopping from Dashboard or Toast updates promptly.
        let mut wait_ms = next_poll
            .saturating_duration_since(Instant::now())
            .as_millis()
            .min(u32::MAX as u128) as u32;
        if alarm.is_ringing() {
            wait_ms = wait_ms.min(500);
        }

        unsafe {
            let _ = MsgWaitForMultipleObjectsEx(None, wait_ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        // Sync if Dashboard cleared alarm.active, charger state resolved the alarm, or Toast stopped it.
        if alarm.is_ringing() {
            if alarm.has_marker() && !config::alarm_state_path().exists() {
                alarm.stop();
                tracing::info!("alarm stopped from dashboard");
            } else if current_on_ac().is_some_and(|on_ac| alarm.is_resolved_by_power(on_ac)) {
                alarm.stop();
                // Trigger an immediate poll so AlertStateMachine latch and tray status update right away.
                next_poll = Instant::now();
                tracing::info!("alarm stopped automatically after charger state change");
            }
        }
        let ringing_now = alarm.is_ringing();
        if ringing_now != last_ringing {
            last_ringing = ringing_now;
            refresh_labels(
                &handles,
                &tray,
                last_sample.as_ref(),
                cfg.language,
                runner.alert_sm.is_snoozed(unix_now()),
                last_ringing,
            );
        }

        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == handles.stop_alarm_id {
                alarm.stop();
                last_ringing = false;
                tracing::info!("alarm stopped from system tray");
                refresh_labels(
                    &handles,
                    &tray,
                    last_sample.as_ref(),
                    cfg.language,
                    runner.alert_sm.is_snoozed(unix_now()),
                    false,
                );
            } else if event.id == handles.open_id {
                launch_dashboard(&mut dashboard_child);
            } else if event.id == handles.snooze_id {
                let ts = unix_now();
                if runner.alert_sm.is_snoozed(ts) {
                    runner.alert_sm.clear_snooze();
                    tracing::info!("alert snooze canceled");
                } else {
                    runner.alert_sm.snooze_until(ts + 3600);
                    if alarm.is_ringing() {
                        alarm.stop();
                        last_ringing = false;
                    }
                    tracing::info!("alerts snoozed for 1 hour");
                }
                refresh_labels(
                    &handles,
                    &tray,
                    last_sample.as_ref(),
                    cfg.language,
                    runner.alert_sm.is_snoozed(ts),
                    last_ringing,
                );
            } else if event.id == handles.lang_id {
                cfg = config::load_or_default(&config::config_path());
                cfg.language = match cfg.language {
                    Language::Id => Language::En,
                    Language::En => Language::Id,
                };
                if let Err(err) = config::save(&config::config_path(), &cfg) {
                    tracing::warn!(error = %err, "failed to save language toggle");
                }
                refresh_labels(
                    &handles,
                    &tray,
                    last_sample.as_ref(),
                    cfg.language,
                    runner.alert_sm.is_snoozed(unix_now()),
                    last_ringing,
                );
            } else if event.id == handles.exit_id {
                alarm.stop();
                drop(tray);
                return;
            }
        }
    }
}
