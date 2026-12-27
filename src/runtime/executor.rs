//! Background Tokio runtime and command/event loop.
//!
//! A single, long-lived runtime owns all background work. The UI never creates
//! a runtime and never performs blocking I/O.

use crate::daemon::{DaemonClient, DaemonConfig, DaemonStatus};
use crate::docker::DockerService;
use crate::runtime::events::{Command, Event};
use crate::state::app_state::EngineStatus;
use crate::system::disk::gather_disk_info;
use bollard::models::{NetworkConnectRequest, NetworkDisconnectRequest};
use bollard::query_parameters::{
    CreateImageOptionsBuilder, ListContainersOptionsBuilder, ListImagesOptionsBuilder,
    LogsOptionsBuilder, RemoveContainerOptionsBuilder, RestartContainerOptionsBuilder,
    StopContainerOptionsBuilder,
};
use futures_util::StreamExt;
use tokio::sync::mpsc;

#[allow(dead_code)]
/// Bound on the command channel from UI to runtime.
const COMMAND_CHANNEL_CAP: usize = 32;

/// Bound on the event channel from runtime to UI.
#[allow(dead_code)]
const EVENT_CHANNEL_CAP: usize = 32;

fn friendly_docker_error(detail: &str) -> String {
    let lower = detail.to_lowercase();
    if lower.contains("hyper legacy") || lower.contains("connect") && lower.contains("pipe") {
        "Docker Engine is unavailable. Start Docker Desktop, then retry.".to_string()
    } else if lower.contains("permission denied") || lower.contains("access is denied") {
        "Docker Engine denied access. Check Docker Desktop access and Windows permissions."
            .to_string()
    } else if lower.contains("no such host") || lower.contains("connection refused") {
        "Docker Engine is not reachable at the configured address.".to_string()
    } else {
        detail.to_string()
    }
}

/// The application background runtime.
///
/// Holds one Tokio runtime plus the command sender (handed to the UI) and
/// event receiver (handed to the UI). Dropping it shuts down the runtime and
/// all spawned tasks.
pub struct Runtime {
    inner: tokio::runtime::Runtime,
    command_tx: mpsc::UnboundedSender<Command>,
    #[allow(dead_code)]
    event_tx: mpsc::UnboundedSender<Event>,
}

impl Runtime {
    /// Create the runtime and start the command-processing task.
    ///
    /// Returns the runtime and the event receiver that the UI polls each frame.
    pub fn new() -> anyhow::Result<(Self, mpsc::UnboundedReceiver<Event>)> {
        let inner = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("oxendock-runtime")
            .enable_all()
            .build()?;

        let (command_tx, command_rx) = mpsc::unbounded_channel::<Command>();
        let (event_tx, event_rx) = mpsc::unbounded_channel::<Event>();

        let rt = Self {
            inner,
            command_tx,
            event_tx: event_tx.clone(),
        };

        rt.spawn_command_loop(command_rx, event_tx);

        Ok((rt, event_rx))
    }

    /// Cloneable handle to send commands from the UI to the background runtime.
    pub fn command_tx(&self) -> mpsc::UnboundedSender<Command> {
        self.command_tx.clone()
    }

    /// Spawn a background task on the shared runtime.
    pub fn spawn<F>(&self, future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.inner.spawn(future)
    }

    /// Block the calling thread on a future (used only at startup, not in the
    /// UI render loop).
    pub fn block_on<F: std::future::Future>(&self, future: F) -> F::Output {
        self.inner.block_on(future)
    }

    /// Gracefully shut down the runtime and wait for background tasks to finish.
    pub fn shutdown(self) {
        drop(self.inner);
    }

