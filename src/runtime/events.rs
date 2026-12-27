//! Application commands and events.
//!
//! Phase 1 implements only the commands/events needed for the working GUI
//! foundation. Additional command/variant types are added in later phases.

use crate::state::app_state::{DiskInfo, EngineStatus};

/// Commands sent from the UI to the background runtime.
#[derive(Debug, Clone)]
pub enum Command {
    /// Refresh host system information (disk, etc.).
    RefreshSystemInformation,
    ConnectDocker,
    StartDockerDesktop,
    InstallDockerDesktop,
    RefreshDaemon,
    StartDaemon,
    StopDaemon,
    /// Request a graceful shutdown of the background runtime.
    Shutdown,
    /// Docker-related commands
    ///
    /// Container management
    ListContainers,
    StartContainer(String),        // container ID/name
    StopContainer(String, u64),    // container ID, timeout
    RestartContainer(String, u64), // container ID, timeout in seconds
    PauseContainer(String),
    UnpauseContainer(String),
    RemoveContainer(String, u64), // container ID, timeout in seconds
    /// Image management
    PullImage(String, String), // repository, tag
    InspectContainer(String),     // container ID/name
    StreamLogs(String),
    ListImages,
    /// Network management
    ListNetworks,
    ConnectNetwork(String, String),    // network ID, container ID
    DisconnectNetwork(String, String), // network ID, container ID
}

/// Events produced by the background runtime and consumed by the UI.
#[derive(Debug, Clone)]
pub enum Event {
    /// Host system information has been refreshed.
    SystemInformationUpdated(DiskInfo),
    /// Engine connection status changed.
    EngineConnectionChanged(EngineStatus),
    DaemonConnectionChanged(crate::daemon::transport::DaemonStatus),
    DaemonInfo(serde_json::Value),
    /// A background operation failed.
    OperationFailed(String),
    /// Docker-related events
    ContainerStarted(String), // container ID
    ContainerStopped(String),          // container ID
    ContainerDied(String),             // container ID
    ContainerProgress(String, String), // container ID, status
    ContainerList(Vec<bollard::models::ContainerSummary>),
    ContainerInspect(Box<bollard::models::ContainerInspectResponse>),
    ContainerLogs(Vec<String>),
    ImageList(Vec<bollard::models::ImageSummary>),
    NetworkList(Vec<bollard::models::Network>),
    ImagePullProgress(String, f32), // image ID, progress
}

impl From<DiskInfo> for Event {
    fn from(disk: DiskInfo) -> Self {
        Event::SystemInformationUpdated(disk)
    }
}

impl From<EngineStatus> for Event {
    fn from(status: EngineStatus) -> Self {
        Event::EngineConnectionChanged(status)
    }
}

impl From<String> for Event {
    fn from(s: String) -> Self {
        Event::ContainerStarted(s)
    }
}
