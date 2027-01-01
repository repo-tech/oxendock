// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Container engine integration via Bollard.
//!
//! All Docker Engine API calls live in this module and its children so UI
//! components remain decoupled from Bollard transport details.

pub mod compose;
pub mod connection;
pub mod containers;
pub mod exec;
pub mod images;
pub mod logs;
pub mod networks;
pub mod volumes;

pub use connection::{
    ConnectionConfig, DockerStorageSummary, EngineKind, EngineMetadata, StructuredError, Transport,
};

use bollard::Docker;
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct DockerService {
    client: Docker,
    endpoint: String,
}

impl DockerService {
    fn candidate_configs(custom_endpoint: Option<&str>) -> (Vec<ConnectionConfig>, Vec<String>) {
        let mut attempts: Vec<ConnectionConfig> = Vec::new();
        let mut errors = Vec::new();

        if let Some(ep) = custom_endpoint.map(str::trim).filter(|s| !s.is_empty()) {
            match ConnectionConfig::parse_endpoint(ep) {
                Ok(cfg) => attempts.push(cfg),
                Err(e) => errors.push(e),
            }
            return (attempts, errors);
        }

        if let Ok(host) = std::env::var("DOCKER_HOST")
            && !host.trim().is_empty()
        {
            match ConnectionConfig::parse_endpoint(&host) {
                Ok(cfg) => attempts.push(cfg),
                Err(e) => errors.push(e),
            }
        }

        #[cfg(windows)]
        {
            attempts.push(ConnectionConfig {
                kind: EngineKind::Docker,
                transport: Transport::NamedPipe("npipe:////./pipe/dockerDesktopLinuxEngine".into()),
            });
            attempts.push(ConnectionConfig {
                kind: EngineKind::Docker,
                transport: Transport::NamedPipe("npipe:////./pipe/docker_engine".into()),
            });
        }
        #[cfg(unix)]
        {
            attempts.push(ConnectionConfig {
                kind: EngineKind::Docker,
                transport: Transport::UnixSocket("/var/run/docker.sock".into()),
            });
        }
        attempts.push(ConnectionConfig {
            kind: EngineKind::Docker,
            transport: Transport::Tcp {
                host: "127.0.0.1".into(),
                port: 2375,
            },
        });

        (attempts, errors)
    }

    pub fn connect() -> anyhow::Result<Self> {
        Self::connect_with_endpoint(None)
    }

    pub fn connect_with_endpoint(custom_endpoint: Option<&str>) -> anyhow::Result<Self> {
        let (attempts, mut errors) = Self::candidate_configs(custom_endpoint);

        #[cfg(windows)]
        if custom_endpoint.map(str::trim).is_none_or(str::is_empty)
            && let Ok(client) = Docker::connect_with_named_pipe_defaults()
        {
            return Ok(Self {
                client,
                endpoint: r"npipe://\\.\pipe\docker_engine".into(),
            });
        }

        for config in attempts {
            let endpoint = config.display_endpoint();
            match config.docker_client() {
                Ok(client) => return Ok(Self { client, endpoint }),
                Err(error) => errors.push(format!("{endpoint}: {error}")),
            }
        }
        anyhow::bail!(
            "could not initialize a Docker client: {}",
            errors.join("; ")
        )
    }

    pub async fn connect_with_health() -> anyhow::Result<Self> {
        Self::connect_with_health_endpoint(None).await
    }

    pub async fn connect_with_health_endpoint(
        custom_endpoint: Option<&str>,
    ) -> anyhow::Result<Self> {
        let (attempts, mut errors) = Self::candidate_configs(custom_endpoint);

        #[cfg(windows)]
        if custom_endpoint.map(str::trim).is_none_or(str::is_empty)
            && let Ok(client) = Docker::connect_with_named_pipe_defaults()
            && Self::ping_with_retry(&client).await.is_ok()
        {
            return Ok(Self {
                client,
                endpoint: "npipe:////./pipe/docker_engine (active context)".into(),
            });
        }

        for config in attempts {
            let endpoint = config.display_endpoint();
            match config.docker_client() {
                Ok(client) => match Self::ping_with_retry(&client).await {
                    Ok(()) => return Ok(Self { client, endpoint }),
                    Err(e) => errors.push(format!("{endpoint}: {e}")),
                },
                Err(e) => errors.push(format!("{endpoint}: {e}")),
            }
        }

        #[cfg(windows)]
        if custom_endpoint.map(str::trim).is_none_or(str::is_empty)
            && std::env::var("DOCKER_HOST").is_err()
            && !docker_desktop_installed()
        {
            anyhow::bail!(
                "Docker Desktop not installed. Install Docker Desktop or configure a reachable Docker Engine endpoint. Connection attempts: {}",
                errors.join(" | ")
            );
        }

        #[cfg(windows)]
        if custom_endpoint.map(str::trim).is_none_or(str::is_empty)
            && std::env::var("DOCKER_HOST").is_err()
            && docker_desktop_installed()
            && errors
                .iter()
                .any(|error| error.to_lowercase().contains("npipe"))
        {
            anyhow::bail!(
                "Docker Desktop is installed but the Engine is unavailable (named pipe missing or not responding). Open Docker Desktop and wait for Engine startup. Connection attempts: {}",
                errors.join(" | ")
            );
        }

        let detail = if errors.is_empty() {
            "Docker Engine is unavailable. Start Docker Desktop, then retry.".to_string()
        } else {
            errors.join(" | ")
        };
        anyhow::bail!("{detail}");
    }

