#[cfg(not(windows))]
pub mod mock;
#[cfg(windows)]
pub mod windows;

use std::time::Instant;

use cif_core::model::ProcessMetric;
use cif_core::traits::{BatteryProvider, CoreResult, Notifier};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

pub fn default_battery_provider() -> Box<dyn BatteryProvider> {
    #[cfg(windows)]
    {
        Box::new(windows::WindowsBatteryProvider)
    }
    #[cfg(not(windows))]
    {
        Box::new(mock::MockBatteryProvider)
    }
}

pub fn default_notifier() -> Box<dyn Notifier> {
    #[cfg(windows)]
    {
        Box::new(windows::WindowsToastNotifier::default())
    }
    #[cfg(not(windows))]
    {
        Box::new(mock::LogNotifier)
    }
}

pub struct SysinfoProcessProvider {
    system: System,
    primed_at: Instant,
    ready: bool,
}

impl Default for SysinfoProcessProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl SysinfoProcessProvider {
    pub fn new() -> Self {
        let mut system = System::new();
        // Prime initial snapshot so the next tick computes meaningful CPU/disk deltas.
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .with_disk_usage(),
        );
        Self {
            system,
            primed_at: Instant::now(),
            ready: false,
        }
    }
}

impl cif_core::traits::ProcessProvider for SysinfoProcessProvider {
    fn snapshot(&mut self) -> CoreResult<Vec<ProcessMetric>> {
        if !self.ready && self.primed_at.elapsed() < sysinfo::MINIMUM_CPU_UPDATE_INTERVAL {
            return Ok(Vec::new());
        }
        self.ready = true;
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .with_disk_usage(),
        );
        let list = self
            .system
            .processes()
            .iter()
            .map(|(pid, proc_info)| {
                let disk = proc_info.disk_usage();
                ProcessMetric {
                    pid: pid.as_u32(),
                    app_name: proc_info.name().to_string_lossy().into_owned(),
                    cpu_pct: proc_info.cpu_usage(),
                    memory_mb: proc_info.memory() as f32 / (1024.0 * 1024.0),
                    disk_bytes_delta: disk.read_bytes.saturating_add(disk.written_bytes),
                }
            })
            .collect();
        Ok(list)
    }
}
