use crate::model::{ProcessLoad, ProcessMetric};

fn non_neg_finite(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// Computes a non-negative heuristic power-load score without Admin/ETW privileges.
/// Weights favor CPU activity, then disk I/O bursts, then resident memory footprint.
pub fn compute_load_score(cpu_pct: f32, memory_mb: f32, disk_bytes_delta: u64) -> f32 {
    let cpu = non_neg_finite(cpu_pct);
    let mem = non_neg_finite(memory_mb);
    let disk_mb = disk_bytes_delta as f32 / (1024.0 * 1024.0);
    (cpu * 1.5) + (disk_mb * 0.5) + (mem * 0.01)
}

/// Converts raw process metrics into deterministically ranked Top N `ProcessLoad` entries.
/// Filters out PID 0 (Windows "System Idle Process").
pub fn rank_top_apps(metrics: &[ProcessMetric], ts_unix: i64, limit: usize) -> Vec<ProcessLoad> {
    let mut ranked: Vec<ProcessLoad> = metrics
        .iter()
        .filter(|m| m.pid != 0)
        .map(|m| ProcessLoad {
            ts_unix,
            pid: m.pid,
            app_name: m.app_name.clone(),
            cpu_pct: non_neg_finite(m.cpu_pct),
            memory_mb: non_neg_finite(m.memory_mb),
            disk_bytes_delta: m.disk_bytes_delta,
            load_score: compute_load_score(m.cpu_pct, m.memory_mb, m.disk_bytes_delta),
        })
        .collect();

    ranked.sort_by(|a, b| {
        b.load_score
            .total_cmp(&a.load_score)
            .then_with(|| a.app_name.cmp(&b.app_name))
            .then_with(|| a.pid.cmp(&b.pid))
    });
    ranked.truncate(limit);
    ranked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_apps_deterministically_and_truncates() {
        let metrics = vec![
            ProcessMetric {
                pid: 1,
                app_name: "idle.exe".into(),
                cpu_pct: 0.5,
                memory_mb: 50.0,
                disk_bytes_delta: 0,
            },
            ProcessMetric {
                pid: 2,
                app_name: "chrome.exe".into(),
                cpu_pct: 25.0,
                memory_mb: 800.0,
                disk_bytes_delta: 4 * 1024 * 1024,
            },
            ProcessMetric {
                pid: 3,
                app_name: "code.exe".into(),
                cpu_pct: 10.0,
                memory_mb: 600.0,
                disk_bytes_delta: 1024 * 1024,
            },
        ];

        let top2 = rank_top_apps(&metrics, 1_000, 2);
        assert_eq!(top2.len(), 2);
        assert_eq!(top2[0].app_name, "chrome.exe");
        assert_eq!(top2[1].app_name, "code.exe");
        assert!(top2[0].load_score > top2[1].load_score);
    }

    #[test]
    fn sanitizes_nan_negative_and_filters_system_idle_pid_zero() {
        let metrics = vec![
            ProcessMetric {
                pid: 0,
                app_name: "System Idle Process".into(),
                cpu_pct: 1200.0,
                memory_mb: 0.1,
                disk_bytes_delta: 0,
            },
            ProcessMetric {
                pid: 9,
                app_name: "weird.exe".into(),
                cpu_pct: f32::NAN,
                memory_mb: -10.0,
                disk_bytes_delta: 0,
            },
        ];
        let top = rank_top_apps(&metrics, 1_000, 10);
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].pid, 9);
        assert_eq!(top[0].load_score, 0.0);
        assert_eq!(top[0].cpu_pct, 0.0);
        assert_eq!(top[0].memory_mb, 0.0);
    }
}
