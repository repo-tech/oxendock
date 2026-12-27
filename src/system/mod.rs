//! Host system information.
//!
//! Provides real, non-blocking host metrics (disk, CPU, memory) for the top bar
//! and dashboard. Only disk is consumed by Phase 1; CPU/memory are declared for
//! future phases with real sysinfo wrappers.

pub mod cpu;
pub mod disk;
pub mod memory;

pub use disk::gather_disk_info;
