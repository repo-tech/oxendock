// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Application commands and events exchanged between UI and background runtime.

use crate::ai::{AiProfile, providers::AiReply};
use crate::cloud::search::RegistrySearchResult;
use crate::docker::compose::{ComposeAction, ComposeEnvironment, ComposeProject};
use crate::docker::connection::{DockerStorageSummary, EngineMetadata, StructuredError};
use crate::docker::containers::{ContainerStatsSnapshot, CreateContainerSpec};
use crate::docker::images::ImageLayerProgress;
use crate::docker::logs::LogEntry;
use crate::docker::networks::CreateNetworkSpec;
use crate::docker::volumes::CreateVolumeSpec;
use crate::state::app_state::{ActivityEntry, DiskInfo, EngineStatus};
use crate::system::cpu::HostMetricsSnapshot;

/// Commands sent from the UI to the background runtime.
#[derive(Debug, Clone)]
pub enum Command {
    // System & daemon
    RefreshSystemInformation,
    ConnectDocker,
    /// Automatic recovery request; the runtime applies its shared retry gate.
    ReconnectDocker,
    PingDocker,
    FetchEngineMetadata,
    FetchDockerStorage,
    StartDockerDesktop,
    InstallDockerDesktop,
    RefreshDaemon,
    StartDaemon,
    StopDaemon,
    Shutdown,

    // Containers
    ListContainers,
    CreateContainer(CreateContainerSpec),
    StartContainer(String),
    StopContainer(String, u64),
    RestartContainer(String, u64),
    PauseContainer(String),
    UnpauseContainer(String),
    KillContainer(String),
    RenameContainer(String, String),
    RemoveContainer(String, bool, bool), // (id, force, remove_volumes)
    PruneContainers,
    InspectContainer(String),
    FetchContainerStats(String),

    // Container logs (streaming + cancellation)
    StreamLogs(String),
    StopLogStream,
    ContainerLogContainerStopped(String),

    // Container interactive exec terminal
    StartExecSession {
        container_id: String,
        shell: Option<String>,
        cols: u16,
        rows: u16,
    },
    SendExecInput(Vec<u8>),
    ResizeExec {
        cols: u16,
        rows: u16,
    },
    StopExecSession,

    // Images
    ListImages,
    InspectImage(String),
    FetchImageHistory(String),
    TagImage {
        source: String,
        repo: String,
        tag: String,
    },
    RemoveImage {
        reference: String,
        force: bool,
    },
    PruneImages {
        dangling_only: bool,
    },
    PullImage {
        repository: String,
        tag: String,
        registry_id: Option<String>,
    },
    PushImage {
        reference: String,
        registry_id: Option<String>,
    },
    CancelImageTransfer,

    // Volumes
    ListVolumes,
    CreateVolume(CreateVolumeSpec),
    InspectVolume(String),
    RemoveVolume {
        name: String,
        force: bool,
    },
    PruneVolumes,

    // Networks
    ListNetworks,
    CreateNetwork(CreateNetworkSpec),
    InspectNetwork(String),
    RemoveNetwork(String),
    ConnectNetwork(String, String),    // network ID, container ID
    DisconnectNetwork(String, String), // network ID, container ID
    PruneNetworks,

    // Compose
    DetectCompose,
    ListComposeProjects,
    RunComposeAction {
        project: Option<String>,
        file: Option<String>,
        action: ComposeAction,
    },

    // Cloud Hub / Registry search
    SearchDockerHub(String),

    // Native OS Pickers (non-blocking)
    PickComposeFile,
    PickEnvFile,
    PickMountFolder,

    // Oxen AI
    DetectOllama(String),
    TestAiConnection(AiProfile),
    SendAiPrompt {
        profile: AiProfile,
        prompt: String,
        docker_context: Option<String>,
    },
    CancelAiPrompt,
}

/// Events produced by the background runtime and consumed by the UI.
#[derive(Debug, Clone)]
pub enum Event {
    // System & daemon
    SystemInformationUpdated(DiskInfo),
    AllDisksUpdated(Vec<DiskInfo>),
    HostMetricsUpdated(HostMetricsSnapshot),
    EngineConnectionChanged(EngineStatus),
    EngineConnectionGeneration(u64),
    EngineMetadataUpdated(Box<EngineMetadata>),
    DockerStorageUpdated(DockerStorageSummary),
    DaemonConnectionChanged(crate::daemon::transport::DaemonStatus),
    DaemonInfo(serde_json::Value),

    // Errors & notifications
    OperationFailed(String),
    StructuredError(StructuredError),
    OperationSucceeded {
        title: String,
        message: String,
    },
    ActivityEvent(ActivityEntry),

    // Containers
    ContainerList(Vec<bollard::models::ContainerSummary>),
    CreateContainerFailed(String),
    ContainerInspect(Box<bollard::models::ContainerInspectResponse>),
    ContainerStats(ContainerStatsSnapshot),
    ContainerStarted(String),
    ContainerStopped(String),
    ContainerDied(String),
    ContainerProgress(String, String),

    // Logs
    ContainerLogBatch {
        container_id: String,
        subscription_id: u64,
        engine_generation: u64,
        entries: Vec<LogEntry>,
    },
    ContainerLogStreamState {
        container_id: String,
        subscription_id: u64,
        engine_generation: u64,
        status: LogStreamStatus,
    },

    // Interactive exec terminal
    ExecStarted {
        container_id: String,
        exec_id: String,
        shell: String,
    },
    ExecOutput {
        exec_id: String,
        text: String,
    },
    ExecExited {
        exec_id: Option<String>,
        exit_code: Option<i64>,
        error: Option<String>,
    },

    // Images
    ImageList(Vec<bollard::models::ImageSummary>),
    ImageInspect {
        reference: String,
        inspect: Box<bollard::models::ImageInspect>,
    },
    ImageInspectFailed {
        reference: String,
        error: String,
    },
    ImageHistory {
        reference: String,
        history: Vec<bollard::models::ImageHistoryResponseItem>,
    },
    ImageHistoryFailed {
        reference: String,
        error: String,
    },
    ImageTransferStarted {
        transfer_id: String,
        reference: String,
        operation: String,
        registry_id: Option<String>,
    },
    ImageLayerProgress {
        transfer_id: String,
        reference: String,
        operation: String,
        layer: ImageLayerProgress,
    },
    ImageTransferFinished {
        transfer_id: String,
        reference: String,
        operation: String,
        error: Option<String>,
    },

    // Volumes
    VolumeList(Vec<bollard::models::Volume>),
    VolumeInspect(Box<bollard::models::Volume>),

    // Networks
    NetworkList(Vec<bollard::models::Network>),
    NetworkInspect(Box<bollard::models::NetworkInspect>),

    // Compose
    ComposeEnvDetected(ComposeEnvironment),
    ComposeProjectList(Vec<ComposeProject>),
    ComposeActionOutput {
        action: String,
        output: String,
        is_error: bool,
    },

    // Cloud Hub
    CloudSearchResults(Vec<RegistrySearchResult>),

    // Native OS Pickers
    ComposeFilePicked(std::path::PathBuf),
    EnvFileImported(Vec<(String, String)>),
    MountFolderPicked(String),

    // Oxen AI
    OllamaModelsDetected(Result<Vec<String>, String>),
    AiConnectionResult(Result<String, String>),
    AiChatChunk(String),
    AiChatResult(Result<AiReply, String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogStreamStatus {
    Starting,
    Reconnecting,
    Active,
    ManualRefreshRequired,
    CapacityReached,
    ContainerUnavailable(String),
    Stopped,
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
