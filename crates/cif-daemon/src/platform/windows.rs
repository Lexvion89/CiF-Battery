use std::ffi::c_void;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::sync::Arc;

use cif_core::config;
use cif_core::model::{AlertEvent, AppConfig, BatterySample, Language};
use cif_core::traits::{BatteryProvider, CoreResult, Notifier};
use windows::core::{h, w, HSTRING, PCWSTR};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::{TypedEventHandler, Uri};
use windows::Media::Core::MediaSource;
use windows::Media::Playback::MediaPlayer;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE, INVALID_HANDLE_VALUE};
use windows::Win32::Media::Audio::{
    PlaySoundW, SND_ALIAS, SND_ASYNC, SND_FILENAME, SND_FLAGS, SND_LOOP,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Power::{
    BatteryInformation, CallNtPowerInformation, GetSystemPowerStatus, SystemBatteryState,
    BATTERY_INFORMATION, BATTERY_QUERY_INFORMATION, BATTERY_UNKNOWN_CAPACITY, BATTERY_UNKNOWN_RATE,
    GUID_DEVICE_BATTERY, IOCTL_BATTERY_QUERY_INFORMATION, IOCTL_BATTERY_QUERY_TAG,
    SYSTEM_BATTERY_STATE, SYSTEM_POWER_STATUS,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::UI::Notifications::{
    ToastDismissalReason, ToastDismissedEventArgs, ToastNotification, ToastNotificationManager,
    ToastNotifier,
};

#[derive(Default)]
pub struct WindowsBatteryProvider;

#[derive(Default)]
struct StaticBatteryMeta {
    design_capacity_mwh: Option<u32>,
    full_charge_capacity_mwh: Option<u32>,
    cycle_count: Option<u32>,
}

fn query_battery_static_meta() -> StaticBatteryMeta {
    let mut meta = StaticBatteryMeta::default();
    unsafe {
        let Ok(dev_info) = SetupDiGetClassDevsW(
            Some(&GUID_DEVICE_BATTERY),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        ) else {
            return meta;
        };

        let mut iface_data = SP_DEVICE_INTERFACE_DATA {
            cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
            ..Default::default()
        };

        let mut index = 0u32;
        while SetupDiEnumDeviceInterfaces(
            dev_info,
            None,
            &GUID_DEVICE_BATTERY,
            index,
            &mut iface_data,
        )
        .is_ok()
        {
            index += 1;
            let mut required_size = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &iface_data,
                None,
                0,
                Some(&mut required_size),
                None,
            );
            let min_size = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
            if (required_size as usize) < min_size {
                continue;
            }

            let mut buf = vec![0u32; (required_size as usize).div_ceil(size_of::<u32>())];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = min_size as u32;

            if SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &iface_data,
                Some(detail),
                required_size,
                None,
                None,
            )
            .is_err()
            {
                continue;
            }

            let path_ptr = (*detail).DevicePath.as_ptr();
            let Ok(handle) = CreateFileW(
                PCWSTR(path_ptr),
                0x8000_0000 | 0x4000_0000, // GENERIC_READ | GENERIC_WRITE (required by battery IOCTL)
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                HANDLE::default(),
            ) else {
                continue;
            };

            if handle == INVALID_HANDLE_VALUE {
                continue;
            }

            let wait_ms = 0u32;
            let mut battery_tag = 0u32;
            let mut bytes_ret = 0u32;
            let got_tag = DeviceIoControl(
                handle,
                IOCTL_BATTERY_QUERY_TAG,
                Some(&wait_ms as *const u32 as *const c_void),
                size_of::<u32>() as u32,
                Some(&mut battery_tag as *mut u32 as *mut c_void),
                size_of::<u32>() as u32,
                Some(&mut bytes_ret),
                None,
            )
            .is_ok()
                && battery_tag != 0;

            if got_tag {
                let query = BATTERY_QUERY_INFORMATION {
                    BatteryTag: battery_tag,
                    InformationLevel: BatteryInformation,
                    AtRate: 0,
                };
                let mut info = BATTERY_INFORMATION::default();
                if DeviceIoControl(
                    handle,
                    IOCTL_BATTERY_QUERY_INFORMATION,
                    Some(&query as *const BATTERY_QUERY_INFORMATION as *const c_void),
                    size_of::<BATTERY_QUERY_INFORMATION>() as u32,
                    Some(&mut info as *mut BATTERY_INFORMATION as *mut c_void),
                    size_of::<BATTERY_INFORMATION>() as u32,
                    Some(&mut bytes_ret),
                    None,
                )
                .is_ok()
                {
                    if info.DesignedCapacity > 0
                        && info.DesignedCapacity != BATTERY_UNKNOWN_CAPACITY
                    {
                        meta.design_capacity_mwh = Some(info.DesignedCapacity);
                    }
                    if info.FullChargedCapacity > 0
                        && info.FullChargedCapacity != BATTERY_UNKNOWN_CAPACITY
                    {
                        meta.full_charge_capacity_mwh = Some(info.FullChargedCapacity);
                    }
                    if info.CycleCount > 0 {
                        meta.cycle_count = Some(info.CycleCount);
                    }
                }
            }

            let _ = CloseHandle(handle);
            if meta.design_capacity_mwh.is_some() {
                break;
            }
        }

        let _ = SetupDiDestroyDeviceInfoList(dev_info);
    }
    meta
}

