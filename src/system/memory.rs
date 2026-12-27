//! Host memory information.
//!
//! Real sysinfo wrapper declared for future resource-monitoring phases.
//! Not yet wired into the UI.

use sysinfo::System;

/// Return total host physical memory in bytes.
pub fn total_memory_bytes() -> u64 {
    System::new().total_memory()
}

/// Return available host physical memory in bytes.
pub fn available_memory_bytes() -> u64 {
    System::new().available_memory()
}
