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

pub fn dashboard_snapshot_from_db(
    db_path: &Path,
    hours: u32,
    limit: usize,
    now_unix: i64,
) -> Result<DashboardSnapshotDto, String> {
    if !db_path.exists() {
        return Ok(DashboardSnapshotDto {
            status: None,
            history: Vec::new(),
            top_apps: Vec::new(),
        });
    }
    let store = Store::open_read_only(db_path).map_err(|e| e.to_string())?;
    let status = store
        .query_latest_battery_sample()
        .map_err(|e| e.to_string())?
        .map(build_status_dto);
    let since = now_unix.saturating_sub(i64::from(hours.max(1)) * 3600);
    let history = store
        .query_battery_since(since)
        .map_err(|e| e.to_string())?;
    let top_apps = store
        .query_latest_top_apps(limit.clamp(1, 50))
        .map_err(|e| e.to_string())?;
    Ok(DashboardSnapshotDto {
        status,
        history,
        top_apps,
    })
}

pub fn latest_status_from_db(db_path: &Path) -> Result<Option<BatteryStatusDto>, String> {
    if !db_path.exists() {
        return Ok(None);
    }
    let store = Store::open_read_only(db_path).map_err(|e| e.to_string())?;
    let Some(sample) = store
        .query_latest_battery_sample()
        .map_err(|e| e.to_string())?
    else {
        return Ok(None);
    };
    Ok(Some(build_status_dto(sample)))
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

pub fn top_apps_from_db(db_path: &Path, limit: usize) -> Result<Vec<ProcessLoad>, String> {
    if !db_path.exists() {
        return Ok(Vec::new());
    }
    let store = Store::open_read_only(db_path).map_err(|e| e.to_string())?;
    store
        .query_latest_top_apps(limit.clamp(1, 50))
        .map_err(|e| e.to_string())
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
    dashboard_snapshot_from_db(&config::db_path(), hours, limit.unwrap_or(10), unix_now())
}

#[tauri::command]
pub fn get_latest_status() -> Result<Option<BatteryStatusDto>, String> {
    latest_status_from_db(&config::db_path())
}

#[tauri::command]
pub fn get_battery_history(hours: u32) -> Result<Vec<BatterySample>, String> {
    battery_history_from_db(&config::db_path(), hours, unix_now())
}

#[tauri::command]
pub fn get_top_apps(limit: Option<usize>) -> Result<Vec<ProcessLoad>, String> {
    top_apps_from_db(&config::db_path(), limit.unwrap_or(10))
}

#[tauri::command]
pub fn get_config() -> AppConfig {
    config::load_or_default(&config::config_path())
}

#[tauri::command]
pub fn save_config(cfg: AppConfig) -> Result<(), String> {
    let cfg_path = config::config_path();
    #[cfg(windows)]
    let prev = config::load_or_default(&cfg_path);
    save_config_to_path(&cfg_path, &cfg)?;
    #[cfg(windows)]
    if cfg.auto_start != prev.auto_start {
        let daemon_exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("cif-daemon.exe")))
            .ok_or_else(|| {
                let _ = save_config_to_path(&cfg_path, &prev);
                "cannot locate cif-daemon.exe".to_string()
            })?;
        if cfg.auto_start && !daemon_exe.is_file() {
            let _ = save_config_to_path(&cfg_path, &prev);
            return Err(format!("missing {}", daemon_exe.display()));
        }
        if let Err(err) = config::sync_autostart(cfg.auto_start, &daemon_exe) {
            let _ = save_config_to_path(&cfg_path, &prev);
            return Err(err.to_string());
        }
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
        assert_eq!(latest_status_from_db(&missing).unwrap(), None);
        assert!(battery_history_from_db(&missing, 24, 100_000)
            .unwrap()
            .is_empty());
        assert!(top_apps_from_db(&missing, 10).unwrap().is_empty());
        let snap = dashboard_snapshot_from_db(&missing, 24, 10, 100_000).unwrap();
        assert_eq!(snap.status, None);
        assert!(snap.history.is_empty());
        assert!(snap.top_apps.is_empty());
    }

    #[test]
    fn reads_status_history_and_top_apps_read_only() {
        let path = temp_path("populated", "db");
        let csv_path = temp_path("export", "csv");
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

        let status = latest_status_from_db(&path).unwrap().unwrap();
        assert_eq!(status.sample.percent, 82);
        assert_eq!(status.wear_level_pct, Some(10.0));
        assert!(status.eta_minutes.is_some());

        let hist_1h = battery_history_from_db(&path, 1, now).unwrap();
        assert_eq!(hist_1h.len(), 1);

        let apps = top_apps_from_db(&path, 10).unwrap();
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].app_name, "code.exe");

        let snap = dashboard_snapshot_from_db(&path, 1, 10, now).unwrap();
        assert_eq!(snap.status, Some(status));
        assert_eq!(snap.history, hist_1h);
        assert_eq!(snap.top_apps, apps);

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
        };
        save_config_to_path(&path, &ok).unwrap();
        assert_eq!(config::load_or_default(&path), ok);
        let _ = std::fs::remove_file(&path);
    }
}
