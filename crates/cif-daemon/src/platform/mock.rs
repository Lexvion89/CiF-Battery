use cif_core::model::{AlertEvent, AppConfig, BatterySample};
use cif_core::traits::{BatteryProvider, CoreResult, Notifier};

#[derive(Default)]
pub struct MockBatteryProvider;

impl BatteryProvider for MockBatteryProvider {
    fn read_sample(&self, ts_unix: i64) -> CoreResult<BatterySample> {
        Ok(BatterySample {
            ts_unix,
            percent: 78,
            on_ac: false,
            is_charging: false,
            design_capacity_mwh: Some(41_000),
            full_charge_capacity_mwh: Some(39_200),
            remaining_mwh: Some(30_576),
            rate_mw: Some(-7_500),
            cycle_count: None,
        })
    }
}

#[derive(Default)]
pub struct LogNotifier;

impl Notifier for LogNotifier {
    fn notify(
        &self,
        event: &AlertEvent,
        title: &str,
        body: &str,
        cfg: &AppConfig,
    ) -> CoreResult<()> {
        tracing::info!(
            ?event,
            language = ?cfg.language,
            alarm_sound = %cfg.alarm_sound,
            title,
            body,
            "mock alarm notification"
        );
        Ok(())
    }
}
