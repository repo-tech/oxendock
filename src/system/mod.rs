//! Host system information (real measurements via sysinfo).
//!
//! No simulated or hardcoded metrics.

pub mod cpu;
pub mod dialogs;
pub mod disk;
pub mod memory;

pub use cpu::{HostMetricsSnapshot, SystemMonitor};
pub use disk::{format_bytes, gather_all_disks, gather_disk_info};
