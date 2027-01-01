// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Real host disk information via sysinfo.
//!
//! Runs on a background thread and never blocks the UI render loop.

use std::path::Path;

use sysinfo::{Disk, DiskKind, Disks};

/// Gather disk information for the host system disk.
///
/// Returns the disk that contains the current executable, falling back to the
/// first available disk if that cannot be determined. All fields are real
/// measurements from sysinfo; nothing is hardcoded.
pub fn gather_disk_info() -> Option<crate::state::app_state::DiskInfo> {
    let disks = Disks::new_with_refreshed_list();
    let exe_disk = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()));

    let available: Vec<&Disk> = disks
        .list()
        .iter()
        .filter(|d| !matches!(d.kind(), DiskKind::Unknown(_)))
        .collect();

    if available.is_empty() {
        return None;
    }

    // Prefer the disk containing the executable; otherwise the largest available disk.
    let selected = if let Some(exe_parent) = &exe_disk {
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
    }?;

    Some(crate::state::app_state::DiskInfo {
        name: selected.name().to_string_lossy().to_string(),
        total_bytes: selected.total_space(),
        free_bytes: selected.available_space(),
        used_bytes: selected
            .total_space()
            .saturating_sub(selected.available_space()),
        available: true,
    })
}

/// Gather information for all available host disks.
pub fn gather_all_disks() -> Vec<crate::state::app_state::DiskInfo> {
    let disks = Disks::new_with_refreshed_list();

    disks
        .list()
        .iter()
        .filter(|d| !matches!(d.kind(), DiskKind::Unknown(_)))
        .map(|d| crate::state::app_state::DiskInfo {
            name: d.name().to_string_lossy().to_string(),
            total_bytes: d.total_space(),
            free_bytes: d.available_space(),
            used_bytes: d.total_space().saturating_sub(d.available_space()),
            available: true,
        })
        .collect()
}

/// Format a byte count into a human-readable string (KB/MB/GB/TB).
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const TB: f64 = 1024.0 * 1024.0 * 1024.0 * 1024.0;

    let b = bytes as f64;
    if b >= TB {
        format!("{:.2} TB", b / TB)
    } else if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.2} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}
