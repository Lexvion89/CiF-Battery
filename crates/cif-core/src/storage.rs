use std::path::Path;
use std::time::Duration;

use rusqlite::{params, Connection, OpenFlags, OptionalExtension, Result, Row};

use crate::model::{BatterySample, ProcessLoad};

pub const RETENTION_SECONDS: i64 = 30 * 24 * 60 * 60;

const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS battery_samples (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ts_unix INTEGER NOT NULL,
    percent INTEGER NOT NULL,
    on_ac INTEGER NOT NULL,
    is_charging INTEGER NOT NULL,
    design_capacity_mwh INTEGER,
    full_charge_capacity_mwh INTEGER,
    remaining_mwh INTEGER,
    rate_mw INTEGER,
    cycle_count INTEGER
);
CREATE INDEX IF NOT EXISTS idx_battery_samples_ts ON battery_samples (ts_unix);

CREATE TABLE IF NOT EXISTS process_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ts_unix INTEGER NOT NULL,
    app_name TEXT NOT NULL,
    pid INTEGER NOT NULL,
    cpu_pct REAL NOT NULL,
    memory_mb REAL NOT NULL,
    disk_bytes_delta INTEGER NOT NULL,
    load_score REAL NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_process_snapshots_ts ON process_snapshots (ts_unix);
"#;

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        conn.busy_timeout(Duration::from_secs(3))?;
        // WAL lets the on-demand dashboard read concurrently without blocking daemon writes.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.execute_batch(SCHEMA_SQL)?;
        Ok(Self { conn })
    }

    pub fn open_read_only(path: &Path) -> Result<Self> {
        let ro_flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        // WAL databases without an existing -shm file can fail to init on a pure read-only handle.
        let conn = match Connection::open_with_flags(path, ro_flags).and_then(|c| {
            c.execute_batch("SELECT 1 FROM sqlite_master LIMIT 1;")
                .map(|_| c)
        }) {
            Ok(c) => c,
            Err(err) => {
                let is_wal_init_err = matches!(
                    err,
                    rusqlite::Error::SqliteFailure(ref ffi, _)
                        if matches!(
                            ffi.code,
                            rusqlite::ErrorCode::CannotOpen | rusqlite::ErrorCode::ReadOnly
                        )
                );
                if !is_wal_init_err {
                    return Err(err);
                }
                Connection::open_with_flags(
                    path,
                    OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
                )?
            }
        };
        conn.busy_timeout(Duration::from_secs(3))?;
        Ok(Self { conn })
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA_SQL)?;
        Ok(Self { conn })
    }

    pub fn insert_battery_sample(&self, sample: &BatterySample) -> Result<()> {
        self.conn.execute(
            "INSERT INTO battery_samples (
                ts_unix, percent, on_ac, is_charging,
                design_capacity_mwh, full_charge_capacity_mwh,
                remaining_mwh, rate_mw, cycle_count
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                sample.ts_unix,
                sample.percent,
                i32::from(sample.on_ac),
                i32::from(sample.is_charging),
                sample.design_capacity_mwh,
                sample.full_charge_capacity_mwh,
                sample.remaining_mwh,
                sample.rate_mw,
                sample.cycle_count,
            ],
        )?;
        Ok(())
    }

    pub fn insert_process_loads(&mut self, loads: &[ProcessLoad]) -> Result<()> {
        if loads.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO process_snapshots (
                    ts_unix, app_name, pid, cpu_pct, memory_mb, disk_bytes_delta, load_score
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for item in loads {
                stmt.execute(params![
                    item.ts_unix,
                    item.app_name,
                    item.pid,
                    item.cpu_pct,
                    item.memory_mb,
                    item.disk_bytes_delta,
                    item.load_score,
                ])?;
            }
        }
        tx.commit()
    }

    pub fn query_latest_battery_sample(&self) -> Result<Option<BatterySample>> {
        self.conn
            .query_row(
                "SELECT ts_unix, percent, on_ac, is_charging,
                        design_capacity_mwh, full_charge_capacity_mwh,
                        remaining_mwh, rate_mw, cycle_count
                 FROM battery_samples
                 ORDER BY ts_unix DESC, id DESC
                 LIMIT 1",
                [],
                Self::row_to_battery_sample,
            )
            .optional()
    }

    pub fn query_battery_since(&self, since_unix: i64) -> Result<Vec<BatterySample>> {
        let mut stmt = self.conn.prepare(
            "SELECT ts_unix, percent, on_ac, is_charging,
                    design_capacity_mwh, full_charge_capacity_mwh,
                    remaining_mwh, rate_mw, cycle_count
             FROM battery_samples
             WHERE ts_unix >= ?1
             ORDER BY ts_unix ASC",
        )?;
        let rows = stmt.query_map(params![since_unix], Self::row_to_battery_sample)?;
        rows.collect()
    }

    fn row_to_battery_sample(row: &Row<'_>) -> Result<BatterySample> {
        Ok(BatterySample {
            ts_unix: row.get(0)?,
            percent: row.get(1)?,
            on_ac: row.get::<_, i32>(2)? != 0,
            is_charging: row.get::<_, i32>(3)? != 0,
            design_capacity_mwh: row.get(4)?,
            full_charge_capacity_mwh: row.get(5)?,
            remaining_mwh: row.get(6)?,
            rate_mw: row.get(7)?,
            cycle_count: row.get(8)?,
        })
    }

    pub fn query_latest_top_apps(&self, limit: usize) -> Result<Vec<ProcessLoad>> {
        let latest_ts: Option<i64> =
            self.conn
                .query_row("SELECT MAX(ts_unix) FROM process_snapshots", [], |row| {
                    row.get(0)
                })?;
        let Some(ts) = latest_ts else {
            return Ok(Vec::new());
        };
        let mut stmt = self.conn.prepare(
            "SELECT ts_unix, pid, app_name, cpu_pct, memory_mb, disk_bytes_delta, load_score
             FROM process_snapshots
             WHERE ts_unix = ?1
             ORDER BY load_score DESC, app_name ASC, pid ASC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![ts, limit as i64], |row| {
            Ok(ProcessLoad {
                ts_unix: row.get(0)?,
                pid: row.get(1)?,
                app_name: row.get(2)?,
                cpu_pct: row.get(3)?,
                memory_mb: row.get(4)?,
                disk_bytes_delta: row.get(5)?,
                load_score: row.get(6)?,
            })
        })?;
        rows.collect()
    }

    /// Removes records strictly older than `now_unix - RETENTION_SECONDS` (30 days).
    pub fn prune_older_than(&self, cutoff_unix: i64) -> Result<usize> {
        let battery_deleted = self.conn.execute(
            "DELETE FROM battery_samples WHERE ts_unix < ?1",
            params![cutoff_unix],
        )?;
        let process_deleted = self.conn.execute(
            "DELETE FROM process_snapshots WHERE ts_unix < ?1",
            params![cutoff_unix],
        )?;
        Ok(battery_deleted + process_deleted)
    }
}

