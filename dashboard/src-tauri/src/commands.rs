use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use cif_core::config;
use cif_core::health::{estimate_eta_minutes, wear_level_pct};
use cif_core::model::{AppConfig, BatterySample, ProcessLoad};
use cif_core::storage::{format_battery_csv, Store};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BatteryStatusDto {
    pub sample: BatterySample,
    pub wear_level_pct: Option<f32>,
    pub eta_minutes: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DashboardSnapshotDto {
    pub status: Option<BatteryStatusDto>,
    pub history: Vec<BatterySample>,
    pub top_apps: Vec<ProcessLoad>,
    pub alarm_active: Option<String>,
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn build_status_dto(sample: BatterySample) -> BatteryStatusDto {
    BatteryStatusDto {
        wear_level_pct: wear_level_pct(sample.design_capacity_mwh, sample.full_charge_capacity_mwh),
        eta_minutes: estimate_eta_minutes(&sample),
        sample,
    }
}

fn read_alarm_state(alarm_path: &Path) -> Option<String> {
    std::fs::read_to_string(alarm_path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn stop_alarm_at_path(alarm_path: &Path) -> Result<(), String> {
    match std::fs::remove_file(alarm_path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.to_string()),
    }
}

const MAX_CHART_POINTS: usize = 240;

fn downsample_samples<T: Clone>(items: Vec<T>, max_points: usize) -> Vec<T> {
    if max_points < 2 || items.len() <= max_points {
        return items;
    }
    let step = (items.len() - 1) as f64 / (max_points - 1) as f64;
    let mut out = Vec::with_capacity(max_points);
    for i in 0..max_points - 1 {
        let idx = (i as f64 * step).round() as usize;
        out.push(items[idx].clone());
    }
    out.push(items[items.len() - 1].clone());
    out
}

pub fn dashboard_snapshot_from_db(
    db_path: &Path,
    alarm_path: &Path,
    hours: u32,
    limit: usize,
    now_unix: i64,
) -> Result<DashboardSnapshotDto, String> {
    let alarm_active = read_alarm_state(alarm_path);
    if !db_path.exists() {
        return Ok(DashboardSnapshotDto {
            status: None,
            history: Vec::new(),
            top_apps: Vec::new(),
            alarm_active,
        });
    }
    let store = Store::open_read_only(db_path).map_err(|e| e.to_string())?;
    let status = store
        .query_latest_battery_sample()
        .map_err(|e| e.to_string())?
        .map(build_status_dto);
    let since = now_unix.saturating_sub(i64::from(hours.max(1)) * 3600);
    let history = downsample_samples(
        store
            .query_battery_since(since)
            .map_err(|e| e.to_string())?,
        MAX_CHART_POINTS,
    );
    let top_apps = store
        .query_latest_top_apps(limit.clamp(1, 50))
        .map_err(|e| e.to_string())?;
    Ok(DashboardSnapshotDto {
        status,
        history,
        top_apps,
        alarm_active,
    })
}

pub fn battery_history_from_db(
    db_path: &Path,
    hours: u32,
    now_unix: i64,
) -> Result<Vec<BatterySample>, String> {
    if !db_path.exists() {
        return Ok(Vec::new());
    }
    let store = Store::open_read_only(db_path).map_err(|e| e.to_string())?;
    let since = now_unix.saturating_sub(i64::from(hours.max(1)) * 3600);
    store.query_battery_since(since).map_err(|e| e.to_string())
}

pub fn save_config_to_path(cfg_path: &Path, cfg: &AppConfig) -> Result<(), String> {
    config::save(cfg_path, cfg).map_err(|e| e.to_string())
}

fn csv_output_path(hours: u32) -> std::path::PathBuf {
    let dir = std::env::var_os("USERPROFILE")
        .map(|home| std::path::PathBuf::from(home).join("Downloads"))
        .filter(|p| p.is_dir())
        .unwrap_or_else(config::data_dir);
    dir.join(format!("cif-battery-report-{}h.csv", hours.max(1)))
}

pub fn export_battery_csv_to_path(
    db_path: &Path,
    out_path: &Path,
    hours: u32,
    now_unix: i64,
) -> Result<String, String> {
    let samples = battery_history_from_db(db_path, hours, now_unix)?;
    let csv = format_battery_csv(&samples);
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(out_path, csv).map_err(|e| e.to_string())?;
    Ok(out_path.display().to_string())
}

#[tauri::command]
pub fn get_dashboard_snapshot(
    hours: u32,
    limit: Option<usize>,
) -> Result<DashboardSnapshotDto, String> {
    dashboard_snapshot_from_db(
        &config::db_path(),
        &config::alarm_state_path(),
        hours,
        limit.unwrap_or(10),
        unix_now(),
    )
}

#[tauri::command]
pub fn get_config() -> AppConfig {
    config::load_or_default(&config::config_path())
}

#[tauri::command]
pub fn save_config(cfg: AppConfig) -> Result<(), String> {
    config::validate(&cfg).map_err(|e| e.to_string())?;
    let cfg_path = config::config_path();
    #[cfg(windows)]
    let autostart_sync = {
        let prev = config::load_or_default(&cfg_path);
        if cfg.auto_start != prev.auto_start {
            let daemon_exe = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("cif-daemon.exe")))
                .ok_or_else(|| "cannot locate cif-daemon.exe".to_string())?;
            if cfg.auto_start && !daemon_exe.is_file() {
                return Err(format!("missing {}", daemon_exe.display()));
            }
            config::sync_autostart(cfg.auto_start, &daemon_exe).map_err(|e| e.to_string())?;
            Some((prev.auto_start, daemon_exe))
        } else {
            None
        }
    };
    if let Err(err) = save_config_to_path(&cfg_path, &cfg) {
        #[cfg(windows)]
        if let Some((prev_autostart, daemon_exe)) = autostart_sync {
            let _ = config::sync_autostart(prev_autostart, &daemon_exe);
        }
        return Err(err);
    }
    Ok(())
}

#[tauri::command]
pub fn export_battery_csv(hours: u32) -> Result<String, String> {
    export_battery_csv_to_path(
        &config::db_path(),
        &csv_output_path(hours),
        hours,
        unix_now(),
    )
}

#[tauri::command]
pub fn list_system_sounds() -> Vec<String> {
    config::list_system_sounds()
}

#[cfg(windows)]
fn preview_player_slot() -> &'static std::sync::Mutex<Option<windows::Media::Playback::MediaPlayer>>
{
    static SLOT: std::sync::OnceLock<
        std::sync::Mutex<Option<windows::Media::Playback::MediaPlayer>>,
    > = std::sync::OnceLock::new();
    SLOT.get_or_init(|| std::sync::Mutex::new(None))
}

#[cfg(windows)]
fn stop_preview_audio() {
    use windows::core::PCWSTR;
    use windows::Win32::Media::Audio::{PlaySoundW, SND_FLAGS};

    unsafe {
        let _ = PlaySoundW(PCWSTR::null(), None, SND_FLAGS(0));
    }
    let prev = preview_player_slot()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some(player) = prev {
        let _ = player.Pause();
        let _ = player.Close();
    }
}

#[tauri::command]
pub fn preview_alarm_sound(sound: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::{w, HSTRING, PCWSTR};
        use windows::Foundation::Uri;
        use windows::Media::Core::MediaSource;
        use windows::Media::Playback::MediaPlayer;
        use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_FILENAME};

        stop_preview_audio();
        let mut played = false;
        if let Some(path) = config::resolve_alarm_sound(&sound) {
            if config::is_wav_path(&path) {
                let wide: Vec<u16> = path
                    .as_os_str()
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();
                played = unsafe {
                    PlaySoundW(PCWSTR(wide.as_ptr()), None, SND_FILENAME | SND_ASYNC).as_bool()
                };
            } else if let Ok(uri) = Uri::CreateUri(&HSTRING::from(config::path_to_file_uri(&path)))
            {
                if let (Ok(source), Ok(player)) =
                    (MediaSource::CreateFromUri(&uri), MediaPlayer::new())
                {
                    if player.SetIsLoopingEnabled(false).is_ok()
                        && player.SetSource(&source).is_ok()
                        && player.Play().is_ok()
                    {
                        *preview_player_slot()
                            .lock()
                            .unwrap_or_else(|e| e.into_inner()) = Some(player);
                        played = true;
                    }
                }
            }
        }
        if !played {
            unsafe {
                let _ = PlaySoundW(w!("SystemExclamation"), None, SND_ALIAS | SND_ASYNC);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = sound;
    }
    Ok(())
}

#[tauri::command]
pub fn stop_preview_sound() -> Result<(), String> {
    #[cfg(windows)]
    stop_preview_audio();
    Ok(())
}

#[tauri::command]
pub async fn pick_alarm_sound_file() -> Result<Option<String>, String> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(|| {
            use std::mem::size_of;
            use windows::core::{PCWSTR, PWSTR};
            use windows::Win32::UI::Controls::Dialogs::{
                GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST,
                OPENFILENAMEW,
            };

            let filter: Vec<u16> =
                "Audio (*.wav;*.mp3;*.m4a;*.wma;*.flac;*.ogg)\0*.wav;*.mp3;*.m4a;*.wma;*.flac;*.ogg\0\0"
                    .encode_utf16()
                    .collect();
            let mut file_buf = vec![0u16; 4096];
            let mut ofn = OPENFILENAMEW {
                lStructSize: size_of::<OPENFILENAMEW>() as u32,
                lpstrFilter: PCWSTR(filter.as_ptr()),
                lpstrFile: PWSTR(file_buf.as_mut_ptr()),
                nMaxFile: file_buf.len() as u32,
                Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
                ..Default::default()
            };
            let ok = unsafe { GetOpenFileNameW(&mut ofn).as_bool() };
            if !ok {
                return Ok(None);
            }
            let len = file_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(file_buf.len());
            let picked = String::from_utf16_lossy(&file_buf[..len]);
            if !config::is_valid_alarm_sound(&picked) {
                return Err(format!("unsupported audio path: {picked}"));
            }
            Ok(Some(picked))
        })
        .await
        .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        Ok(None)
    }
}

