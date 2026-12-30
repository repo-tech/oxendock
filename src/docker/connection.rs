//! Engine transport abstraction, endpoint normalization, metadata, and structured errors.

use serde::{Deserialize, Serialize};

/// Supported container engine backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineKind {
    Docker,
    Podman,
}

/// Transport mechanism for reaching an engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Transport {
    /// Windows named pipe (e.g. `\\.\pipe\docker_engine`).
    NamedPipe(String),
    /// TCP/HTTP endpoint (host:port).
    Tcp { host: String, port: u16 },
    /// Unix socket path (e.g. `/var/run/docker.sock`).
    UnixSocket(String),
}

impl Transport {
    pub fn display_endpoint(&self) -> String {
        match self {
            Transport::NamedPipe(path) => {
                if path.starts_with("npipe://") {
                    path.clone()
                } else {
                    format!("npipe://{path}")
                }
            }
            Transport::Tcp { host, port } => format!("tcp://{host}:{port}"),
            Transport::UnixSocket(path) => format!("unix://{path}"),
        }
    }
}

/// Configuration for connecting to an engine.
#[derive(Debug, Clone)]
pub struct ConnectionConfig {
    pub kind: EngineKind,
    pub transport: Transport,
}

impl ConnectionConfig {
    /// Parse a user-supplied or `DOCKER_HOST` endpoint string into a `ConnectionConfig`.
    pub fn parse_endpoint(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("Docker endpoint cannot be empty".into());
        }
        if let Some(rest) = trimmed.strip_prefix("npipe://") {
            let normalized = rest.replace('\\', "/");
            let pipe = if normalized.starts_with("//./pipe/") {
                normalized
            } else {
                format!("//./pipe/{}", normalized.trim_start_matches('/'))
            };
            return Ok(Self {
                kind: EngineKind::Docker,
                transport: Transport::NamedPipe(format!("npipe://{pipe}")),
            });
        }
        if trimmed.starts_with(r"\\.\pipe\") || trimmed.starts_with("//./pipe/") {
            let normalized = trimmed.replace('\\', "/");
            return Ok(Self {
                kind: EngineKind::Docker,
                transport: Transport::NamedPipe(format!("npipe://{normalized}")),
            });
        }
        if let Some(path) = trimmed.strip_prefix("unix://") {
            if path.is_empty() {
                return Err("Unix socket path cannot be empty".into());
            }
            return Ok(Self {
                kind: EngineKind::Docker,
                transport: Transport::UnixSocket(path.to_string()),
            });
        }
        if let Some(tcp) = trimmed
            .strip_prefix("tcp://")
            .or_else(|| trimmed.strip_prefix("http://"))
        {
            let host_port = tcp.trim_end_matches('/');
            let (host, port_str) = host_port
                .rsplit_once(':')
                .ok_or_else(|| format!("Invalid TCP endpoint '{trimmed}'; expected host:port"))?;
            let host = host.trim_matches(['[', ']']);
            if host.is_empty() {
                return Err(format!("Invalid TCP host in endpoint '{trimmed}'"));
            }
            let port = port_str
                .parse::<u16>()
                .map_err(|_| format!("Invalid TCP port '{port_str}' in endpoint '{trimmed}'"))?;
            return Ok(Self {
                kind: EngineKind::Docker,
                transport: Transport::Tcp {
                    host: host.to_string(),
                    port,
                },
            });
        }
        if trimmed.starts_with('/') {
            return Ok(Self {
                kind: EngineKind::Docker,
                transport: Transport::UnixSocket(trimmed.to_string()),
            });
        }
        Err(format!(
            "Unsupported Docker endpoint '{trimmed}'. Use npipe://, unix://, or tcp://host:port."
        ))
    }

    pub fn display_endpoint(&self) -> String {
        self.transport.display_endpoint()
    }

    pub fn docker_client(&self) -> Result<bollard::Docker, String> {
        match &self.transport {
            Transport::NamedPipe(path) => {
                #[cfg(windows)]
                {
                    let normalized = path.trim_start_matches("npipe://").replace('\\', "/");
                    bollard::Docker::connect_with_named_pipe(
                        &normalized,
                        30,
                        bollard::API_DEFAULT_VERSION,
                    )
                    .map_err(|error| error.to_string())
                }
                #[cfg(not(windows))]
                {
                    let _ = path;
                    Err(
                        "Windows named-pipe Docker transport is unavailable on this platform"
                            .into(),
                    )
                }
            }
            Transport::Tcp { host, port } => {
                let addr = format!("http://{host}:{port}");
                bollard::Docker::connect_with_http(&addr, 30, bollard::API_DEFAULT_VERSION)
                    .map_err(|error| error.to_string())
            }
            Transport::UnixSocket(path) => {
                bollard::Docker::connect_with_host(&format!("unix://{path}"))
                    .map_err(|error| error.to_string())
            }
        }
    }
}