impl BatteryProvider for WindowsBatteryProvider {
    fn read_sample(&self, ts_unix: i64) -> CoreResult<BatterySample> {
        let mut status = SYSTEM_POWER_STATUS::default();
        unsafe { GetSystemPowerStatus(&mut status) }?;

        let mut state = SYSTEM_BATTERY_STATE::default();
        let nt_status = unsafe {
            CallNtPowerInformation(
                SystemBatteryState,
                None,
                0,
                Some(&mut state as *mut SYSTEM_BATTERY_STATE as *mut c_void),
                size_of::<SYSTEM_BATTERY_STATE>() as u32,
            )
        };

        let meta = query_battery_static_meta();

        let on_ac = if nt_status.is_ok() {
            state.AcOnLine.as_bool()
        } else {
            status.ACLineStatus == 1
        };

        let is_charging = if nt_status.is_ok() {
            state.Charging.as_bool()
        } else {
            (status.BatteryFlag & 8) != 0
        };

        let percent = if status.BatteryLifePercent <= 100 {
            status.BatteryLifePercent
        } else if nt_status.is_ok()
            && state.MaxCapacity > 0
            && state.MaxCapacity != BATTERY_UNKNOWN_CAPACITY
            && state.RemainingCapacity != BATTERY_UNKNOWN_CAPACITY
        {
            ((state.RemainingCapacity as f64 / state.MaxCapacity as f64) * 100.0)
                .round()
                .clamp(0.0, 100.0) as u8
        } else {
            return Err("battery percentage unavailable".into());
        };

        let full_charge_capacity_mwh = meta.full_charge_capacity_mwh.or_else(|| {
            (nt_status.is_ok()
                && state.MaxCapacity > 0
                && state.MaxCapacity != BATTERY_UNKNOWN_CAPACITY)
                .then_some(state.MaxCapacity)
        });

        let remaining_mwh = (nt_status.is_ok()
            && state.RemainingCapacity != BATTERY_UNKNOWN_CAPACITY)
            .then_some(state.RemainingCapacity);

        let rate_mw = if nt_status.is_ok() && state.Rate != BATTERY_UNKNOWN_RATE {
            Some(state.Rate as i32)
        } else {
            None
        };

        Ok(BatterySample {
            ts_unix,
            percent,
            on_ac,
            is_charging,
            design_capacity_mwh: meta.design_capacity_mwh,
            full_charge_capacity_mwh,
            remaining_mwh,
            rate_mw,
            cycle_count: meta.cycle_count,
        })
    }
}

const TOAST_APP_ID: &str =
    r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe";
const TOAST_TAG: &str = "cif-alarm";
const TOAST_GROUP: &str = "cif-battery";

struct ActiveToast {
    notifier: ToastNotifier,
    toast: ToastNotification,
}

struct ActiveAlarm {
    gen: u64,
    event: AlertEvent,
    marker_written: bool,
    toast: Option<ActiveToast>,
    player: Option<MediaPlayer>,
}

#[derive(Default)]
struct AlarmInner {
    next_gen: u64,
    active: Option<ActiveAlarm>,
}

#[derive(Default)]
pub struct AlarmState {
    inner: std::sync::Mutex<AlarmInner>,
}

fn close_player(player: Option<MediaPlayer>) {
    if let Some(p) = player {
        let _ = p.Pause();
        let _ = p.Close();
    }
}

