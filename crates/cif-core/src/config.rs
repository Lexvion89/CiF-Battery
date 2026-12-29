use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::model::AppConfig;

pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(dir).join("CiFBattery");
    }
    if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(dir).join("CiFBattery");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".local/share/CiFBattery");
    }
    PathBuf::from(".cif-battery")
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.toml")
}

pub fn db_path() -> PathBuf {
    data_dir().join("data.db")
}

pub fn alarm_state_path() -> PathBuf {
    data_dir().join("alarm.active")
}

pub fn system_sounds_dir() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("Media")
}

pub fn is_valid_sound_name(name: &str) -> bool {
    if name.is_empty()
        || name.contains(['/', '\\', '\0'])
        || name.contains("..")
        || !name.to_ascii_lowercase().ends_with(".wav")
    {
        return false;
    }
    let mut comps = Path::new(name).components();
    matches!(comps.next(), Some(std::path::Component::Normal(_))) && comps.next().is_none()
}

pub fn list_wav_files_in(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| is_valid_sound_name(name))
        .collect();

    names.sort_by(|a, b| {
        let rank = |s: &str| {
            let lower = s.to_ascii_lowercase();
            if lower.starts_with("alarm") {
                0u8
            } else if lower.starts_with("ring") {
                1u8
            } else {
                2u8
            }
        };
        rank(a)
            .cmp(&rank(b))
            .then_with(|| a.to_ascii_lowercase().cmp(&b.to_ascii_lowercase()))
    });
    names
}

pub fn list_system_sounds() -> Vec<String> {
    list_wav_files_in(&system_sounds_dir())
}

pub fn resolve_system_sound_in(dir: &Path, name: &str) -> Option<PathBuf> {
    if is_valid_sound_name(name) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let default_candidate = dir.join(crate::model::DEFAULT_ALARM_SOUND);
    if default_candidate.is_file() {
        return Some(default_candidate);
    }
    list_wav_files_in(dir)
        .into_iter()
        .next()
        .map(|first| dir.join(first))
}

pub fn resolve_system_sound(name: &str) -> Option<PathBuf> {
    resolve_system_sound_in(&system_sounds_dir(), name)
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("min_percent ({min}) must be less than max_percent ({max})")]
    InvalidRange { min: u8, max: u8 },
    #[error("thresholds must be within 5..=100, got min={min}, max={max}")]
    OutOfBounds { min: u8, max: u8 },
    #[error("poll_interval_secs must be at least 10, got {0}")]
    PollIntervalTooShort(u64),
    #[error("invalid alarm_sound filename: {0}")]
    InvalidAlarmSound(String),
    #[error("failed to write config: {0}")]
    Io(String),
    #[error("failed to serialize config: {0}")]
    Serialize(String),
}

pub fn validate(cfg: &AppConfig) -> Result<(), ConfigError> {
    if cfg.min_percent < 5 || cfg.max_percent > 100 {
        return Err(ConfigError::OutOfBounds {
            min: cfg.min_percent,
            max: cfg.max_percent,
        });
    }
    if cfg.min_percent >= cfg.max_percent {
        return Err(ConfigError::InvalidRange {
            min: cfg.min_percent,
            max: cfg.max_percent,
        });
    }
    if cfg.poll_interval_secs < 10 {
        return Err(ConfigError::PollIntervalTooShort(cfg.poll_interval_secs));
    }
    if !is_valid_sound_name(&cfg.alarm_sound) {
        return Err(ConfigError::InvalidAlarmSound(cfg.alarm_sound.clone()));
    }
    Ok(())
}

pub fn load_or_default(path: &Path) -> AppConfig {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| toml::from_str::<AppConfig>(&raw).ok())
        .filter(|cfg| validate(cfg).is_ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, cfg: &AppConfig) -> Result<(), ConfigError> {
    validate(cfg)?;
    let encoded = toml::to_string_pretty(cfg).map_err(|e| ConfigError::Serialize(e.to_string()))?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| ConfigError::Io(e.to_string()))?;
        }
    }
    // Include PID so concurrent saves from daemon and dashboard never collide on one temp file.
    let tmp = PathBuf::from(format!("{}.{}.tmp", path.display(), std::process::id()));
    std::fs::write(&tmp, encoded).map_err(|e| ConfigError::Io(e.to_string()))?;
    if let Err(err) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(ConfigError::Io(err.to_string()));
    }
    Ok(())
}

