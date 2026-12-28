use crate::model::BatterySample;

/// Returns battery wear percentage clamped to 0.0..=100.0, or `None` if sensor data is missing/invalid.
pub fn wear_level_pct(
    design_capacity_mwh: Option<u32>,
    full_charge_capacity_mwh: Option<u32>,
) -> Option<f32> {
    let design = design_capacity_mwh.filter(|&d| d > 0)?;
    let full = full_charge_capacity_mwh?;
    let wear = (1.0 - (full as f64 / design as f64)) * 100.0;
    Some(wear.clamp(0.0, 100.0) as f32)
}

/// Estimates remaining minutes to full (when charging) or empty (when discharging).
pub fn estimate_eta_minutes(sample: &BatterySample) -> Option<u32> {
    let rate = sample.rate_mw?;
    let remaining = sample.remaining_mwh?;

    if sample.is_charging && rate > 0 {
        let full = sample.full_charge_capacity_mwh?;
        let missing = full.saturating_sub(remaining);
        Some(((missing as f64 / rate as f64) * 60.0).round() as u32)
    } else if !sample.on_ac && rate < 0 {
        let drain = rate.unsigned_abs();
        Some(((remaining as f64 / drain as f64) * 60.0).round() as u32)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(on_ac: bool, is_charging: bool, rate_mw: Option<i32>) -> BatterySample {
        BatterySample {
            ts_unix: 0,
            percent: 50,
            on_ac,
            is_charging,
            design_capacity_mwh: Some(41_000),
            full_charge_capacity_mwh: Some(36_900),
            remaining_mwh: Some(18_450),
            rate_mw,
            cycle_count: None,
        }
    }

    #[test]
    fn wear_level_handles_normal_clamped_and_missing_values() {
        assert_eq!(wear_level_pct(Some(41_000), Some(36_900)), Some(10.0));
        // Over-reported full capacity clamps cleanly to 0%.
        assert_eq!(wear_level_pct(Some(41_000), Some(42_000)), Some(0.0));
        assert_eq!(wear_level_pct(Some(0), Some(36_900)), None);
        assert_eq!(wear_level_pct(None, Some(36_900)), None);
        assert_eq!(wear_level_pct(Some(41_000), None), None);
    }

    #[test]
    fn eta_estimates_charge_and_discharge_minutes() {
        // Missing 18,450 mWh at +18,450 mW => 60 minutes to full.
        assert_eq!(
            estimate_eta_minutes(&sample(true, true, Some(18_450))),
            Some(60)
        );
        // 18,450 mWh remaining at -9,225 mW => 120 minutes left.
        assert_eq!(
            estimate_eta_minutes(&sample(false, false, Some(-9_225))),
            Some(120)
        );
        // Missing rate or zero rate returns None.
        assert_eq!(estimate_eta_minutes(&sample(false, false, None)), None);
        assert_eq!(estimate_eta_minutes(&sample(true, true, Some(0))), None);
    }
}
