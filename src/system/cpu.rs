//! Host CPU and process metrics via sysinfo.
//!
//! Uses a persistent `System` instance inside `SystemMonitor` so CPU usage is
//! accurately computed across refresh intervals without reallocating OS handles.

use sysinfo::{CpuRefreshKind, MemoryRefreshKind, Pid, ProcessesToUpdate, RefreshKind, System};

/// Snapshot of host CPU, host memory, and OxenDock's own process footprint.
#[derive(Debug, Clone, Default)]
pub struct HostMetricsSnapshot {
    pub cpu_usage_percent: f32,
    pub logical_cpu_count: usize,
    pub cpu_brand: String,
    pub total_memory_bytes: u64,
    pub used_memory_bytes: u64,
    pub available_memory_bytes: u64,
    pub total_swap_bytes: u64,
    pub used_swap_bytes: u64,
    pub app_memory_bytes: u64,
    pub app_cpu_percent: f32,
    pub available: bool,
}

impl HostMetricsSnapshot {
    pub fn memory_usage_percent(&self) -> f64 {
        if self.total_memory_bytes == 0 {
            return 0.0;
        }
        ((self.used_memory_bytes as f64 / self.total_memory_bytes as f64) * 100.0).min(100.0)
    }
}

/// Persistent host metrics sampler (lives on the background runtime thread).
pub struct SystemMonitor {
    system: System,
    self_pid: Pid,
}

impl SystemMonitor {
    pub fn new() -> Self {
        let refresh = RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::everything())
            .with_memory(MemoryRefreshKind::everything());
        let mut system = System::new_with_specifics(refresh);
        let self_pid = Pid::from_u32(std::process::id());
        system.refresh_processes(ProcessesToUpdate::Some(&[self_pid]), true);
        Self { system, self_pid }
    }

    /// Refresh CPU, memory, and current process footprint and return a snapshot.
    pub fn sample(&mut self) -> HostMetricsSnapshot {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.system
            .refresh_processes(ProcessesToUpdate::Some(&[self.self_pid]), true);

        let cpus = self.system.cpus();
        let logical_cpu_count = cpus.len();
        let cpu_brand = cpus
            .first()
            .map(|c| c.brand().trim().to_string())
            .unwrap_or_default();
        let cpu_usage_percent = self.system.global_cpu_usage().clamp(0.0, 100.0);

        let (app_memory_bytes, app_cpu_percent) = self
            .system
            .process(self.self_pid)
            .map(|p| (p.memory(), p.cpu_usage()))
            .unwrap_or((0, 0.0));

        HostMetricsSnapshot {
            cpu_usage_percent,
            logical_cpu_count,
            cpu_brand,
            total_memory_bytes: self.system.total_memory(),
            used_memory_bytes: self.system.used_memory(),
            available_memory_bytes: self.system.available_memory(),
            total_swap_bytes: self.system.total_swap(),
            used_swap_bytes: self.system.used_swap(),
            app_memory_bytes,
            app_cpu_percent,
            available: logical_cpu_count > 0 || self.system.total_memory() > 0,
        }
    }
}

impl Default for SystemMonitor {
    fn default() -> Self {
        Self::new()
    }
}

/// Return the number of logical CPUs on the host.
pub fn logical_cpu_count() -> usize {
    System::new_with_specifics(RefreshKind::nothing().with_cpu(CpuRefreshKind::nothing()))
        .cpus()
        .len()
}

/// Return a one-line CPU brand string if available.
pub fn cpu_brand() -> Option<String> {
    let sys =
        System::new_with_specifics(RefreshKind::nothing().with_cpu(CpuRefreshKind::everything()));
    sys.cpus().first().map(|cpu| cpu.brand().trim().to_string())
}
