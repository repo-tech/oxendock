//! Application-wide constants.
//!
//! Kept free of implementation logic so values can be audited in one place.

pub const APP_NAME: &str = "OxenDock";
pub const APP_TAGLINE: &str = "Native Power. Minimal Footprint.";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub const WINDOW_MIN_WIDTH: f32 = 900.0;
pub const WINDOW_MIN_HEIGHT: f32 = 600.0;
pub const WINDOW_DEFAULT_WIDTH: f32 = 1200.0;
pub const WINDOW_DEFAULT_HEIGHT: f32 = 800.0;

pub const SIDEBAR_WIDTH: f32 = 200.0;
pub const TOPBAR_HEIGHT: f32 = 48.0;

// Navigation entries in display order.
pub const NAV_ENTRIES: [&str; 6] = [
    "Dashboard",
    "Containers",
    "Local Images",
    "Cloud Hub",
    "Volumes",
    "Settings",
];

// Default refresh interval for host system information (milliseconds).
pub const DEFAULT_SYSTEM_REFRESH_MS: u64 = 5000;

// Byte formatting constants.
pub const BYTES_PER_KB: f64 = 1024.0;
pub const BYTES_PER_MB: f64 = 1024.0 * 1024.0;
pub const BYTES_PER_GB: f64 = 1024.0 * 1024.0 * 1024.0;