fn dismiss_toast(active_toast: Option<ActiveToast>) {
    if let Some(active) = active_toast {
        let _ = active.notifier.Hide(&active.toast);
    }
    if let Ok(history) = ToastNotificationManager::History() {
        let _ = history.RemoveGroupedTagWithId(
            &HSTRING::from(TOAST_TAG),
            &HSTRING::from(TOAST_GROUP),
            &HSTRING::from(TOAST_APP_ID),
        );
    }
}

impl AlarmState {
    fn lock_inner(&self) -> std::sync::MutexGuard<'_, AlarmInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn is_ringing(&self) -> bool {
        self.lock_inner().active.is_some()
    }

    pub fn has_marker(&self) -> bool {
        self.lock_inner()
            .active
            .as_ref()
            .is_some_and(|a| a.marker_written)
    }

    pub fn is_resolved_by_power(&self, on_ac: bool) -> bool {
        self.lock_inner()
            .active
            .as_ref()
            .is_some_and(|a| cif_core::alert::alarm_resolved_by_power(&a.event, on_ac))
    }

    fn start(&self, event: &AlertEvent, title: &str, body: &str, sound_name: &str) -> u64 {
        let (gen, prev_toast, prev_player) = {
            let mut inner = self.lock_inner();
            let (prev_toast, prev_player) = match inner.active.take() {
                Some(a) => (a.toast, a.player),
                None => (None, None),
            };
            inner.next_gen = inner.next_gen.saturating_add(1);
            let gen = inner.next_gen;

            let marker_path = config::alarm_state_path();
            if let Some(parent) = marker_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let marker_written = std::fs::write(&marker_path, format!("{title} — {body}")).is_ok();
            stop_alarm_sound();
            let player = start_alarm_sound(sound_name);

            inner.active = Some(ActiveAlarm {
                gen,
                event: event.clone(),
                marker_written,
                toast: None,
                player,
            });
            (gen, prev_toast, prev_player)
        };
        close_player(prev_player);
        if prev_toast.is_some() {
            dismiss_toast(prev_toast);
        }
        gen
    }

    fn attach_toast(&self, gen: u64, active_toast: ActiveToast) {
        let orphan = {
            let mut inner = self.lock_inner();
            if let Some(active) = inner.active.as_mut().filter(|a| a.gen == gen) {
                active.toast = Some(active_toast);
                None
            } else {
                Some(active_toast)
            }
        };
        if orphan.is_some() {
            dismiss_toast(orphan);
        }
    }

    fn stop_if_gen(&self, expected: u64) {
        let to_cleanup = {
            let mut inner = self.lock_inner();
            if inner.active.as_ref().is_some_and(|a| a.gen == expected) {
                let active = inner.active.take();
                stop_alarm_sound();
                let _ = std::fs::remove_file(config::alarm_state_path());
                active.map(|a| (a.toast, a.player))
            } else {
                None
            }
        };
        // Stop MediaPlayer and hide toast outside lock so WinRT callbacks cannot deadlock.
        if let Some((toast, player)) = to_cleanup {
            close_player(player);
            dismiss_toast(toast);
        }
    }

    pub fn stop(&self) {
        let to_cleanup = {
            let mut inner = self.lock_inner();
            if let Some(active) = inner.active.take() {
                stop_alarm_sound();
                let _ = std::fs::remove_file(config::alarm_state_path());
                Some((active.toast, active.player))
            } else {
                None
            }
        };
        if let Some((toast, player)) = to_cleanup {
            close_player(player);
            dismiss_toast(toast);
        }
    }
}

