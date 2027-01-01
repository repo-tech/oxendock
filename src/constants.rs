// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Application-wide constants.
//!
//! Kept free of implementation logic so values can be audited in one place.

pub const APP_NAME: &str = "OxenDock";
pub const APP_TAGLINE: &str = "Native Power. Minimal Footprint.";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub const WINDOW_MIN_WIDTH: f32 = 960.0;
pub const WINDOW_MIN_HEIGHT: f32 = 620.0;
pub const WINDOW_DEFAULT_WIDTH: f32 = 1360.0;
pub const WINDOW_DEFAULT_HEIGHT: f32 = 840.0;

pub const SIDEBAR_WIDTH_EXPANDED: f32 = 204.0;
pub const SIDEBAR_WIDTH_COLLAPSED: f32 = 58.0;
pub const SIDEBAR_WIDTH: f32 = SIDEBAR_WIDTH_EXPANDED;
pub const TOPBAR_HEIGHT: f32 = 48.0;

// Bounded runtime / UI ring-buffer limits.
pub const COMMAND_CHANNEL_CAP: usize = 128;
pub const EVENT_CHANNEL_CAP: usize = 256;
pub const MAX_LOG_LINES: usize = 5_000;
pub const MAX_LOG_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_EXEC_OUTPUT_BYTES: usize = 256 * 1024;
pub const MAX_ACTIVITY_ENTRIES: usize = 100;
pub const MAX_NOTIFICATIONS: usize = 25;
pub const MAX_STATS_HISTORY_SAMPLES: usize = 60;
pub const MAX_PULL_LOG_LINES: usize = 200;

// Default refresh interval for host system information (milliseconds).
pub const DEFAULT_SYSTEM_REFRESH_MS: u64 = 5_000;
pub const ACTIVE_STATS_REFRESH_MS: u64 = 2_000;
pub const INACTIVE_REFRESH_MS: u64 = 15_000;
pub const MAX_BACKOFF_REFRESH_MS: u64 = 30_000;

// Byte formatting constants.
pub const BYTES_PER_KB: f64 = 1024.0;
pub const BYTES_PER_MB: f64 = 1024.0 * 1024.0;
pub const BYTES_PER_GB: f64 = 1024.0 * 1024.0 * 1024.0;
