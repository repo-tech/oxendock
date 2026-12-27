//! User settings.
//!
//! Settings are persisted to disk as JSON so preferences survive restarts.
//! Only controls that have a real effect are exposed.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Theme preference for the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
}

impl Theme {
    pub fn as_str(&self) -> &'static str {
        match self {
            Theme::Dark => "Dark",
            Theme::Light => "Light",
            Theme::System => "System",
        }
    }
}

/// Persisted user settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub theme: Theme,
    pub system_refresh_ms: u64,
    pub version: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            system_refresh_ms: crate::constants::DEFAULT_SYSTEM_REFRESH_MS,
            version: crate::constants::APP_VERSION.to_string(),
        }
    }
}

impl Settings {
    /// Path to the settings file next to the executable.
    pub fn path() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
            .join("settings.json")
    }

    /// Load settings from disk, falling back to defaults if missing or invalid.
    pub fn load() -> Self {
        let path = Self::path();
        match std::fs::read_to_string(&path) {
            Ok(content) => match serde_json::from_str(&content) {
                Ok(settings) => settings,
                Err(err) => {
                    tracing::warn!("failed to parse settings file {:?}: {}", path, err);
                    Self::default()
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                tracing::info!("no settings file found at {:?}; using defaults", path);
                Self::default()
            }
            Err(err) => {
                tracing::warn!("failed to read settings file {:?}: {}", path, err);
                Self::default()
            }
        }
    }

    /// Persist settings to disk.
    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::path();
        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(&path, content)?;
        tracing::debug!("settings saved to {:?}", path);
        Ok(())
    }
}
