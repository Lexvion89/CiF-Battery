use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Id,
    En,
}

pub const DEFAULT_ALARM_SOUND: &str = "Alarm01.wav";

fn default_alarm_sound() -> String {
    DEFAULT_ALARM_SOUND.to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    pub min_percent: u8,
    pub max_percent: u8,
    pub poll_interval_secs: u64,
    pub language: Language,
    #[serde(default)]
    pub auto_start: bool,
    #[serde(default = "default_alarm_sound")]
    pub alarm_sound: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            min_percent: 20,
            max_percent: 90,
            poll_interval_secs: 60,
            language: Language::Id,
            auto_start: false,
            alarm_sound: default_alarm_sound(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatterySample {
    pub ts_unix: i64,
    pub percent: u8,
    pub on_ac: bool,
    pub is_charging: bool,
    pub design_capacity_mwh: Option<u32>,
    pub full_charge_capacity_mwh: Option<u32>,
    pub remaining_mwh: Option<u32>,
    /// Positive when charging, negative when discharging, if exposed by firmware.
    pub rate_mw: Option<i32>,
    pub cycle_count: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcessMetric {
    pub pid: u32,
    pub app_name: String,
    pub cpu_pct: f32,
    pub memory_mb: f32,
    pub disk_bytes_delta: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcessLoad {
    pub ts_unix: i64,
    pub pid: u32,
    pub app_name: String,
    pub cpu_pct: f32,
    pub memory_mb: f32,
    pub disk_bytes_delta: u64,
    pub load_score: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlertEvent {
    Low { percent: u8 },
    High { percent: u8 },
}
