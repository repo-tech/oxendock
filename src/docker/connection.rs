//! Engine transport abstraction.
//!
//! Defines how OxenDock may reach a container engine. Phase 1 only declares
//! the types; no connection is attempted.

/// Supported container engine backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineKind {
    Docker,
    Podman,
}

/// Transport mechanism for reaching an engine on Windows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Transport {
    /// Windows named pipe (e.g. `\\.\pipe\docker_engine`).
    NamedPipe(String),
    /// TCP endpoint (host:port).
    Tcp { host: String, port: u16 },
    /// Unix socket accessible from Windows (e.g. via WSL2).
    UnixSocket(String),
}

/// Configuration for connecting to an engine.
#[derive(Debug, Clone)]
pub struct ConnectionConfig {
    pub kind: EngineKind,
    pub transport: Transport,
}

impl ConnectionConfig {
    pub fn docker_client(&self) -> Result<bollard::Docker, bollard::errors::Error> {
        match &self.transport {
            Transport::NamedPipe(path) => {
                let path = if path.starts_with("npipe://") {
                    path.clone()
                } else {
                    format!("npipe://{path}")
                };
                bollard::Docker::connect_with_named_pipe(&path, 30, bollard::API_DEFAULT_VERSION)
            }
            Transport::Tcp { host, port } => {
                let addr = format!("http://{host}:{port}");
                bollard::Docker::connect_with_http(&addr, 30, bollard::API_DEFAULT_VERSION)
            }
            Transport::UnixSocket(path) => {
                bollard::Docker::connect_with_host(&format!("unix://{path}"))
            }
        }
    }
}

impl Default for ConnectionConfig {
    fn default() -> Self {
        Self {
            kind: EngineKind::Docker,
            transport: Transport::NamedPipe(r"\\.\pipe\docker_engine".into()),
        }
    }
}
