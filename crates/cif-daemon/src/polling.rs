use cif_core::alert::{format_alert, AlertStateMachine};
use cif_core::model::{AppConfig, BatterySample};
use cif_core::scoring::rank_top_apps;
use cif_core::storage::{Store, RETENTION_SECONDS};
use cif_core::traits::{BatteryProvider, Notifier, ProcessProvider};

const PRUNE_INTERVAL_SECS: i64 = 24 * 60 * 60;

pub struct PollRunner {
    pub store: Store,
    pub alert_sm: AlertStateMachine,
    last_pruned_unix: i64,
}

impl PollRunner {
    pub fn new(store: Store) -> Self {
        Self {
            store,
            alert_sm: AlertStateMachine::default(),
            last_pruned_unix: 0,
        }
    }

    pub fn tick(
        &mut self,
        now_unix: i64,
        cfg: &AppConfig,
        battery: &dyn BatteryProvider,
        processes: &mut dyn ProcessProvider,
        notifier: &dyn Notifier,
    ) -> Option<BatterySample> {
        let sample = match battery.read_sample(now_unix) {
            Ok(s) => s,
            Err(err) => {
                tracing::warn!(error = %err, "failed to read battery sample");
                return None;
            }
        };

        if let Err(err) = self.store.insert_battery_sample(&sample) {
            tracing::warn!(error = %err, "failed to persist battery sample");
        }

        if let Some(event) = self
            .alert_sm
            .evaluate(sample.percent, sample.on_ac, now_unix, cfg)
        {
            let (title, body) = format_alert(&event, cfg.language);
            if let Err(err) = notifier.notify(&event, &title, &body, cfg.language) {
                tracing::warn!(error = %err, "failed to deliver notification");
            }
        }

        match processes.snapshot() {
            Ok(metrics) => {
                let top = rank_top_apps(&metrics, now_unix, 10);
                if let Err(err) = self.store.insert_process_loads(&top) {
                    tracing::warn!(error = %err, "failed to persist process loads");
                }
            }
            Err(err) => {
                tracing::warn!(error = %err, "failed to read process snapshot");
            }
        }

        if now_unix.saturating_sub(self.last_pruned_unix) >= PRUNE_INTERVAL_SECS {
            let cutoff = now_unix.saturating_sub(RETENTION_SECONDS);
            match self.store.prune_older_than(cutoff) {
                Ok(deleted) => {
                    self.last_pruned_unix = now_unix;
                    if deleted > 0 {
                        tracing::info!(deleted, "pruned expired SQLite rows");
                    }
                }
                Err(err) => tracing::warn!(error = %err, "failed to prune old SQLite rows"),
            }
        }

        Some(sample)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cif_core::model::{AlertEvent, Language, ProcessMetric};
    use cif_core::storage::RETENTION_SECONDS;
    use cif_core::traits::CoreResult;
    use std::cell::RefCell;

    struct StubBattery(Result<BatterySample, &'static str>);
    impl BatteryProvider for StubBattery {
        fn read_sample(&self, _ts_unix: i64) -> CoreResult<BatterySample> {
            match &self.0 {
                Ok(s) => Ok(s.clone()),
                Err(msg) => Err((*msg).into()),
            }
        }
    }

    struct StubProcesses(Result<Vec<ProcessMetric>, &'static str>);
    impl ProcessProvider for StubProcesses {
        fn snapshot(&mut self) -> CoreResult<Vec<ProcessMetric>> {
            match &self.0 {
                Ok(v) => Ok(v.clone()),
                Err(msg) => Err((*msg).into()),
            }
        }
    }

    #[derive(Default)]
    struct SpyNotifier {
        sent: RefCell<Vec<(AlertEvent, Language)>>,
    }
    impl Notifier for SpyNotifier {
        fn notify(
            &self,
            event: &AlertEvent,
            _title: &str,
            _body: &str,
            language: Language,
        ) -> CoreResult<()> {
            self.sent.borrow_mut().push((event.clone(), language));
            Ok(())
        }
    }

    fn sample(ts_unix: i64, percent: u8, on_ac: bool) -> BatterySample {
        BatterySample {
            ts_unix,
            percent,
            on_ac,
            is_charging: on_ac,
            design_capacity_mwh: Some(41_000),
            full_charge_capacity_mwh: Some(40_000),
            remaining_mwh: Some(36_000),
            rate_mw: None,
            cycle_count: None,
        }
    }

    #[test]
    fn tick_persists_samples_triggers_alert_and_prunes_daily() {
        let store = Store::open_in_memory().unwrap();
        let old_ts = 1_000;
        store
            .insert_battery_sample(&sample(old_ts, 50, false))
            .unwrap();

        let mut runner = PollRunner::new(store);
        let cfg = AppConfig::default();
        let now = RETENTION_SECONDS + 90_000;

        let bat = StubBattery(Ok(sample(now, 90, true)));
        let mut procs = StubProcesses(Ok(vec![ProcessMetric {
            pid: 42,
            app_name: "chrome.exe".into(),
            cpu_pct: 18.0,
            memory_mb: 700.0,
            disk_bytes_delta: 2048,
        }]));
        let notifier = SpyNotifier::default();

        let out = runner.tick(now, &cfg, &bat, &mut procs, &notifier);
        assert_eq!(out.unwrap().percent, 90);
        assert_eq!(
            notifier.sent.borrow().as_slice(),
            &[(AlertEvent::High { percent: 90 }, Language::Id)]
        );

        let history = runner.store.query_battery_since(0).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].ts_unix, now);

        let top = runner.store.query_latest_top_apps(10).unwrap();
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].app_name, "chrome.exe");
    }

    #[test]
    fn tick_survives_battery_and_process_errors() {
        let store = Store::open_in_memory().unwrap();
        let mut runner = PollRunner::new(store);
        let cfg = AppConfig::default();
        let notifier = SpyNotifier::default();

        let err_bat = StubBattery(Err("sensor unavailable"));
        let mut err_procs = StubProcesses(Err("proc unavailable"));
        assert!(runner
            .tick(100, &cfg, &err_bat, &mut err_procs, &notifier)
            .is_none());

        let ok_bat = StubBattery(Ok(sample(160, 55, false)));
        let out = runner.tick(160, &cfg, &ok_bat, &mut err_procs, &notifier);
        assert_eq!(out.unwrap().percent, 55);
        assert_eq!(runner.store.query_battery_since(0).unwrap().len(), 1);
        assert!(runner.store.query_latest_top_apps(10).unwrap().is_empty());
    }
}
