use crate::model::{AlertEvent, BatterySample, Language, ProcessMetric};

pub type CoreResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub trait BatteryProvider {
    fn read_sample(&self, ts_unix: i64) -> CoreResult<BatterySample>;
}

pub trait ProcessProvider {
    fn snapshot(&mut self) -> CoreResult<Vec<ProcessMetric>>;
}

pub trait Notifier {
    fn notify(
        &self,
        event: &AlertEvent,
        title: &str,
        body: &str,
        language: Language,
    ) -> CoreResult<()>;
}