#[tauri::command]
pub fn get_alarm_state() -> Option<String> {
    read_alarm_state(&config::alarm_state_path())
}

#[tauri::command]
pub fn stop_alarm() -> Result<(), String> {
    stop_alarm_at_path(&config::alarm_state_path())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cif_core::model::Language;

    fn temp_path(name: &str, ext: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("cif_dash_{name}_{nanos}.{ext}"))
    }

    #[test]
    fn missing_db_returns_empty_without_error() {
        let missing = temp_path("missing", "db");
        let alarm = temp_path("alarm", "active");
        assert!(battery_history_from_db(&missing, 24, 100_000)
            .unwrap()
            .is_empty());
        let snap = dashboard_snapshot_from_db(&missing, &alarm, 24, 10, 100_000).unwrap();
        assert_eq!(snap.status, None);
        assert!(snap.history.is_empty());
        assert!(snap.top_apps.is_empty());
        assert_eq!(snap.alarm_active, None);
    }

    #[test]
    fn reads_snapshot_and_exports_csv_read_only() {
        let path = temp_path("populated", "db");
        let alarm = temp_path("populated_alarm", "active");
        let csv_path = temp_path("export", "csv");
        std::fs::write(&alarm, "CiF Battery — Cabut Charger").unwrap();
        let mut store = Store::open(&path).unwrap();
        let now = 200_000;
        store
            .insert_battery_sample(&BatterySample {
                ts_unix: now - 40_000,
                percent: 55,
                on_ac: false,
                is_charging: false,
                design_capacity_mwh: Some(41_000),
                full_charge_capacity_mwh: Some(36_900),
                remaining_mwh: Some(20_295),
                rate_mw: Some(-8_000),
                cycle_count: None,
            })
            .unwrap();
        store
            .insert_battery_sample(&BatterySample {
                ts_unix: now,
                percent: 82,
                on_ac: true,
                is_charging: true,
                design_capacity_mwh: Some(41_000),
                full_charge_capacity_mwh: Some(36_900),
                remaining_mwh: Some(30_258),
                rate_mw: Some(18_000),
                cycle_count: None,
            })
            .unwrap();
        store
            .insert_process_loads(&[ProcessLoad {
                ts_unix: now,
                pid: 100,
                app_name: "code.exe".into(),
                cpu_pct: 12.0,
                memory_mb: 650.0,
                disk_bytes_delta: 0,
                load_score: 24.5,
            }])
            .unwrap();
        drop(store);

        let snap = dashboard_snapshot_from_db(&path, &alarm, 1, 10, now).unwrap();
        let status = snap.status.unwrap();
        assert_eq!(status.sample.percent, 82);
        assert_eq!(status.wear_level_pct, Some(10.0));
        assert!(status.eta_minutes.is_some());
        assert_eq!(snap.history.len(), 1);
        assert_eq!(snap.top_apps.len(), 1);
        assert_eq!(snap.top_apps[0].app_name, "code.exe");
        assert_eq!(
            snap.alarm_active.as_deref(),
            Some("CiF Battery — Cabut Charger")
        );

        stop_alarm_at_path(&alarm).unwrap();
        assert_eq!(read_alarm_state(&alarm), None);
        stop_alarm_at_path(&alarm).unwrap();

        assert!(csv_output_path(24).ends_with("cif-battery-report-24h.csv"));
        assert!(csv_output_path(168).ends_with("cif-battery-report-168h.csv"));

        let saved_csv = export_battery_csv_to_path(&path, &csv_path, 24, now).unwrap();
        assert_eq!(saved_csv, csv_path.display().to_string());
        let csv_content = std::fs::read_to_string(&csv_path).unwrap();
        assert!(csv_content.starts_with("ts_unix,percent,"));
        assert_eq!(csv_content.lines().count(), 3);

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&csv_path);
    }

    #[test]
    fn downsamples_long_history_preserving_endpoints() {
        let data: Vec<usize> = (0..1000).collect();
        let out = downsample_samples(data, MAX_CHART_POINTS);
        assert_eq!(out.len(), MAX_CHART_POINTS);
        assert_eq!(out.first(), Some(&0));
        assert_eq!(out.last(), Some(&999));
        assert_eq!(
            downsample_samples(vec![1, 2, 3], MAX_CHART_POINTS),
            vec![1, 2, 3]
        );
    }

    #[test]
    fn save_config_validates_and_persists() {
        let path = temp_path("cfg", "toml");
        let bad = AppConfig {
            min_percent: 90,
            max_percent: 20,
            ..Default::default()
        };
        assert!(save_config_to_path(&path, &bad).is_err());

        let ok = AppConfig {
            min_percent: 25,
            max_percent: 85,
            poll_interval_secs: 60,
            language: Language::En,
            auto_start: true,
            alarm_sound: "Alarm02.wav".into(),
        };
        save_config_to_path(&path, &ok).unwrap();
        assert_eq!(config::load_or_default(&path), ok);
        let _ = std::fs::remove_file(&path);
    }
}
