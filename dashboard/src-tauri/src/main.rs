#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use tauri::{Manager, WindowEvent};

#[cfg(windows)]
struct SingleInstanceGuard(windows::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

#[cfg(windows)]
fn acquire_single_instance() -> Result<Option<SingleInstanceGuard>, String> {
    use windows::core::w;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;

    unsafe {
        let handle = CreateMutexW(None, false, w!("Local\\CiFBatteryDashboard"))
            .map_err(|e| e.to_string())?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = windows::Win32::Foundation::CloseHandle(handle);
            return Ok(None);
        }
        Ok(Some(SingleInstanceGuard(handle)))
    }
}

fn main() {
    #[cfg(windows)]
    let _instance_guard = match acquire_single_instance() {
        Ok(Some(guard)) => Some(guard),
        Ok(None) => return,
        Err(_) => None,
    };

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::get_dashboard_snapshot,
            commands::get_config,
            commands::save_config,
            commands::export_battery_csv,
            commands::list_system_sounds,
            commands::preview_alarm_sound,
            commands::stop_preview_sound,
            commands::pick_alarm_sound_file,
            commands::get_alarm_state,
            commands::stop_alarm,
        ])
        .on_window_event(|window, event| {
            // Fully exit instead of hiding so WebView2 never stays resident in RAM.
            if let WindowEvent::CloseRequested { .. } = event {
                window.app_handle().exit(0);
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running CiF Battery dashboard");
}
