use crate::model::{AlertEvent, AppConfig, Language};

pub const DEFAULT_HYSTERESIS_PCT: u8 = 3;

#[derive(Debug, Clone)]
pub struct AlertStateMachine {
    low_notified: bool,
    high_notified: bool,
    hysteresis_pct: u8,
    snooze_until_unix: Option<i64>,
}

impl Default for AlertStateMachine {
    fn default() -> Self {
        Self::new(DEFAULT_HYSTERESIS_PCT)
    }
}

impl AlertStateMachine {
    pub fn new(hysteresis_pct: u8) -> Self {
        Self {
            low_notified: false,
            high_notified: false,
            hysteresis_pct,
            snooze_until_unix: None,
        }
    }

    pub fn snooze_until(&mut self, ts_unix: i64) {
        self.snooze_until_unix = Some(ts_unix);
    }

    pub fn clear_snooze(&mut self) {
        self.snooze_until_unix = None;
    }

    pub fn is_snoozed(&self, ts_unix: i64) -> bool {
        self.snooze_until_unix.is_some_and(|until| ts_unix < until)
    }

    pub fn evaluate(
        &mut self,
        percent: u8,
        on_ac: bool,
        ts_unix: i64,
        cfg: &AppConfig,
    ) -> Option<AlertEvent> {
        let snoozed = self.is_snoozed(ts_unix);
        if on_ac {
            self.low_notified = false;
            if percent.saturating_add(self.hysteresis_pct) <= cfg.max_percent {
                self.high_notified = false;
            }
            if percent >= cfg.max_percent && !self.high_notified && !snoozed {
                self.high_notified = true;
                return Some(AlertEvent::High { percent });
            }
        } else {
            self.high_notified = false;
            if percent >= cfg.min_percent.saturating_add(self.hysteresis_pct) {
                self.low_notified = false;
            }
            if percent <= cfg.min_percent && !self.low_notified && !snoozed {
                self.low_notified = true;
                return Some(AlertEvent::Low { percent });
            }
        }
        None
    }
}

/// Returns true when the AC power state resolves the active alarm
/// (unplugging charger stops `High`, plugging in charger stops `Low`).
pub fn alarm_resolved_by_power(event: &AlertEvent, on_ac: bool) -> bool {
    match event {
        AlertEvent::High { .. } => !on_ac,
        AlertEvent::Low { .. } => on_ac,
    }
}

pub fn format_alert(event: &AlertEvent, language: Language) -> (String, String) {
    match (event, language) {
        (AlertEvent::High { percent }, Language::Id) => (
            "CiF Battery — Cabut Charger".to_string(),
            format!("Baterai sudah mencapai {percent}%. Cabut charger agar baterai lebih awet."),
        ),
        (AlertEvent::High { percent }, Language::En) => (
            "CiF Battery — Unplug Charger".to_string(),
            format!("Battery reached {percent}%. Unplug to help extend battery lifespan."),
        ),
        (AlertEvent::Low { percent }, Language::Id) => (
            "CiF Battery — Colok Charger".to_string(),
            format!("Baterai tersisa {percent}%. Segera hubungkan charger."),
        ),
        (AlertEvent::Low { percent }, Language::En) => (
            "CiF Battery — Plug In Charger".to_string(),
            format!("Battery is at {percent}%. Plug in your charger soon."),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notifies_high_once_and_respects_hysteresis() {
        let mut sm = AlertStateMachine::default();
        let cfg = AppConfig::default();

        assert_eq!(sm.evaluate(89, true, 0, &cfg), None);
        assert_eq!(
            sm.evaluate(90, true, 60, &cfg),
            Some(AlertEvent::High { percent: 90 })
        );
        // Fluctuation inside hysteresis band (88..91) must not re-notify.
        assert_eq!(sm.evaluate(91, true, 120, &cfg), None);
        assert_eq!(sm.evaluate(88, true, 180, &cfg), None);
        assert_eq!(sm.evaluate(90, true, 240, &cfg), None);

        // Dropping past hysteresis (<= 87) resets the latch.
        assert_eq!(sm.evaluate(87, true, 300, &cfg), None);
        assert_eq!(
            sm.evaluate(90, true, 360, &cfg),
            Some(AlertEvent::High { percent: 90 })
        );
    }

    #[test]
    fn notifies_low_once_and_resets_when_plugged_in() {
        let mut sm = AlertStateMachine::default();
        let cfg = AppConfig::default();

        assert_eq!(sm.evaluate(21, false, 0, &cfg), None);
        assert_eq!(
            sm.evaluate(20, false, 60, &cfg),
            Some(AlertEvent::Low { percent: 20 })
        );
        assert_eq!(sm.evaluate(19, false, 120, &cfg), None);
        assert_eq!(sm.evaluate(22, false, 180, &cfg), None);

        // Plugging in resets low latch immediately.
        assert_eq!(sm.evaluate(20, true, 240, &cfg), None);
        assert_eq!(
            sm.evaluate(20, false, 300, &cfg),
            Some(AlertEvent::Low { percent: 20 })
        );
    }

    #[test]
    fn snooze_suppresses_alerts_until_expiry() {
        let mut sm = AlertStateMachine::default();
        let cfg = AppConfig::default();

        assert!(!sm.is_snoozed(999));
        sm.snooze_until(1000);
        assert!(sm.is_snoozed(999));
        assert!(!sm.is_snoozed(1000));
        assert_eq!(sm.evaluate(95, true, 999, &cfg), None);
        assert_eq!(
            sm.evaluate(95, true, 1000, &cfg),
            Some(AlertEvent::High { percent: 95 })
        );
        sm.clear_snooze();
        assert!(!sm.is_snoozed(0));
    }

    #[test]
    fn snooze_resets_latch_when_unplugged_before_expiry() {
        let mut sm = AlertStateMachine::default();
        let cfg = AppConfig::default();

        assert_eq!(
            sm.evaluate(90, true, 100, &cfg),
            Some(AlertEvent::High { percent: 90 })
        );
        sm.snooze_until(1000);
        // Unplug and plug back in while snoozed: latch resets so post-snooze 90% alerts once.
        assert_eq!(sm.evaluate(60, false, 300, &cfg), None);
        assert_eq!(sm.evaluate(90, true, 800, &cfg), None);
        assert_eq!(
            sm.evaluate(90, true, 1000, &cfg),
            Some(AlertEvent::High { percent: 90 })
        );
    }

    #[test]
    fn formats_messages_in_indonesian_and_english() {
        let (title_id, body_id) = format_alert(&AlertEvent::High { percent: 90 }, Language::Id);
        assert!(title_id.contains("Cabut"));
        assert!(body_id.contains("90%"));

        let (title_en, body_en) = format_alert(&AlertEvent::Low { percent: 20 }, Language::En);
        assert!(title_en.contains("Plug In"));
        assert!(body_en.contains("20%"));
    }

    #[test]
    fn alarm_resolves_when_charger_matches_event_action() {
        assert!(!alarm_resolved_by_power(
            &AlertEvent::High { percent: 90 },
            true
        ));
        assert!(alarm_resolved_by_power(
            &AlertEvent::High { percent: 90 },
            false
        ));
        assert!(!alarm_resolved_by_power(
            &AlertEvent::Low { percent: 20 },
            false
        ));
        assert!(alarm_resolved_by_power(
            &AlertEvent::Low { percent: 20 },
            true
        ));
    }
}
