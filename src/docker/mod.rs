//! Container engine integration.
//!
//! Phase 1 does not connect to any engine. This module defines the transport
//! abstraction and domain types that Phase 2 will implement against real
//! Docker / Podman endpoints. No engine is contacted here.

pub mod connection;
pub mod containers;
pub mod images;
pub mod logs;
pub mod volumes;

pub use connection::{ConnectionConfig, EngineKind, Transport};

use bollard::Docker;

#[derive(Debug)]
pub struct DockerService {
    client: Docker,
}

impl DockerService {
    pub fn connect() -> anyhow::Result<Self> {
        let mut attempts: Vec<ConnectionConfig> = Vec::new();

        #[cfg(windows)]
        if let Ok(client) = Docker::connect_with_named_pipe_defaults() {
            return Ok(Self { client });
        }

        if let Ok(host) = std::env::var("DOCKER_HOST") {
            if let Some(path) = host.strip_prefix("npipe://") {
                attempts.push(ConnectionConfig {
                    kind: EngineKind::Docker,
                    transport: Transport::NamedPipe(format!("npipe://{path}")),
                });
            } else if let Some(path) = host.strip_prefix("unix://") {
                attempts.push(ConnectionConfig {
                    kind: EngineKind::Docker,
                    transport: Transport::UnixSocket(path.to_string()),
                });
            } else if let Some(tcp) = host
                .strip_prefix("tcp://")
                .or_else(|| host.strip_prefix("http://"))
                && let Some((host_name, port)) = tcp.rsplit_once(':')
                && let Ok(port) = port.parse::<u16>()
            {
                attempts.push(ConnectionConfig {
                    kind: EngineKind::Docker,
                    transport: Transport::Tcp {
                        host: host_name.to_string(),
                        port,
                    },
                });
            }
        }

        #[cfg(windows)]
        attempts.push(ConnectionConfig::default());
        #[cfg(windows)]
        attempts.push(ConnectionConfig {
            kind: EngineKind::Docker,
            transport: Transport::NamedPipe(r"npipe:////./pipe/dockerDesktopLinuxEngine".into()),
        });
        #[cfg(windows)]
        attempts.push(ConnectionConfig {
            kind: EngineKind::Docker,
            transport: Transport::NamedPipe(r"npipe:////./pipe/docker_engine".into()),
        });
        #[cfg(unix)]
        attempts.push(ConnectionConfig {
            kind: EngineKind::Docker,
            transport: Transport::UnixSocket("/var/run/docker.sock".into()),
        });
        attempts.push(ConnectionConfig {
            kind: EngineKind::Docker,
            transport: Transport::Tcp {
                host: "127.0.0.1".into(),
                port: 2375,
            },
        });

        let mut errors = Vec::new();
        for config in attempts {
            match config.docker_client() {
                Ok(client) => return Ok(Self { client }),
                Err(error) => errors.push(error.to_string()),
            }
        }
        anyhow::bail!(
            "could not initialize a Docker client: {}",
            errors.join("; ")
        )
    }

    pub fn client(&self) -> &Docker {
        &self.client
    }

    pub async fn connect_with_health() -> anyhow::Result<Self> {
        let mut attempts: Vec<ConnectionConfig> = Vec::new();

        if let Ok(host) = std::env::var("DOCKER_HOST") {
            if let Some(path) = host.strip_prefix("npipe://") {
                attempts.push(ConnectionConfig {
                    kind: EngineKind::Docker,
                    transport: Transport::NamedPipe(format!("npipe://{path}")),
                });
            } else if let Some(path) = host.strip_prefix("unix://") {
                attempts.push(ConnectionConfig {
                    kind: EngineKind::Docker,
                    transport: Transport::UnixSocket(path.to_string()),
                });
            } else if let Some(tcp) = host
                .strip_prefix("tcp://")
                .or_else(|| host.strip_prefix("http://"))
                && let Some((host_name, port)) = tcp.rsplit_once(':')
                && let Ok(port) = port.parse::<u16>()
            {
                attempts.push(ConnectionConfig {
                    kind: EngineKind::Docker,
                    transport: Transport::Tcp {
                        host: host_name.to_string(),
                        port,
                    },
                });
            }
        }

        #[cfg(windows)]
        attempts.push(ConnectionConfig::default());
        #[cfg(windows)]
        attempts.push(ConnectionConfig {
            kind: EngineKind::Docker,
            transport: Transport::NamedPipe(r"npipe:////./pipe/dockerDesktopLinuxEngine".into()),
        });
        #[cfg(windows)]
        attempts.push(ConnectionConfig {
            kind: EngineKind::Docker,
            transport: Transport::NamedPipe(r"npipe:////./pipe/docker_engine".into()),
        });
        #[cfg(unix)]
        attempts.push(ConnectionConfig {
            kind: EngineKind::Docker,
            transport: Transport::UnixSocket("/var/run/docker.sock".into()),
        });
        attempts.push(ConnectionConfig {
            kind: EngineKind::Docker,
            transport: Transport::Tcp {
                host: "127.0.0.1".into(),
                port: 2375,
            },
        });

        for config in attempts {
            if let Ok(client) = config.docker_client()
                && let Ok(_) = client.ping().await
            {
                return Ok(Self { client });
            }
        }
        anyhow::bail!("Docker Engine is unavailable. Start Docker Desktop, then retry.");
    }

    pub async fn health_check(&self) -> anyhow::Result<String> {
        self.client
            .ping()
            .await
            .map_err(|error| anyhow::anyhow!("Docker health check failed: {error}"))
    }
}
