// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

use crate::daemon::config::{DaemonConfig, IpcTransport};
use crate::daemon::protocol::{DaemonRequest, DaemonResponse, MAX_REQUEST_BYTES, PROTOCOL_VERSION};
use serde_json::json;
use std::sync::Arc;
use std::time::Instant;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::watch;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DaemonStatus {
    Disconnected,
    Connecting,
    Connected,
    Error(String),
}

impl DaemonStatus {
    pub fn label(&self) -> &'static str {
        match self {
            DaemonStatus::Disconnected => "Daemon stopped",
            DaemonStatus::Connecting => "Daemon connecting...",
            DaemonStatus::Connected => "Daemon connected",
            DaemonStatus::Error(_) => "Daemon unavailable",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DaemonClient {
    config: DaemonConfig,
}

impl DaemonClient {
    pub fn new(config: DaemonConfig) -> Self {
        Self { config }
    }

    pub fn from_environment() -> Result<Self, String> {
        Ok(Self::new(DaemonConfig::from_environment()?))
    }

    pub async fn request(&self, operation: &str) -> Result<DaemonResponse, String> {
        let request = DaemonRequest::new(operation);
        match self.config.transport {
            IpcTransport::UnixSocket => self.request_unix(&request).await,
            #[cfg(windows)]
            IpcTransport::NamedPipe => self.request_named_pipe(&request).await,
            #[cfg(not(windows))]
            IpcTransport::NamedPipe => Err("named-pipe IPC is unavailable on this platform".into()),
        }
    }

    #[cfg(unix)]
    async fn request_unix(&self, request: &DaemonRequest) -> Result<DaemonResponse, String> {
        use tokio::net::UnixStream;
        let stream = tokio::time::timeout(
            std::time::Duration::from_millis(self.config.request_timeout_ms),
            UnixStream::connect(&self.config.endpoint),
        )
        .await
        .map_err(|_| "daemon connection timed out".to_string())?
        .map_err(|error| format!("daemon unavailable: {error}"))?;
        exchange_stream(stream, request, self.config.request_timeout_ms).await
    }

    #[cfg(not(unix))]
    async fn request_unix(&self, _request: &DaemonRequest) -> Result<DaemonResponse, String> {
        Err("Unix socket IPC is unavailable on this platform".into())
    }

    #[cfg(windows)]
    async fn request_named_pipe(&self, request: &DaemonRequest) -> Result<DaemonResponse, String> {
        use tokio::net::windows::named_pipe::ClientOptions;
        let client = tokio::time::timeout(
            std::time::Duration::from_millis(self.config.request_timeout_ms),
            async {
                let client = ClientOptions::new()
                    .open(&self.config.endpoint)
                    .map_err(|error| std::io::Error::other(error.to_string()))?;
                Ok::<_, std::io::Error>(client)
            },
        )
        .await
        .map_err(|_| "daemon connection timed out".to_string())?
        .map_err(|error| format!("daemon unavailable: {error}"))?;
        exchange_stream(client, request, self.config.request_timeout_ms).await
    }

    pub fn config(&self) -> &DaemonConfig {
        &self.config
    }
}

async fn exchange_stream<S>(
    stream: S,
    request: &DaemonRequest,
    timeout_ms: u64,
) -> Result<DaemonResponse, String>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let encoded =
        serde_json::to_vec(request).map_err(|error| format!("request encoding failed: {error}"))?;
    if encoded.len() > MAX_REQUEST_BYTES {
        return Err("request exceeds the daemon size limit".into());
    }

    let (read_half, mut writer) = tokio::io::split(stream);
    writer
        .write_all(&encoded)
        .await
        .map_err(|error| format!("daemon write failed: {error}"))?;
    writer
        .write_all(b"\n")
        .await
        .map_err(|error| format!("daemon write failed: {error}"))?;
    writer
        .flush()
        .await
        .map_err(|error| format!("daemon write failed: {error}"))?;

    let mut reader = BufReader::new(read_half);
    let mut line = Vec::new();
    tokio::time::timeout(
        std::time::Duration::from_millis(timeout_ms),
        reader.read_until(b'\n', &mut line),
    )
    .await
    .map_err(|_| "daemon response timed out".to_string())?
    .map_err(|error| format!("daemon read failed: {error}"))?;
    if line.len() > MAX_REQUEST_BYTES {
        return Err("daemon response exceeds the size limit".into());
    }
    serde_json::from_slice(&line).map_err(|error| format!("invalid daemon response: {error}"))
}

pub async fn serve(config: DaemonConfig) -> Result<(), String> {
    config
        .validate()
        .map_err(|error| format!("invalid configuration: {error}"))?;
    config
        .ensure_directories()
        .map_err(|error| format!("configuration error: {error}"))?;

    let started = Arc::new(Instant::now());
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    match config.transport {
        IpcTransport::UnixSocket => serve_unix(config, started, shutdown_tx, shutdown_rx).await,
        IpcTransport::NamedPipe => {
            serve_named_pipe(config, started, shutdown_tx, shutdown_rx).await
        }
    }
}

#[cfg(unix)]
async fn serve_unix(
    config: DaemonConfig,
    started: Arc<Instant>,
    shutdown_tx: watch::Sender<bool>,
    mut shutdown_rx: watch::Receiver<bool>,
) -> Result<(), String> {
    use tokio::net::UnixListener;

    let socket_path = std::path::PathBuf::from(&config.endpoint);
    if let Some(parent) = socket_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("could not create socket directory: {error}"))?;
    }
    if socket_path.exists() {
        if UnixListener::bind(&socket_path).is_ok() {
            let _ = std::fs::remove_file(&socket_path);
        } else {
            let path = socket_path.clone();
            if is_socket_owned_by_daemon(&path).await {
                std::fs::remove_file(&path)
                    .map_err(|error| format!("could not remove stale socket: {error}"))?;
            } else {
                return Err(format!(
                    "socket already exists and is not owned by this daemon: {}",
                    path.display()
                ));
            }
        }
    }
    let listener = UnixListener::bind(&socket_path)
        .map_err(|error| format!("could not bind Unix socket: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&socket_path, std::fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("could not set socket permissions: {error}"))?;
    }

    tracing::info!("oxendockd listening on Unix socket {}", config.endpoint);
    loop {
        tokio::select! {
            accepted = listener.accept() => {
                match accepted {
                    Ok((stream, _)) => {
                        let config = config.clone();
                        let started = Arc::clone(&started);
                        let shutdown_tx = shutdown_tx.clone();
                        tokio::spawn(async move {
                            handle_connection(stream, config, started, shutdown_tx).await;
                        });
                    }
                    Err(error) => tracing::warn!("Unix socket accept failed: {error}"),
                }
            }
            changed = shutdown_rx.changed() => {
                if changed.is_ok() && *shutdown_rx.borrow() {
                    break;
                }
            }
        }
    }
    let _ = std::fs::remove_file(&socket_path);
    tracing::info!("oxendockd stopped");
    Ok(())
}