    async fn ping_with_retry(client: &Docker) -> Result<(), String> {
        let mut last_err = String::new();
        for attempt in 0..2 {
            match tokio::time::timeout(std::time::Duration::from_secs(8), client.ping()).await {
                Ok(Ok(_)) => return Ok(()),
                Ok(Err(e)) => {
                    // Non-timeout error (e.g. pipe not found, permission denied) — fail fast.
                    return Err(e.to_string());
                }
                Err(_) => {
                    last_err = "ping timed out".into();
                    if attempt == 0 {
                        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                    }
                }
            }
        }
        Err(last_err)
    }

    pub fn client(&self) -> &Docker {
        &self.client
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub async fn health_check(&self) -> anyhow::Result<String> {
        tokio::time::timeout(std::time::Duration::from_secs(8), self.client.ping())
            .await
            .map_err(|_| anyhow::anyhow!("Docker health check timed out"))?
            .map_err(|error| anyhow::anyhow!("Docker health check failed: {error}"))
    }

    /// Measure ping latency and gather real version + engine info from Docker.
    pub async fn fetch_metadata(&self) -> anyhow::Result<EngineMetadata> {
        let started = Instant::now();
        self.health_check().await?;
        let latency_ms = started.elapsed().as_millis() as u64;

        let version = self.client.version().await.ok();
        let info = self.client.info().await.ok();

        Ok(EngineMetadata {
            version: version
                .as_ref()
                .and_then(|v| v.version.clone())
                .unwrap_or_default(),
            api_version: version
                .as_ref()
                .and_then(|v| v.api_version.clone())
                .unwrap_or_default(),
            min_api_version: version
                .as_ref()
                .and_then(|v| v.min_api_version.clone())
                .unwrap_or_default(),
            os: info
                .as_ref()
                .and_then(|i| i.operating_system.clone())
                .or_else(|| version.as_ref().and_then(|v| v.os.clone()))
                .unwrap_or_default(),
            os_type: info
                .as_ref()
                .and_then(|i| i.os_type.clone())
                .unwrap_or_default(),
            architecture: info
                .as_ref()
                .and_then(|i| i.architecture.clone())
                .or_else(|| version.as_ref().and_then(|v| v.arch.clone()))
                .unwrap_or_default(),
            kernel_version: info
                .as_ref()
                .and_then(|i| i.kernel_version.clone())
                .or_else(|| version.as_ref().and_then(|v| v.kernel_version.clone()))
                .unwrap_or_default(),
            server_name: info
                .as_ref()
                .and_then(|i| i.name.clone())
                .unwrap_or_default(),
            storage_driver: info
                .as_ref()
                .and_then(|i| i.driver.clone())
                .unwrap_or_default(),
            endpoint: self.endpoint.clone(),
            ncpu: info.as_ref().and_then(|i| i.ncpu).unwrap_or(0),
            mem_total_bytes: info.as_ref().and_then(|i| i.mem_total).unwrap_or(0),
            latency_ms,
            containers_running: info
                .as_ref()
                .and_then(|i| i.containers_running)
                .unwrap_or(0),
            containers_paused: info.as_ref().and_then(|i| i.containers_paused).unwrap_or(0),
            containers_stopped: info
                .as_ref()
                .and_then(|i| i.containers_stopped)
                .unwrap_or(0),
            images_count: info.as_ref().and_then(|i| i.images).unwrap_or(0),
        })
    }

    /// Query Docker-managed storage via `/system/df` (never mixed with host disk).
    pub async fn fetch_storage_summary(&self) -> anyhow::Result<DockerStorageSummary> {
        let df = tokio::time::timeout(std::time::Duration::from_secs(10), self.client.df(None))
            .await
            .map_err(|_| anyhow::anyhow!("Docker storage query timed out"))?
            .map_err(|e| anyhow::anyhow!("Docker storage query failed: {e}"))?;

        let images_size_bytes = df
            .image_usage
            .as_ref()
            .and_then(|u| u.total_size)
            .unwrap_or(0)
            .max(0) as u64;
        let containers_rw_bytes = df
            .container_usage
            .as_ref()
            .and_then(|u| u.total_size)
            .unwrap_or(0)
            .max(0) as u64;
        let volumes_size_bytes = df
            .volume_usage
            .as_ref()
            .and_then(|u| u.total_size)
            .unwrap_or(0)
            .max(0) as u64;
        let build_cache_bytes = df
            .build_cache_usage
            .as_ref()
            .and_then(|u| u.total_size)
            .unwrap_or(0)
            .max(0) as u64;
        let total_bytes = images_size_bytes
            .saturating_add(containers_rw_bytes)
            .saturating_add(volumes_size_bytes)
            .saturating_add(build_cache_bytes);

        Ok(DockerStorageSummary {
            available: true,
            images_size_bytes,
            containers_rw_bytes,
            volumes_size_bytes,
            build_cache_bytes,
            total_bytes,
            layers_size_bytes: 0,
        })
    }
}

#[cfg(windows)]
fn docker_desktop_installed() -> bool {
    let candidates = [
        std::env::var_os("ProgramFiles")
            .map(|root| std::path::PathBuf::from(root).join(r"Docker\Docker\Docker Desktop.exe")),
        std::env::var_os("ProgramFiles").map(|root| {
            std::path::PathBuf::from(root).join(r"Docker\Docker\frontend\Docker Desktop.exe")
        }),
        std::env::var_os("LOCALAPPDATA")
            .map(|root| std::path::PathBuf::from(root).join(r"Docker\Docker Desktop.exe")),
    ];
    candidates.into_iter().flatten().any(|path| path.is_file())
}
