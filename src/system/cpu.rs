// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Host CPU, memory, disk, and process metrics via sysinfo.
//!
//! Uses persistent `System` and `Disks` instances inside `SystemMonitor` so
//! refreshes happen in-place without reallocating OS handles on every poll.

use crate::state::app_state::DiskInfo;
use std::path::Path;
use sysinfo::{
    CpuRefreshKind, DiskKind, Disks, MemoryRefreshKind, Pid, ProcessesToUpdate, RefreshKind, System,
};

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
    disks: Disks,
    self_pid: Pid,
    exe_dir: Option<std::path::PathBuf>,
    sample_count: u64,
    cached_disks: Vec<DiskInfo>,
    cached_primary_disk: Option<DiskInfo>,
}

impl SystemMonitor {
    pub fn new() -> Self {
        let refresh = RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::everything())
            .with_memory(MemoryRefreshKind::everything());
        let mut system = System::new_with_specifics(refresh);
        let self_pid = Pid::from_u32(std::process::id());
        system.refresh_processes(ProcessesToUpdate::Some(&[self_pid]), true);
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()));
        Self {
            system,
            disks: Disks::new_with_refreshed_list(),
            self_pid,
            exe_dir,
            sample_count: 0,
            cached_disks: Vec::new(),
            cached_primary_disk: None,
        }
    }

    /// Refresh CPU, memory, current process footprint, and (periodically) disks.
    pub fn sample(&mut self) -> (HostMetricsSnapshot, Option<DiskInfo>, Vec<DiskInfo>) {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.system
            .refresh_processes(ProcessesToUpdate::Some(&[self.self_pid]), true);

        // Refresh disks on initial sample and every 6th sample (~30s at 5s polling).
        if self.sample_count.is_multiple_of(6) {
            self.disks.refresh(true);
            let available: Vec<_> = self
                .disks
                .list()
                .iter()
                .filter(|d| !matches!(d.kind(), DiskKind::Unknown(_)))
                .collect();

            self.cached_disks = available
                .iter()
                .map(|d| DiskInfo {
                    name: d.name().to_string_lossy().to_string(),
                    total_bytes: d.total_space(),
                    free_bytes: d.available_space(),
                    used_bytes: d.total_space().saturating_sub(d.available_space()),
                    available: true,
                })
                .collect();

            let primary = if let Some(exe_parent) = &self.exe_dir {
                available
                    .iter()
                    .find(|d| {
                        d.mount_point()
                            .to_str()
                            .is_some_and(|mp| exe_parent.starts_with(Path::new(mp)))
                    })
                    .or_else(|| available.iter().max_by_key(|d| d.total_space()))
                    .cloned()
            } else {
                available.iter().max_by_key(|d| d.total_space()).cloned()
            };

            self.cached_primary_disk = primary.map(|selected| DiskInfo {
                name: selected.name().to_string_lossy().to_string(),
                total_bytes: selected.total_space(),
                free_bytes: selected.available_space(),
                used_bytes: selected
                    .total_space()
                    .saturating_sub(selected.available_space()),
                available: true,
            });
        }
        self.sample_count = self.sample_count.wrapping_add(1);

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

        let host = HostMetricsSnapshot {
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
        };

        (
            host,
            self.cached_primary_disk.clone(),
            self.cached_disks.clone(),
        )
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