#[cfg(not(unix))]
async fn serve_unix(
    _config: DaemonConfig,
    _started: Arc<Instant>,
    _shutdown_tx: watch::Sender<bool>,
    _shutdown_rx: watch::Receiver<bool>,
) -> Result<(), String> {
    Err("Unix socket IPC is unavailable on this platform".into())
}

#[cfg(windows)]
async fn serve_named_pipe(
    config: DaemonConfig,
    started: Arc<Instant>,
    shutdown_tx: watch::Sender<bool>,
    mut shutdown_rx: watch::Receiver<bool>,
) -> Result<(), String> {
    use tokio::net::windows::named_pipe::ServerOptions;

    tracing::info!("oxendockd listening on named pipe {}", config.endpoint);
    loop {
        let server = ServerOptions::new()
            .create(&config.endpoint)
            .map_err(|error| format!("could not create named pipe: {error}"))?;
        tokio::select! {
            connected = server.connect() => {
                match connected {
                    Ok(()) => {
                        let config = config.clone();
                        let started = Arc::clone(&started);
                        let shutdown_tx = shutdown_tx.clone();
                        tokio::spawn(async move {
                            handle_connection(server, config, started, shutdown_tx).await;
                        });
                    }
                    Err(error) => tracing::warn!("named pipe connect failed: {error}"),
                }
            }
            changed = shutdown_rx.changed() => {
                if changed.is_ok() && *shutdown_rx.borrow() {
                    break;
                }
            }
        }
    }
    tracing::info!("oxendockd stopped");
    Ok(())
}

