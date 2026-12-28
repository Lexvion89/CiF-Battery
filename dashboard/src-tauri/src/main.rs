#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use tauri::{Manager, WindowEvent};

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::get_latest_status,
            commands::get_battery_history,
            commands::get_top_apps,
            commands::get_config,
            commands::save_config,
            commands::export_battery_csv,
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
