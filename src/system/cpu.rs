//! Host CPU information.
//!
//! Real sysinfo wrapper declared for future resource-monitoring phases.
//! Not yet wired into the UI.

use sysinfo::System;

/// Return the number of logical CPUs on the host.
pub fn logical_cpu_count() -> usize {
    System::new().cpus().len()
}

/// Return a one-line CPU brand string if available.
pub fn cpu_brand() -> Option<String> {
    System::new()
        .cpus()
        .first()
        .map(|cpu| cpu.brand().to_string())
}
