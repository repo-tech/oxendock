// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Host memory information via sysinfo.

use sysinfo::{MemoryRefreshKind, RefreshKind, System};

/// Return total host physical memory in bytes.
pub fn total_memory_bytes() -> u64 {
    let mut sys = System::new_with_specifics(
        RefreshKind::nothing().with_memory(MemoryRefreshKind::everything()),
    );
    sys.refresh_memory();
    sys.total_memory()
}

/// Return available host physical memory in bytes.
pub fn available_memory_bytes() -> u64 {
    let mut sys = System::new_with_specifics(
        RefreshKind::nothing().with_memory(MemoryRefreshKind::everything()),
    );
    sys.refresh_memory();
    sys.available_memory()
}
