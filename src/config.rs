// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Application configuration.
//!
//! Holds window and runtime configuration values that may be overridden by
//! user settings in a later phase.

use crate::constants;

/// Window configuration used when launching the native application.
#[derive(Debug, Clone)]
pub struct WindowConfig {
    pub title: String,
    pub min_width: f32,
    pub min_height: f32,
    pub default_width: f32,
    pub default_height: f32,
    pub resizable: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: format!("{} v{}", constants::APP_NAME, constants::APP_VERSION),
            min_width: constants::WINDOW_MIN_WIDTH,
            min_height: constants::WINDOW_MIN_HEIGHT,
            default_width: constants::WINDOW_DEFAULT_WIDTH,
            default_height: constants::WINDOW_DEFAULT_HEIGHT,
            resizable: true,
        }
    }
}

/// Application-wide runtime configuration.
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub window: WindowConfig,
    pub system_refresh_ms: u64,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            window: WindowConfig::default(),
            system_refresh_ms: constants::DEFAULT_SYSTEM_REFRESH_MS,
        }
    }
}