    fn spawn_command_loop(
        &self,
        mut command_rx: mpsc::UnboundedReceiver<Command>,
        event_tx: mpsc::UnboundedSender<Event>,
    ) {
        let _handle = self.inner.handle().clone();
        self.inner.spawn(async move {
            let mut docker: Option<DockerService> = None;
            while let Some(cmd) = command_rx.recv().await {
                match cmd {
                    Command::RefreshDaemon => {
                        let _ = event_tx.send(Event::DaemonConnectionChanged(DaemonStatus::Connecting));
                        match DaemonConfig::from_environment() {
                            Ok(config) => {
                                let client = DaemonClient::new(config);
                                match client.request("health").await {
                                    Ok(response) if response.success => {
                                        let _ = event_tx.send(Event::DaemonConnectionChanged(
                                            DaemonStatus::Connected,
                                        ));
                                        if let Ok(info_response) = client.request("info").await
                                            && info_response.success
                                            && let Some(result) = info_response.result
                                        {
                                            let _ = event_tx.send(Event::DaemonInfo(result));
                                        }
                                    }
                                    Ok(response) => {
                                        let detail = response
                                            .error
                                            .map(|error| format!("{}: {}", error.code, error.message))
                                            .unwrap_or_else(|| "daemon request failed".into());
                                        let _ = event_tx.send(Event::DaemonConnectionChanged(
                                            DaemonStatus::Error(detail),
                                        ));
                                    }
                                    Err(error) => {
                                        let _ = event_tx.send(Event::DaemonConnectionChanged(
                                            DaemonStatus::Disconnected,
                                        ));
                                        tracing::debug!("daemon unavailable: {error}");
                                    }
                                }
                            }
                            Err(error) => {
                                let _ = event_tx.send(Event::DaemonConnectionChanged(
                                    DaemonStatus::Error(error),
                                ));
                            }
                        }
                    }
                    Command::StartDaemon => {
                        let config = match DaemonConfig::from_environment() {
                            Ok(config) => config,
                            Err(error) => {
                                let _ = event_tx.send(Event::DaemonConnectionChanged(
                                    DaemonStatus::Error(error),
                                ));
                                continue;
                            }
                        };
                        let daemon_path = if let Ok(current) = std::env::current_exe() {
                            current.parent().map_or_else(
                                || std::path::PathBuf::from("oxendockd"),
                                |parent| {
                                    #[cfg(windows)]
                                    {
                                        let candidate = parent.join("oxendockd.exe");
                                        if candidate.is_file() { candidate } else { std::path::PathBuf::from("oxendockd.exe") }
                                    }
                                    #[cfg(not(windows))]
                                    {
                                        let candidate = parent.join("oxendockd");
                                        if candidate.is_file() { candidate } else { std::path::PathBuf::from("oxendockd") }
                                    }
                                },
                            )
                        } else {
                            #[cfg(windows)]
                            { std::path::PathBuf::from("oxendockd.exe") }
                            #[cfg(not(windows))]
                            { std::path::PathBuf::from("oxendockd") }
                        };
                        let mut command = std::process::Command::new(daemon_path);
                        command.env("OXENDOCK_IPC_ENDPOINT", &config.endpoint);
                        command.env("OXENDOCK_DATA_DIR", &config.data_dir);
                        match command.spawn() {
                            Ok(_) => {
                                let _ = event_tx.send(Event::DaemonConnectionChanged(
                                    DaemonStatus::Connecting,
                                ));
                            }
                            Err(error) => {
                                let _ = event_tx.send(Event::DaemonConnectionChanged(
                                    DaemonStatus::Error(format!("could not start daemon: {error}")),
                                ));
                            }
                        }
                    }
                    Command::StopDaemon => {
                        if let Ok(config) = DaemonConfig::from_environment() {
                            let client = DaemonClient::new(config);
                            match client.request("shutdown").await {
                                Ok(response) if response.success => {
                                    let _ = event_tx.send(Event::DaemonConnectionChanged(
                                        DaemonStatus::Disconnected,
                                    ));
                                }
                                Ok(response) => {
                                    let detail = response
                                        .error
                                        .map(|error| format!("{}: {}", error.code, error.message))
                                        .unwrap_or_else(|| "daemon shutdown failed".into());
                                    let _ = event_tx.send(Event::DaemonConnectionChanged(
                                        DaemonStatus::Error(detail),
                                    ));
                                }
                                Err(error) => {
                                    let _ = event_tx.send(Event::DaemonConnectionChanged(
                                        DaemonStatus::Disconnected,
                                    ));
                                    tracing::debug!("daemon shutdown failed: {error}");
                                }
                            }
                        }
                    }
                    Command::ConnectDocker => {
                        let _ = event_tx.send(Event::from(EngineStatus::Connecting));
                        match DockerService::connect_with_health().await {
                            Ok(service) => {
                                let _ = event_tx.send(Event::from(EngineStatus::Connected));
                                docker = Some(service);
                            }
                            Err(error) => {
                                let message = friendly_docker_error(&error.to_string());
                                let _ = event_tx.send(Event::OperationFailed(message.clone()));
                                let _ =
                                    event_tx.send(Event::from(EngineStatus::Disconnected(message)));
                            }
                        }
                    }
                    Command::StartDockerDesktop => {
                        #[cfg(windows)]
                        {
                            let docker_cli = r"C:\Program Files\Docker\Docker\resources\bin\docker.exe";
                            if std::path::Path::new(docker_cli).is_file() {
                                let _ = std::process::Command::new(docker_cli)
                                    .args(["desktop", "restart"])
                                    .spawn();
                            }
                            let candidates = [
                                std::env::var_os("ProgramFiles").map(|root| {
                                    std::path::PathBuf::from(root).join(r"Docker\Docker\Docker Desktop.exe")
                                }),
                                std::env::var_os("ProgramFiles").map(|root| {
                                    std::path::PathBuf::from(root).join(r"Docker\Docker\frontend\Docker Desktop.exe")
                                }),
                                std::env::var_os("LOCALAPPDATA").map(|root| {
                                    std::path::PathBuf::from(root).join(r"Docker\Docker Desktop.exe")
                                }),
                                std::env::var_os("LOCALAPPDATA").map(|root| {
                                    std::path::PathBuf::from(root).join(r"Programs\DockerDesktop\Docker Desktop.exe")
                                }),
                                Some(std::path::PathBuf::from(r"C:\Program Files\Docker\Docker\Docker Desktop.exe")),
                                Some(std::path::PathBuf::from(r"C:\Program Files\Docker\Docker\frontend\Docker Desktop.exe")),
                            ];
                            let executable = candidates
                                .into_iter()
                                .flatten()
                                .find(|candidate| candidate.is_file());
                            if let Some(executable) = executable
                                && std::process::Command::new(executable).spawn().is_ok()
                            {
                                let backend = std::path::PathBuf::from(r"C:\Program Files\Docker\Docker\resources\com.docker.backend.exe");
                                if backend.is_file() {
                                    let _ = std::process::Command::new(&backend)
                                        .spawn();
                                }
                                let _ = event_tx.send(Event::OperationFailed(
                                    "Docker Desktop is starting. Retry in a few seconds.".into(),
                                ));
                            } else {
                                let _ = event_tx.send(Event::OperationFailed(
                                    "Docker Desktop is not installed or was found in an unexpected location.".into(),
                                ));
                            }
                        }
                        #[cfg(not(windows))]
                        {
                            let _ = event_tx.send(Event::OperationFailed(
                                "Docker Desktop startup is available only on Windows.".into(),
                            ));
                        }
                    }
                    Command::InstallDockerDesktop => {
                        #[cfg(windows)]
                        {
                            let result = std::process::Command::new("winget")
                                .args([
                                    "install",
                                    "--exact",
                                    "--id",
                                    "Docker.DockerDesktop",
                                    "--force",
                                    "--accept-package-agreements",
                                    "--accept-source-agreements",
                                ])
                                .spawn();
                            match result {
                                Ok(_) => {
                                    let _ = event_tx.send(Event::OperationFailed(
                                        "Docker Desktop installation started. Complete the installer, restart Docker Desktop, then retry."
                                            .into(),
                                    ));
                                }
                                Err(error) => {
                                    let _ = event_tx.send(Event::OperationFailed(format!(
                                        "Could not start Docker Desktop installation: {error}"
                                    )));
                                }
                            }
                        }
                        #[cfg(not(windows))]
                        {
                            let _ = event_tx.send(Event::OperationFailed(
                                "Docker Desktop installation is available only on Windows."
                                    .into(),
                            ));
                        }
                    }
                    Command::RefreshSystemInformation => {
                        // Gather disk info off the async thread pool (blocking sysinfo call).
                        let result = tokio::task::spawn_blocking(gather_disk_info).await;
                        match result {
                            Ok(Some(disk)) => {
                                let _ = event_tx.send(Event::from(disk));
                            }
                            Ok(None) => {
                                let _ = event_tx.send(Event::OperationFailed(
                                    "no host disk information available".into(),
                                ));
                            }
                            Err(err) => {
                                let _ = event_tx.send(Event::OperationFailed(format!(
                                    "system refresh failed: {}",
                                    err
                                )));
                            }
                        }
                    }
                    Command::ListContainers => {
                        if let Some(service) = &docker {
                            let options = ListContainersOptionsBuilder::default().all(true).build();
                            match service.client().list_containers(Some(options)).await {
                                Ok(containers) => {
                                    let _ = event_tx.send(Event::ContainerList(containers));
                                }
                                Err(error) => {
                                    let _ = event_tx.send(Event::OperationFailed(format!(
                                        "failed to list containers: {error}"
                                    )));
                                }
                            }
                        } else {
                            let _ = event_tx
                                .send(Event::OperationFailed("Docker is not connected".into()));
                        }
                    }
                    Command::StartContainer(id) => {
                        if let Some(service) = &docker {
                            if let Err(error) = service.client().start_container(&id, None).await {
                                let _ = event_tx.send(Event::OperationFailed(format!(
                                    "failed to start container {id}: {error}"
                                )));
                            } else {
                                let _ = event_tx.send(Event::ContainerStarted(id));
                            }
                        }
                    }
                    Command::StopContainer(id, timeout) => {
                        if let Some(service) = &docker {
                            let options = StopContainerOptionsBuilder::default()
                                .t(timeout.min(i32::MAX as u64) as i32)
                                .build();
                            if let Err(error) =
                                service.client().stop_container(&id, Some(options)).await
                            {
                                let _ = event_tx.send(Event::OperationFailed(format!(
                                    "failed to stop container {id}: {error}"
                                )));
                            } else {
                                let _ = event_tx.send(Event::ContainerStopped(id));
                            }
                        }
                    }
                    Command::RestartContainer(id, timeout) => {
                        if let Some(service) = &docker {
                            let options = RestartContainerOptionsBuilder::default()
                                .t(timeout.min(i32::MAX as u64) as i32)
                                .build();
                            if let Err(error) =
                                service.client().restart_container(&id, Some(options)).await
                            {
                                let _ = event_tx.send(Event::OperationFailed(format!(
                                    "failed to restart container {id}: {error}"
                                )));
                            } else {
                                let _ =
                                    event_tx.send(Event::ContainerProgress(id, "Restarted".into()));
                            }
                        }
                    }
                    Command::PauseContainer(id) => {
                        if let Some(service) = &docker {
                            if let Err(error) = service.client().pause_container(&id).await {
                                let _ = event_tx.send(Event::OperationFailed(format!(
                                    "failed to pause container {id}: {error}"
                                )));
                            } else {
                                let _ =
                                    event_tx.send(Event::ContainerProgress(id, "Paused".into()));
                            }
                        }
                    }
                    Command::UnpauseContainer(id) => {
                        if let Some(service) = &docker {
                            if let Err(error) = service.client().unpause_container(&id).await {
                                let _ = event_tx.send(Event::OperationFailed(format!(
                                    "failed to unpause container {id}: {error}"
                                )));
                            } else {
                                let _ =
                                    event_tx.send(Event::ContainerProgress(id, "Running".into()));
                            }
                        }
                    }
                    Command::RemoveContainer(id, _timeout) => {
                        if let Some(service) = &docker {
                            let options = RemoveContainerOptionsBuilder::default()
                                .force(false)
                                .build();
                            if let Err(error) =
                                service.client().remove_container(&id, Some(options)).await
                            {
                                let _ = event_tx.send(Event::OperationFailed(format!(
                                    "failed to remove container {id}: {error}"
                                )));
                            } else {
                                let _ =
                                    event_tx.send(Event::ContainerProgress(id, "Removed".into()));
                            }
                        }
                    }
                    Command::InspectContainer(id) => {
                        if let Some(service) = &docker {
                            match service.client().inspect_container(&id, None).await {
                                Ok(details) => {
                                    let _ =
                                        event_tx.send(Event::ContainerInspect(Box::new(details)));
                                }
                                Err(error) => {
                                    let _ = event_tx.send(Event::OperationFailed(format!(
                                        "failed to inspect container {id}: {error}"
                                    )));
                                }
                            }
                        }
                    }
                    Command::StreamLogs(id) => {
                        if let Some(service) = &docker {
                            let options = LogsOptionsBuilder::default()
                                .stdout(true)
                                .stderr(true)
                                .timestamps(true)
                                .tail("200")
                                .build();
                            let mut stream = service.client().logs(&id, Some(options));
                            let mut lines = Vec::new();
                            while let Some(output) = stream.next().await {
                                match output {
                                    Ok(bollard::container::LogOutput::StdOut { message }) => {
                                        if let Ok(line) = String::from_utf8(message.to_vec()) {
                                            lines.push(line);
                                        }
                                    }
                                    Ok(bollard::container::LogOutput::StdErr { message }) => {
                                        if let Ok(line) = String::from_utf8(message.to_vec()) {
                                            lines.push(line);
                                        }
                                    }
                                    Ok(_) => {}
                                    Err(error) => {
                                        let _ = event_tx.send(Event::OperationFailed(format!(
                                            "failed to stream logs for {id}: {error}"
                                        )));
                                        break;
                                    }
                                }
                            }
                            let _ = event_tx.send(Event::ContainerLogs(lines));
                        }
                    }
                    Command::ListImages => {
                        if let Some(service) = &docker {
                            let options = ListImagesOptionsBuilder::default().all(true).build();
                            match service.client().list_images(Some(options)).await {
                                Ok(images) => {
                                    let _ = event_tx.send(Event::ImageList(images));
                                }
                                Err(error) => {
                                    let _ = event_tx.send(Event::OperationFailed(format!(
                                        "failed to list images: {error}"
                                    )));
                                }
                            }
                        }
                    }
                    Command::PullImage(repository, tag) => {
                        if let Some(service) = &docker {
                            let options = CreateImageOptionsBuilder::default()
                                .from_image(&repository)
                                .tag(&tag)
                                .build();
                            let mut stream =
                                service.client().create_image(Some(options), None, None);
                            while let Some(result) = stream.next().await {
                                match result {
                                    Ok(info) => {
                                        let status =
                                            info.status.unwrap_or_else(|| "Pulling".into());
                                        let progress_text = info
                                            .progress_detail
                                            .and_then(|detail| {
                                                match (detail.current, detail.total) {
                                                    (Some(current), Some(total)) if total > 0 => {
                                                        Some(format!("{}%", current * 100 / total))
                                                    }
                                                    _ => None,
                                                }
                                            })
                                            .unwrap_or_default();
                                        let message = if progress_text.is_empty() {
                                            status
                                        } else {
                                            format!("{status}: {progress_text}")
                                        };
                                        let _ = event_tx.send(Event::ImagePullProgress(
                                            format!("{repository}:{tag}"),
                                            0.0,
                                        ));
                                        let _ = event_tx.send(Event::ContainerProgress(
                                            format!("{repository}:{tag}"),
                                            message,
                                        ));
                                    }
                                    Err(error) => {
                                        let _ = event_tx.send(Event::OperationFailed(format!(
                                            "failed to pull {repository}:{tag}: {error}"
                                        )));
                                        break;
                                    }
                                }
                            }
                            let _ = event_tx.send(Event::ContainerProgress(
                                format!("{repository}:{tag}"),
                                "Pull complete".into(),
                            ));
                        }
                    }
                    Command::ListNetworks => {
                        if let Some(service) = &docker {
                            match service.client().list_networks(None).await {
                                Ok(networks) => {
                                    let _ = event_tx.send(Event::NetworkList(networks));
                                }
                                Err(error) => {
                                    let _ = event_tx.send(Event::OperationFailed(format!(
                                        "failed to list networks: {error}"
                                    )));
                                }
                            }
                        }
                    }
                    Command::ConnectNetwork(network, container) => {
                        if let Some(service) = &docker {
                            let request = NetworkConnectRequest {
                                container,
                                endpoint_config: None,
                            };
                            if let Err(error) =
                                service.client().connect_network(&network, request).await
                            {
                                let _ = event_tx.send(Event::OperationFailed(format!(
                                    "failed to connect network {network}: {error}"
                                )));
                            } else {
                                let _ = event_tx.send(Event::ContainerProgress(
                                    network,
                                    "Container connected".into(),
                                ));
                            }
                        }
                    }
                    Command::DisconnectNetwork(network, container) => {
                        if let Some(service) = &docker {
                            let request = NetworkDisconnectRequest {
                                container,
                                force: Some(false),
                            };
                            if let Err(error) =
                                service.client().disconnect_network(&network, request).await
                            {
                                let _ = event_tx.send(Event::OperationFailed(format!(
                                    "failed to disconnect network {network}: {error}"
                                )));
                            } else {
                                let _ = event_tx.send(Event::ContainerProgress(
                                    network,
                                    "Container disconnected".into(),
                                ));
                            }
                        }
                    }
                    Command::Shutdown => break,
                }
            }
        });
    }
}

impl Default for Runtime {
    fn default() -> Self {
        // Default is not meaningful because channels must be paired; use new() instead.
        panic!("Runtime::default is not supported; use Runtime::new()")
    }
}