impl Default for ConnectionConfig {
    fn default() -> Self {
        #[cfg(windows)]
        {
            Self {
                kind: EngineKind::Docker,
                transport: Transport::NamedPipe(r"\\.\pipe\docker_engine".into()),
            }
        }
        #[cfg(not(windows))]
        {
            Self {
                kind: EngineKind::Docker,
                transport: Transport::UnixSocket("/var/run/docker.sock".into()),
            }
        }
    }
}

/// Metadata reported by a connected Docker Engine.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineMetadata {
    pub version: String,
    pub api_version: String,
    pub min_api_version: String,
    pub os: String,
    pub os_type: String,
    pub architecture: String,
    pub kernel_version: String,
    pub server_name: String,
    pub storage_driver: String,
    pub endpoint: String,
    pub ncpu: i64,
    pub mem_total_bytes: i64,
    pub latency_ms: u64,
    pub containers_running: i64,
    pub containers_paused: i64,
    pub containers_stopped: i64,
    pub images_count: i64,
}

/// Summary of Docker-managed storage from `/system/df` (separate from host disk).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DockerStorageSummary {
    pub available: bool,
    pub images_size_bytes: u64,
    pub containers_rw_bytes: u64,
    pub volumes_size_bytes: u64,
    pub build_cache_bytes: u64,
    pub total_bytes: u64,
    pub layers_size_bytes: u64,
}

/// Structured, actionable error report explaining what happened and what the user can do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructuredError {
    pub title: String,
    pub what_happened: String,
    pub likely_cause: String,
    pub suggested_action: String,
    pub retryable: bool,
    pub raw_detail: String,
}

