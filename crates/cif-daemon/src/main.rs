mod platform;
mod polling;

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
    let file_appender = rolling::daily(log_dir, "cif-daemon.log");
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

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn main() {
    let _log_guard = init_logging();
    let cfg = config::load_or_default(&config::config_path());
    let Ok(store) = Store::open(&config::db_path()) else {
        tracing::error!("failed to open sqlite database");
        return;
    };

    let mut runner = polling::PollRunner::new(store);
    let mut processes = platform::SysinfoProcessProvider::new();
    let battery = platform::default_battery_provider();
    let notifier = platform::default_notifier();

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
}