#[cfg(not(windows))]
async fn serve_named_pipe(
    _config: DaemonConfig,
    _started: Arc<Instant>,
    _shutdown_tx: watch::Sender<bool>,
    _shutdown_rx: watch::Receiver<bool>,
) -> Result<(), String> {
    Err("named-pipe IPC is unavailable on this platform".into())
}

async fn handle_connection<S>(
    stream: S,
    config: DaemonConfig,
    started: Arc<Instant>,
    shutdown_tx: watch::Sender<bool>,
) where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut reader = BufReader::new(read_half);
    let mut line = Vec::new();
    match tokio::time::timeout(
        std::time::Duration::from_millis(config.request_timeout_ms),
        reader.read_until(b'\n', &mut line),
    )
    .await
    {
        Ok(Ok(_)) => {}
        Ok(Err(error)) => tracing::warn!("IPC read failed: {error}"),
        Err(_) => tracing::warn!("IPC request timed out"),
    }
    if line.len() > MAX_REQUEST_BYTES {
        let response = DaemonResponse::failure(
            "unknown".into(),
            "REQUEST_TOO_LARGE",
            "request exceeds the daemon size limit",
        );
        write_response(&mut write_half, &response).await;
        return;
    }

    let request: DaemonRequest = match serde_json::from_slice(&line) {
        Ok(request) => request,
        Err(error) => {
            let response = DaemonResponse::failure(
                "unknown".into(),
                "MALFORMED_REQUEST",
                format!("malformed JSON: {error}"),
            );
            write_response(&mut write_half, &response).await;
            return;
        }
    };
    let response = handle_request(request, &config, &started, shutdown_tx).await;
    write_response(&mut write_half, &response).await;
}

async fn handle_request(
    request: DaemonRequest,
    config: &DaemonConfig,
    started: &Arc<Instant>,
    shutdown_tx: watch::Sender<bool>,
) -> DaemonResponse {
    if request.protocol_version != PROTOCOL_VERSION {
        return DaemonResponse::failure(
            request.request_id,
            "UNSUPPORTED_PROTOCOL",
            format!("supported protocol is {PROTOCOL_VERSION}"),
        );
    }
    match request.operation.as_str() {
        "health" => DaemonResponse::success(
            request.request_id,
            json!({
                "status": "running",
                "daemon_version": config.version,
                "protocol_version": PROTOCOL_VERSION,
                "uptime_seconds": started.elapsed().as_secs(),
                "platform": std::env::consts::OS,
                "timestamp": chrono_string(),
            }),
        ),
        "version" => DaemonResponse::success(
            request.request_id,
            json!({
                "oxendock_version": env!("CARGO_PKG_VERSION"),
                "daemon_version": config.version,
                "protocol_version": PROTOCOL_VERSION,
                "build_target": std::env::consts::ARCH,
            }),
        ),
        "info" => DaemonResponse::success(
            request.request_id,
            json!({
                "os": std::env::consts::OS,
                "architecture": std::env::consts::ARCH,
                "process_id": std::process::id(),
                "data_directory": config.data_dir,
                "ipc_transport": config.transport.label(),
                "ipc_endpoint": config.endpoint,
                "docker_runtime_verified": false,
            }),
        ),
        "shutdown" => {
            let response =
                DaemonResponse::success(request.request_id, json!({"status": "shutting_down"}));
            let _ = shutdown_tx.send(true);
            response
        }
        _ => DaemonResponse::failure(
            request.request_id,
            "UNKNOWN_OPERATION",
            format!("unknown operation: {}", request.operation),
        ),
    }
}

async fn write_response<S>(writer: &mut S, response: &DaemonResponse)
where
    S: tokio::io::AsyncWrite + Unpin,
{
    let Ok(mut encoded) = serde_json::to_vec(response) else {
        tracing::error!("could not encode daemon response");
        return;
    };
    encoded.push(b'\n');
    if let Err(error) = writer.write_all(&encoded).await {
        tracing::warn!("IPC response write failed: {error}");
    }
}

fn chrono_string() -> String {
    #[cfg(unix)]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        seconds.to_string()
    }
    #[cfg(windows)]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        seconds.to_string()
    }
}

#[cfg(unix)]
async fn is_socket_owned_by_daemon(path: &std::path::Path) -> bool {
    use tokio::net::UnixStream;
    matches!(
        tokio::time::timeout(
            std::time::Duration::from_millis(500),
            UnixStream::connect(path),
        )
        .await,
        Ok(Ok(_))
    )
}
