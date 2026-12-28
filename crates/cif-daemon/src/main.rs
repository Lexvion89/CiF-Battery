#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod platform;
mod polling;
#[cfg(windows)]
mod tray;

use std::time::{SystemTime, UNIX_EPOCH};

use cif_core::config;
use cif_core::storage::Store;
use tracing_appender::rolling;
use tracing_subscriber::EnvFilter;

fn init_logging() -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let log_dir = config::data_dir().join("logs");
    if std::fs::create_dir_all(&log_dir).is_err() {
        return None;
    }
    let file_appender = rolling::RollingFileAppender::builder()
        .rotation(rolling::Rotation::DAILY)
        .max_log_files(7)
        .filename_prefix("cif-daemon.log")
        .build(log_dir)
        .ok()?;
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(non_blocking)
        .with_ansi(false)
        .try_init();
    Some(guard)
}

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
        let handle =
            CreateMutexW(None, false, w!("Local\\CiFBatteryDaemon")).map_err(|e| e.to_string())?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = windows::Win32::Foundation::CloseHandle(handle);
            return Ok(None);
        }
        Ok(Some(SingleInstanceGuard(handle)))
    }
}

pub(crate) fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn main() {
    let _log_guard = init_logging();
    let once = std::env::args().any(|arg| arg == "--once");

    #[cfg(windows)]
    let _instance_guard = if !once {
        match acquire_single_instance() {
            Ok(Some(guard)) => Some(guard),
            Ok(None) => {
                tracing::info!("cif-daemon is already running; exiting duplicate instance");
                return;
            }
            Err(err) => {
                tracing::warn!(error = %err, "single-instance mutex failed; continuing startup");
                None
            }
        }
    } else {
        None
    };

    let cfg = config::load_or_default(&config::config_path());
    let Ok(store) = Store::open(&config::db_path()) else {
        tracing::error!("failed to open sqlite database");
        return;
    };

    let runner = polling::PollRunner::new(store);

    #[cfg(windows)]
    if !once {
        tray::run_tray_loop(runner, cfg);
        return;
    }

    run_cli_loop(runner, cfg, once);
}

#[cfg_attr(windows, allow(dead_code))]
fn run_cli_loop(mut runner: polling::PollRunner, mut cfg: cif_core::model::AppConfig, once: bool) {
    let mut processes = platform::SysinfoProcessProvider::new();
    let battery = platform::default_battery_provider();
    let notifier = platform::default_notifier();

    if once {
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    }

    loop {
        if let Some(sample) = runner.tick(
            unix_now(),
            &cfg,
            battery.as_ref(),
            &mut processes,
            notifier.as_ref(),
        ) {
            tracing::info!(
                percent = sample.percent,
                on_ac = sample.on_ac,
                "poll completed"
            );
        }
        if once {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(cfg.poll_interval_secs));
        cfg = config::load_or_default(&config::config_path());
    }
}