pub fn format_battery_csv(samples: &[BatterySample]) -> String {
    let mut out = String::from(
        "ts_unix,percent,on_ac,is_charging,design_capacity_mwh,full_charge_capacity_mwh,remaining_mwh,rate_mw,cycle_count\n",
    );
    let opt = |v: Option<u32>| v.map(|n| n.to_string()).unwrap_or_default();
    let opt_i = |v: Option<i32>| v.map(|n| n.to_string()).unwrap_or_default();
    for s in samples {
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{}\n",
            s.ts_unix,
            s.percent,
            u8::from(s.on_ac),
            u8::from(s.is_charging),
            opt(s.design_capacity_mwh),
            opt(s.full_charge_capacity_mwh),
            opt(s.remaining_mwh),
            opt_i(s.rate_mw),
            opt(s.cycle_count),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(ts_unix: i64, percent: u8) -> BatterySample {
        BatterySample {
            ts_unix,
            percent,
            on_ac: false,
            is_charging: false,
            design_capacity_mwh: Some(41_000),
            full_charge_capacity_mwh: Some(39_000),
            remaining_mwh: Some(20_000),
            rate_mw: Some(-8_000),
            cycle_count: None,
        }
    }

    #[test]
    fn inserts_queries_and_prunes_30_day_retention() {
        let mut store = Store::open_in_memory().unwrap();
        let now = RETENTION_SECONDS + 10_000;

        store.insert_battery_sample(&sample(1_000, 80)).unwrap();
        store.insert_battery_sample(&sample(now, 65)).unwrap();

        let loads = vec![
            ProcessLoad {
                ts_unix: 1_000,
                pid: 10,
                app_name: "old.exe".into(),
                cpu_pct: 5.0,
                memory_mb: 100.0,
                disk_bytes_delta: 0,
                load_score: 8.5,
            },
            ProcessLoad {
                ts_unix: now,
                pid: 20,
                app_name: "chrome.exe".into(),
                cpu_pct: 20.0,
                memory_mb: 500.0,
                disk_bytes_delta: 0,
                load_score: 35.0,
            },
        ];
        store.insert_process_loads(&loads).unwrap();

        let deleted = store.prune_older_than(now - RETENTION_SECONDS).unwrap();
        assert_eq!(deleted, 2);

        let history = store.query_battery_since(0).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].percent, 65);

        let top = store.query_latest_top_apps(10).unwrap();
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].app_name, "chrome.exe");
    }

    #[test]
    fn latest_top_apps_returns_empty_when_no_snapshots_exist() {
        let store = Store::open_in_memory().unwrap();
        assert!(store.query_latest_top_apps(10).unwrap().is_empty());
    }

    #[test]
    fn latest_battery_sample_returns_newest_or_none() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.query_latest_battery_sample().unwrap(), None);

        store.insert_battery_sample(&sample(1_000, 40)).unwrap();
        store.insert_battery_sample(&sample(2_000, 72)).unwrap();
        let latest = store.query_latest_battery_sample().unwrap().unwrap();
        assert_eq!(latest.ts_unix, 2_000);
        assert_eq!(latest.percent, 72);
    }

    #[test]
    fn open_read_only_reads_closed_wal_database() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("cif_wal_ro_{nanos}.db"));
        {
            let store = Store::open(&path).unwrap();
            store.insert_battery_sample(&sample(1_000, 88)).unwrap();
        }
        let ro = Store::open_read_only(&path).unwrap();
        assert_eq!(
            ro.query_latest_battery_sample().unwrap().unwrap().percent,
            88
        );
        drop(ro);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("db-wal"));
        let _ = std::fs::remove_file(path.with_extension("db-shm"));
    }

    #[test]
    fn formats_battery_samples_as_csv() {
        let csv = format_battery_csv(&[sample(1_000, 62)]);
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(
            lines[0],
            "ts_unix,percent,on_ac,is_charging,design_capacity_mwh,full_charge_capacity_mwh,remaining_mwh,rate_mw,cycle_count"
        );
        assert_eq!(lines[1], "1000,62,0,0,41000,39000,20000,-8000,");
    }
}
