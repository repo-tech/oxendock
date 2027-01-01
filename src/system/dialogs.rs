// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Non-blocking native OS file/folder pickers, Reveal-in-Explorer, and `.env` import helpers.

use std::path::{Path, PathBuf};

/// Open a native file picker for Compose YAML files (`*.yml`, `*.yaml`).
pub fn pick_compose_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Select Docker Compose File")
        .add_filter("Compose YAML", &["yml", "yaml"])
        .pick_file()
}

/// Open a native file picker for `.env` environment files.
pub fn pick_env_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Import Environment File")
        .add_filter("Environment files", &["env", "txt"])
        .pick_file()
}

/// Open a native folder picker for container bind mounts.
pub fn pick_folder() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Select Host Folder to Mount")
        .pick_folder()
}

/// Reveal a file or folder in the OS file manager (Explorer on Windows, xdg-open on Linux).
pub fn reveal_in_file_manager(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        if path.is_file() {
            std::process::Command::new("explorer.exe")
                .arg(format!("/select,{}", path.display()))
                .spawn()
                .map_err(|e| e.to_string())?;
        } else {
            std::process::Command::new("explorer.exe")
                .arg(path)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let target = if path.is_file() {
            path.parent().unwrap_or(path)
        } else {
            path
        };
        std::process::Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// Parse `.env` / pasted `KEY=VALUE` lines, ignoring blank lines and `#` comments.
pub fn parse_dotenv(content: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line).trim();
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            if key.is_empty() {
                continue;
            }
            let mut val = v.trim();
            if ((val.starts_with('"') && val.ends_with('"'))
                || (val.starts_with('\'') && val.ends_with('\'')))
                && val.len() >= 2
            {
                val = &val[1..val.len() - 1];
            }
            pairs.push((key.to_string(), val.to_string()));
        }
    }
    pairs
}