impl StructuredError {
    pub fn classify(context: &str, detail: &str) -> Self {
        let lower = detail.to_lowercase();
        if lower.contains("pipe")
            || lower.contains("no such file or directory")
            || lower.contains("hyper legacy")
            || lower.contains("engine is unavailable")
            || lower.contains("not connected")
        {
            Self {
                title: "Docker Engine unavailable".into(),
                what_happened: format!("{context}: could not reach the Docker Engine endpoint."),
                likely_cause:
                    "Docker Desktop or the Docker Engine service is not running, or the endpoint is incorrect."
                        .into(),
                suggested_action:
                    "Start Docker Desktop (or your Docker service), wait until it finishes initializing, then retry."
                        .into(),
                retryable: true,
                raw_detail: detail.to_string(),
            }
        } else if lower.contains("permission denied") || lower.contains("access is denied") {
            Self {
                title: "Permission denied".into(),
                what_happened: format!("{context}: access to the Docker Engine was denied."),
                likely_cause:
                    "The current user does not have permission to access the Docker pipe or socket."
                        .into(),
                suggested_action:
                    "Check that your user belongs to the docker-users (Windows) or docker (Linux) group, or run Docker Desktop."
                        .into(),
                retryable: false,
                raw_detail: detail.to_string(),
            }
        } else if lower.contains("429")
            || lower.contains("toomanyrequests")
            || lower.contains("rate limit")
        {
            Self {
                title: "Registry rate limit reached".into(),
                what_happened: format!("{context}: the registry rate-limited this request."),
                likely_cause:
                    "Anonymous Docker Hub pull quota was exceeded for your IP address.".into(),
                suggested_action:
                    "Sign in with a Docker Hub account on the Registries page or wait before retrying."
                        .into(),
                retryable: true,
                raw_detail: detail.to_string(),
            }
        } else if lower.contains("manifest unknown")
            || (lower.contains("not found") && lower.contains("manifest"))
            || lower.contains("repository does not exist")
            || lower.contains("pull access denied") && lower.contains("does not exist")
        {
            Self {
                title: "Image or tag not found".into(),
                what_happened: format!("{context}: the requested image or tag does not exist."),
                likely_cause:
                    "The repository name, tag, or registry path may be misspelled or private."
                        .into(),
                suggested_action:
                    "Verify the image name and tag (or sign in if it is a private repository)."
                        .into(),
                retryable: false,
                raw_detail: detail.to_string(),
            }
        } else if lower.contains("mismatched image rootfs")
            || lower.contains("mismatched image rootfs and manifest layers")
            || (lower.contains("snapshotter") && lower.contains("manifest layers"))
            || lower.contains("failed to unpack image")
        {
            Self {
                title: "Docker image storage failure".into(),
                what_happened: format!(
                    "{context}: Docker Engine failed while unpacking image layers: {detail}"
                ),
                likely_cause: "The Docker Engine reported that image manifest layers do not match the image root filesystem while unpacking into its configured storage backend. The response alone cannot distinguish inconsistent daemon content metadata from an Engine or storage-backend defect.".into(),
                suggested_action: "Keep this error detail and inspect Docker Desktop diagnostics, Engine version, storage backend, and available disk space. Avoid pruning or resetting Docker storage until its data is backed up and the daemon logs have been reviewed.".into(),
                retryable: true,
                raw_detail: detail.to_string(),
            }
        } else if lower.contains("unauthorized")
            || lower.contains("authentication required")
            || lower.contains("401")
            || lower.contains("403")
            || lower.contains("denied: requested access")
        {
            Self {
                title: "Registry authentication failed".into(),
                what_happened: format!("{context}: registry rejected the credentials or access."),
                likely_cause:
                    "Credentials may be missing, expired, or lack permission for this repository."
                        .into(),
                suggested_action:
                    "Sign in or update your token on the Registries page, then retry.".into(),
                retryable: false,
                raw_detail: detail.to_string(),
            }
        } else if lower.contains("mount denied") || lower.contains("invalid bind mount") {
            Self {
                title: "Bind mount path incompatible".into(),
                what_happened: format!("{context}: Docker rejected the bind mount source path."),
                likely_cause:
                    "The host folder path format does not match the connected Docker Engine OS or the path does not exist."
                        .into(),
                suggested_action:
                    "Use 'Browse Folder' to select an existing host directory and verify Docker Desktop file sharing."
                        .into(),
                retryable: false,
                raw_detail: detail.to_string(),
            }
        } else if lower.contains("api version") || lower.contains("client version") {
            Self {
                title: "API version mismatch".into(),
                what_happened: format!("{context}: incompatible Docker API version."),
                likely_cause:
                    "The Docker Engine is older or newer than the API version negotiated by the client."
                        .into(),
                suggested_action: "Update Docker Desktop / Docker Engine or check engine compatibility."
                    .into(),
                retryable: false,
                raw_detail: detail.to_string(),
            }
        } else if lower.contains("connection refused") || lower.contains("no such host") {
            Self {
                title: "Endpoint unreachable".into(),
                what_happened: format!("{context}: the configured host refused the connection."),
                likely_cause:
                    "The remote or TCP Docker endpoint is wrong, blocked by a firewall, or not listening."
                        .into(),
                suggested_action:
                    "Verify the Docker endpoint in Settings or clear it to use automatic discovery."
                        .into(),
                retryable: true,
                raw_detail: detail.to_string(),
            }
        } else if lower.contains("timeout") || lower.contains("timed out") {
            Self {
                title: "Operation timed out".into(),
                what_happened: format!("{context}: the request exceeded its timeout."),
                likely_cause:
                    "Docker Engine may be overloaded, starting up, or experiencing network latency."
                        .into(),
                suggested_action: "Wait a moment and retry the operation.".into(),
                retryable: true,
                raw_detail: detail.to_string(),
            }
        } else if lower.contains("conflict")
            || lower.contains("already in use")
            || lower.contains("is running")
        {
            Self {
                title: "Resource conflict".into(),
                what_happened: format!("{context}: the resource cannot be modified in its current state."),
                likely_cause:
                    "A container, network, or volume with the same name exists or is actively in use."
                        .into(),
                suggested_action:
                    "Stop or detach dependent containers first, or explicitly enable force removal where supported."
                        .into(),
                retryable: false,
                raw_detail: detail.to_string(),
            }
        } else if lower.contains("no such") || lower.contains("not found") || lower.contains("404")
        {
            Self {
                title: "Resource not found".into(),
                what_happened: format!("{context}: the requested Docker resource does not exist."),
                likely_cause:
                    "The container, image, volume, network, or shell may have been removed or is unavailable."
                        .into(),
                suggested_action: "Refresh the inventory to synchronize with Docker Engine.".into(),
                retryable: false,
                raw_detail: detail.to_string(),
            }
        } else if lower.contains("daemon") || lower.contains("ipc") {
            Self {
                title: "OxenDock daemon error".into(),
                what_happened: format!("{context}: failed to communicate with oxendockd."),
                likely_cause:
                    "The background daemon may be stopped or its IPC endpoint may be invalid."
                        .into(),
                suggested_action:
                    "Start or restart the OxenDock daemon from Diagnostics or the Dashboard.".into(),
                retryable: true,
                raw_detail: detail.to_string(),
            }
        } else {
            Self {
                title: context.to_string(),
                what_happened: detail.to_string(),
                likely_cause: "Docker Engine returned an error for this operation.".into(),
                suggested_action: "Review the detail below and retry if the issue is transient."
                    .into(),
                retryable: true,
                raw_detail: detail.to_string(),
            }
        }
    }

    pub fn summary(&self) -> String {
        format!("{} — {}", self.title, self.what_happened)
    }
}