impl Drop for AlarmState {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn current_on_ac() -> Option<bool> {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status).ok()? };
    match status.ACLineStatus {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

fn start_media_player(path: &std::path::Path, looping: bool) -> Option<MediaPlayer> {
    let uri = Uri::CreateUri(&HSTRING::from(config::path_to_file_uri(path))).ok()?;
    let source = MediaSource::CreateFromUri(&uri).ok()?;
    let player = MediaPlayer::new().ok()?;
    player.SetIsLoopingEnabled(looping).ok()?;
    player.SetSource(&source).ok()?;
    player.Play().ok()?;
    Some(player)
}

pub fn start_alarm_sound(sound_name: &str) -> Option<MediaPlayer> {
    let mut started = false;
    if let Some(path) = config::resolve_alarm_sound(sound_name) {
        if config::is_wav_path(&path) {
            let wide: Vec<u16> = path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            started = unsafe {
                PlaySoundW(
                    PCWSTR(wide.as_ptr()),
                    HMODULE::default(),
                    SND_FILENAME | SND_ASYNC | SND_LOOP,
                )
                .as_bool()
            };
        } else if let Some(player) = start_media_player(&path, true) {
            return Some(player);
        }
    }
    if !started {
        unsafe {
            let _ = PlaySoundW(
                w!("SystemExclamation"),
                HMODULE::default(),
                SND_ALIAS | SND_ASYNC | SND_LOOP,
            );
        }
    }
    None
}

pub fn stop_alarm_sound() {
    unsafe {
        let _ = PlaySoundW(PCWSTR::null(), HMODULE::default(), SND_FLAGS(0));
    }
}

fn build_alarm_toast_xml(
    title: &str,
    body: &str,
    stop_label: &str,
) -> windows::core::Result<XmlDocument> {
    let xml = XmlDocument::new()?;
    let toast_el = xml.CreateElement(h!("toast"))?;
    toast_el.SetAttribute(h!("scenario"), h!("reminder"))?;

    let visual_el = xml.CreateElement(h!("visual"))?;
    let binding_el = xml.CreateElement(h!("binding"))?;
    binding_el.SetAttribute(h!("template"), h!("ToastGeneric"))?;

    let title_el = xml.CreateElement(h!("text"))?;
    title_el.SetAttribute(h!("id"), h!("1"))?;
    title_el.SetInnerText(&HSTRING::from(title))?;
    binding_el.AppendChild(&title_el)?;

    let body_el = xml.CreateElement(h!("text"))?;
    body_el.SetAttribute(h!("id"), h!("2"))?;
    body_el.SetInnerText(&HSTRING::from(body))?;
    binding_el.AppendChild(&body_el)?;

    visual_el.AppendChild(&binding_el)?;
    toast_el.AppendChild(&visual_el)?;

    let audio_el = xml.CreateElement(h!("audio"))?;
    audio_el.SetAttribute(h!("silent"), h!("true"))?;
    toast_el.AppendChild(&audio_el)?;

    let actions_el = xml.CreateElement(h!("actions"))?;
    let stop_btn = xml.CreateElement(h!("action"))?;
    stop_btn.SetAttribute(h!("content"), &HSTRING::from(stop_label))?;
    stop_btn.SetAttribute(h!("arguments"), h!("stop_alarm"))?;
    actions_el.AppendChild(&stop_btn)?;
    toast_el.AppendChild(&actions_el)?;

    xml.AppendChild(&toast_el)?;
    Ok(xml)
}

#[derive(Default)]
pub struct WindowsToastNotifier {
    alarm: Arc<AlarmState>,
}

impl WindowsToastNotifier {
    pub fn new(alarm: Arc<AlarmState>) -> Self {
        Self { alarm }
    }
}

impl Notifier for WindowsToastNotifier {
    fn notify(
        &self,
        event: &AlertEvent,
        title: &str,
        body: &str,
        cfg: &AppConfig,
    ) -> CoreResult<()> {
        let gen = self.alarm.start(event, title, body, &cfg.alarm_sound);

        let stop_label = match cfg.language {
            Language::Id => "Matikan Alarm",
            Language::En => "Stop Alarm",
        };
        let xml = build_alarm_toast_xml(title, body, stop_label)?;
        let toast = ToastNotification::CreateToastNotification(&xml)?;
        let _ = toast.SetTag(&HSTRING::from(TOAST_TAG));
        let _ = toast.SetGroup(&HSTRING::from(TOAST_GROUP));

        let alarm_act = Arc::clone(&self.alarm);
        toast.Activated(&TypedEventHandler::new(move |_, _| {
            alarm_act.stop_if_gen(gen);
            Ok(())
        }))?;

        let alarm_dis = Arc::clone(&self.alarm);
        toast.Dismissed(&TypedEventHandler::new(
            move |_, args: &Option<ToastDismissedEventArgs>| {
                // Only silence if the user explicitly closed the toast, never on timeout.
                if args
                    .as_ref()
                    .and_then(|a| a.Reason().ok())
                    .is_some_and(|r| r == ToastDismissalReason::UserCanceled)
                {
                    alarm_dis.stop_if_gen(gen);
                }
                Ok(())
            },
        ))?;

        let notifier =
            ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(TOAST_APP_ID))?;
        notifier.Show(&toast)?;
        self.alarm
            .attach_toast(gen, ActiveToast { notifier, toast });
        Ok(())
    }
}
