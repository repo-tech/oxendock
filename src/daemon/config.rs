// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_PIPE_NAME: &str = r"\\.\pipe\oxendockd";
pub const DEFAULT_UNIX_SOCKET: &str = "/tmp/oxendock/oxendock.sock";
pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IpcTransport {
    NamedPipe,
    UnixSocket,
}

impl IpcTransport {
    pub fn label(self) -> &'static str {
        match self {
            IpcTransport::NamedPipe => "named-pipe",
            IpcTransport::UnixSocket => "unix-socket",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonConfig {
    pub name: String,
    pub version: String,
    pub transport: IpcTransport,
    pub endpoint: String,
    pub data_dir: PathBuf,
    pub log_level: String,
    pub request_timeout_ms: u64,
    pub shutdown_timeout_ms: u64,
}

impl DaemonConfig {
    pub fn from_environment() -> Result<Self, String> {
        let mut config = Self::default();
        if let Ok(value) = std::env::var("OXENDOCK_DAEMON_NAME") {
            config.name = value;
        }
        if let Ok(value) = std::env::var("OXENDOCK_IPC_TRANSPORT") {
            config.transport = match value.to_ascii_lowercase().as_str() {
                "named-pipe" | "npipe" => IpcTransport::NamedPipe,
                "unix" | "unix-socket" => IpcTransport::UnixSocket,
                _ => return Err(format!("unsupported OXENDOCK_IPC_TRANSPORT: {value}")),
            };
        }
        if let Ok(value) = std::env::var("OXENDOCK_IPC_ENDPOINT") {
            config.endpoint = value;
        }
        if let Ok(value) = std::env::var("OXENDOCK_DATA_DIR") {
            config.data_dir = PathBuf::from(value);
        }
        if let Ok(value) = std::env::var("OXENDOCK_LOG_LEVEL") {
            config.log_level = value;
        }
        if let Ok(value) = std::env::var("OXENDOCK_REQUEST_TIMEOUT_MS") {
            config.request_timeout_ms = value.parse().map_err(|_| {
                "OXENDOCK_REQUEST_TIMEOUT_MS must be a positive integer".to_string()
            })?;
        }
        if let Ok(value) = std::env::var("OXENDOCK_SHUTDOWN_TIMEOUT_MS") {
            config.shutdown_timeout_ms = value.parse().map_err(|_| {
                "OXENDOCK_SHUTDOWN_TIMEOUT_MS must be a positive integer".to_string()
            })?;
        }
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("daemon name cannot be empty".into());
        }
        if self.endpoint.trim().is_empty() {
            return Err("IPC endpoint cannot be empty".into());
        }
        if self.request_timeout_ms == 0 {
            return Err("request timeout must be greater than zero".into());
        }
        if self.shutdown_timeout_ms == 0 {
            return Err("shutdown timeout must be greater than zero".into());
        }
        Ok(())
    }

    pub fn ensure_directories(&self) -> Result<(), String> {
        std::fs::create_dir_all(&self.data_dir)
            .map_err(|error| format!("could not create data directory: {error}"))?;
        Ok(())
    }
}

impl Default for DaemonConfig {
    fn default() -> Self {
        #[cfg(windows)]
        let (transport, endpoint) = (IpcTransport::NamedPipe, DEFAULT_PIPE_NAME.to_string());
        #[cfg(not(windows))]
        let (transport, endpoint) = (
            IpcTransport::UnixSocket,
            std::env::temp_dir()
                .join("oxendock")
                .join("oxendock.sock")
                .to_string_lossy()
                .into_owned(),
        );

        let data_dir = dirs_path();
        Self {
            name: "OxenDock Daemon".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            transport,
            endpoint,
            data_dir,
            log_level: "info".into(),
            request_timeout_ms: 5_000,
            shutdown_timeout_ms: 10_000,
        }
    }
}

fn dirs_path() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_else(std::env::temp_dir)
        .join("OxenDock")
}