#[cfg(windows)]
pub fn sync_autostart(enabled: bool, exe_path: &Path) -> Result<(), ConfigError> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN_VALUE: &str = "CiFBattery";

    let mut cmd = Command::new("reg.exe");
    cmd.creation_flags(CREATE_NO_WINDOW);
    if enabled {
        let value = format!("\"{}\"", exe_path.display());
        cmd.args([
            "add", RUN_KEY, "/v", RUN_VALUE, "/t", "REG_SZ", "/d", &value, "/f",
        ]);
    } else {
        cmd.args(["delete", RUN_KEY, "/v", RUN_VALUE, "/f"]);
    }
    let out = cmd.output().map_err(|e| ConfigError::Io(e.to_string()))?;
    if enabled && !out.status.success() {
        return Err(ConfigError::Io(format!(
            "reg.exe exited with {}",
            out.status
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Language, DEFAULT_ALARM_SOUND};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("cif_battery_{name}_{nanos}.toml"))
    }

    #[test]
    fn defaults_match_spec() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.min_percent, 20);
        assert_eq!(cfg.max_percent, 90);
        assert_eq!(cfg.poll_interval_secs, 60);
        assert_eq!(cfg.language, Language::Id);
        assert_eq!(cfg.alarm_sound, DEFAULT_ALARM_SOUND);
        assert_eq!(validate(&cfg), Ok(()));
    }

    #[test]
    fn validate_rejects_invalid_thresholds_interval_and_sound() {
        let equal = AppConfig {
            min_percent: 50,
            max_percent: 50,
            ..Default::default()
        };
        assert_eq!(
            validate(&equal),
            Err(ConfigError::InvalidRange { min: 50, max: 50 })
        );

        let too_low = AppConfig {
            min_percent: 4,
            ..Default::default()
        };
        assert_eq!(
            validate(&too_low),
            Err(ConfigError::OutOfBounds { min: 4, max: 90 })
        );

        let too_fast = AppConfig {
            poll_interval_secs: 9,
            ..Default::default()
        };
        assert_eq!(
            validate(&too_fast),
            Err(ConfigError::PollIntervalTooShort(9))
        );

        let bad_sound = AppConfig {
            alarm_sound: "../evil.wav".into(),
            ..Default::default()
        };
        assert_eq!(
            validate(&bad_sound),
            Err(ConfigError::InvalidAlarmSound("../evil.wav".into()))
        );

        let empty_sound = AppConfig {
            alarm_sound: String::new(),
            ..Default::default()
        };
        assert_eq!(
            validate(&empty_sound),
            Err(ConfigError::InvalidAlarmSound(String::new()))
        );
    }

    #[test]
    fn lists_and_resolves_wav_files_prioritizing_alarms_and_rings() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("cif_media_{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        for f in [
            "chimes.wav",
            "Ring02.wav",
            "Alarm02.wav",
            "Alarm01.wav",
            "readme.txt",
        ] {
            std::fs::write(dir.join(f), b"RIFF").unwrap();
        }

        let list = list_wav_files_in(&dir);
        assert_eq!(
            list,
            vec!["Alarm01.wav", "Alarm02.wav", "Ring02.wav", "chimes.wav"]
        );
        assert_eq!(
            resolve_system_sound_in(&dir, "Ring02.wav"),
            Some(dir.join("Ring02.wav"))
        );
        // Traversal or missing name falls back safely to default Alarm01.wav.
        assert_eq!(
            resolve_system_sound_in(&dir, "..\\secret.wav"),
            Some(dir.join("Alarm01.wav"))
        );
        assert_eq!(
            resolve_system_sound_in(&dir, "missing.wav"),
            Some(dir.join("Alarm01.wav"))
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_or_default_falls_back_on_missing_or_corrupt_file() {
        let missing = temp_path("missing");
        assert_eq!(load_or_default(&missing), AppConfig::default());

        let corrupt = temp_path("corrupt");
        std::fs::write(&corrupt, "not valid toml {{{{").unwrap();
        assert_eq!(load_or_default(&corrupt), AppConfig::default());
        let _ = std::fs::remove_file(&corrupt);

        let invalid = temp_path("invalid");
        std::fs::write(
            &invalid,
            "min_percent = 95\nmax_percent = 80\npoll_interval_secs = 60\nlanguage = \"en\"\n",
        )
        .unwrap();
        assert_eq!(load_or_default(&invalid), AppConfig::default());
        let _ = std::fs::remove_file(&invalid);
    }

    #[test]
    fn save_and_reload_roundtrips_english_config() {
        let path = temp_path("roundtrip");
        let cfg = AppConfig {
            min_percent: 25,
            max_percent: 85,
            poll_interval_secs: 30,
            language: Language::En,
            auto_start: true,
            alarm_sound: "Ring01.wav".into(),
        };
        save(&path, &cfg).unwrap();
        assert_eq!(load_or_default(&path), cfg);

        // Legacy V1 config without `auto_start` or `alarm_sound` must deserialize with defaults.
        std::fs::write(
            &path,
            "min_percent = 25\nmax_percent = 85\npoll_interval_secs = 30\nlanguage = \"en\"\n",
        )
        .unwrap();
        let legacy = load_or_default(&path);
        assert!(!legacy.auto_start);
        assert_eq!(legacy.alarm_sound, DEFAULT_ALARM_SOUND);
        let _ = std::fs::remove_file(&path);
    }
}
