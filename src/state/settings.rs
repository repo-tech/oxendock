//! User settings.
//!
//! Settings are persisted to disk as JSON in the user's OS configuration/data
//! directory so preferences survive restarts even when installed under
//! `Program Files`. Legacy executable-adjacent `settings.json` files are read
//! as a fallback.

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
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    pub system_refresh_ms: u64,
    pub docker_endpoint: String,
    pub sidebar_collapsed: bool,
    pub default_shell: String,
    pub auto_reconnect: bool,
    pub recent_compose_files: Vec<String>,
    pub active_ai_profile_id: String,
    pub version: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            system_refresh_ms: crate::constants::DEFAULT_SYSTEM_REFRESH_MS,
            docker_endpoint: String::new(),
            sidebar_collapsed: false,
            default_shell: String::new(),
            auto_reconnect: true,
            recent_compose_files: Vec::new(),
            active_ai_profile_id: String::new(),
            version: crate::constants::APP_VERSION.to_string(),
        }
    }
}

impl Settings {
    /// Returns OxenDock's per-user data/configuration directory.
    pub fn config_dir() -> PathBuf {
        #[cfg(windows)]
        {
            if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
                return PathBuf::from(dir).join("OxenDock");
            }
        }
        #[cfg(not(windows))]
        {
            if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME") {
                return PathBuf::from(dir).join("oxendock");
            }
            if let Some(home) = std::env::var_os("HOME") {
                return PathBuf::from(home).join(".config").join("oxendock");
            }
        }
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
    }

    /// Path to the settings file in the per-user configuration directory.
    pub fn path() -> PathBuf {
        Self::config_dir().join("settings.json")
    }

    /// Legacy path next to the executable (used only as a read fallback).
    fn legacy_path() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
            .join("settings.json")
    }

    /// Load settings from disk, falling back to legacy path or defaults.
    pub fn load() -> Self {
        let primary = Self::path();
        if let Ok(content) = std::fs::read_to_string(&primary) {
            match serde_json::from_str::<Settings>(&content) {
                Ok(mut settings) => {
                    settings.clamp();
                    return settings;
                }
                Err(err) => {
                    tracing::warn!("failed to parse settings file {:?}: {}", primary, err);
                }
            }
        }

        let legacy = Self::legacy_path();
        if legacy != primary
            && let Ok(content) = std::fs::read_to_string(&legacy)
            && let Ok(mut settings) = serde_json::from_str::<Settings>(&content)
        {
            settings.clamp();
            tracing::info!("migrated legacy settings from {:?}", legacy);
            return settings;
        }

        Self::default()
    }

    /// Clamp numeric settings to safe ranges.
    pub fn clamp(&mut self) {
        self.system_refresh_ms = self.system_refresh_ms.clamp(1_000, 60_000);
        self.recent_compose_files.truncate(8);
    }

    pub fn push_recent_compose(&mut self, path: &str) {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            return;
        }
        self.recent_compose_files.retain(|p| p != trimmed);
        self.recent_compose_files.insert(0, trimmed.to_string());
        self.recent_compose_files.truncate(8);
        let _ = self.save();
    }

    /// Persist settings to disk.
    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(&path, content)?;
        tracing::debug!("settings saved to {:?}", path);
        Ok(())
    }
}
