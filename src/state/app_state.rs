// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Core application state.
//!
//! Holds navigation, bounded ring buffers, live Docker inventories, host
//! metrics, diagnostics, and UI interaction state. The UI renders exclusively
//! from this state; background tasks produce typed events that update it.

use crate::ai::{
    AiConversation, AiMessage, AiProfile, AiProviderKind, conversations, load_ai_profiles,
};
use crate::cloud::authentication::{RegistryProfile, load_profiles};
use crate::cloud::search::RegistrySearchResult;
use crate::constants;
use crate::docker::compose::{ComposeEnvironment, ComposeProject};
use crate::docker::connection::{DockerStorageSummary, EngineMetadata, StructuredError};
use crate::docker::containers::{
    ContainerSortKey, ContainerStateFilter, ContainerStatsSnapshot, CreateContainerSpec,
};
use crate::docker::images::{ImageFilter, ImageTransferState};
use crate::docker::logs::BoundedLogBuffer;
use crate::docker::networks::CreateNetworkSpec;
use crate::docker::volumes::CreateVolumeSpec;
use crate::state::settings::{Settings, Theme};
use crate::system::cpu::HostMetricsSnapshot;
use bollard::models::{
    ContainerInspectResponse, ContainerSummary, ImageHistoryResponseItem, ImageInspect,
    ImageSummary, Network, NetworkInspect, Volume,
};
use std::collections::{HashMap, HashSet, VecDeque};

/// Navigation group headers in the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavGroup {
    Workspace,
    Development,
    Intelligence,
    System,
}

impl NavGroup {
    pub fn label(self) -> &'static str {
        match self {
            NavGroup::Workspace => "WORKSPACE",
            NavGroup::Development => "DEVELOPMENT",
            NavGroup::Intelligence => "INTELLIGENCE",
            NavGroup::System => "SYSTEM",
        }
    }
}

/// Navigation pages available in the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Dashboard,
    Containers,
    LocalImages,
    Volumes,
    Networks,
    Compose,
    Registries,
    CloudHub,
    OxenAi,
    CommandCenter,
    ResourceMonitor,
    Diagnostics,
    Settings,
}

impl Page {
    pub fn title(&self) -> &'static str {
        match self {
            Page::Dashboard => "Overview",
            Page::Containers => "Containers",
            Page::LocalImages => "Images",
            Page::Volumes => "Volumes",
            Page::Networks => "Networks",
            Page::Compose => "Compose",
            Page::Registries => "Registries",
            Page::CloudHub => "Cloud Hub",
            Page::OxenAi => "Oxen AI",
            Page::CommandCenter => "Command Center",
            Page::ResourceMonitor => "Resource Monitor",
            Page::Diagnostics => "Diagnostics",
            Page::Settings => "Settings",
        }
    }

    pub fn group(&self) -> NavGroup {
        match self {
            Page::Dashboard
            | Page::Containers
            | Page::LocalImages
            | Page::Volumes
            | Page::Networks => NavGroup::Workspace,
            Page::Compose | Page::Registries | Page::CloudHub => NavGroup::Development,
            Page::OxenAi | Page::CommandCenter => NavGroup::Intelligence,
            Page::ResourceMonitor | Page::Diagnostics | Page::Settings => NavGroup::System,
        }
    }

    pub fn shortcut_hint(&self) -> &'static str {
        match self {
            Page::Dashboard => "Ctrl+1",
            Page::Containers => "Ctrl+2",
            Page::LocalImages => "Ctrl+3",
            Page::Volumes => "Ctrl+4",
            Page::Networks => "Ctrl+5",
            Page::Compose => "Ctrl+6",
            Page::Registries => "Ctrl+7",
            Page::CloudHub => "Ctrl+8",
            Page::OxenAi => "Ctrl+9",
            Page::CommandCenter => "Ctrl+K",
            Page::ResourceMonitor => "",
            Page::Diagnostics => "",
            Page::Settings => "Ctrl+,",
        }
    }

    /// All pages in sidebar display order.
    pub fn all() -> [Page; 13] {
        [
            Page::Dashboard,
            Page::Containers,
            Page::LocalImages,
            Page::Volumes,
            Page::Networks,
            Page::Compose,
            Page::Registries,
            Page::CloudHub,
            Page::OxenAi,
            Page::CommandCenter,
            Page::ResourceMonitor,
            Page::Diagnostics,
            Page::Settings,
        ]
    }

    pub fn index(&self) -> usize {
        Self::all().iter().position(|p| *p == *self).unwrap_or(0)
    }
}

/// Active tab inside the Container Details panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ContainerDetailTab {
    #[default]
    Overview,
    Logs,
    Inspect,
    Terminal,
    Stats,
    Environment,
    Ports,
    Mounts,
    Networks,
}

impl ContainerDetailTab {
    pub fn label(self) -> &'static str {
        match self {
            ContainerDetailTab::Overview => "Overview",
            ContainerDetailTab::Logs => "Logs",
            ContainerDetailTab::Inspect => "Inspect",
            ContainerDetailTab::Terminal => "Terminal",
            ContainerDetailTab::Stats => "Stats",
            ContainerDetailTab::Environment => "Environment",
            ContainerDetailTab::Ports => "Ports",
            ContainerDetailTab::Mounts => "Mounts",
            ContainerDetailTab::Networks => "Networks",
        }
    }

    pub fn all() -> [ContainerDetailTab; 9] {
        [
            ContainerDetailTab::Overview,
            ContainerDetailTab::Logs,
            ContainerDetailTab::Inspect,
            ContainerDetailTab::Terminal,
            ContainerDetailTab::Stats,
            ContainerDetailTab::Environment,
            ContainerDetailTab::Ports,
            ContainerDetailTab::Mounts,
            ContainerDetailTab::Networks,
        ]
    }
}

/// Active tab inside the Image Details panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImageDetailTab {
    #[default]
    Overview,
    Tags,
    Layers,
    Config,
    Containers,
}

impl ImageDetailTab {
    pub fn label(self) -> &'static str {
        match self {
            ImageDetailTab::Overview => "Overview",
            ImageDetailTab::Tags => "Tags",
            ImageDetailTab::Layers => "Layers",
            ImageDetailTab::Config => "Config & Env",
            ImageDetailTab::Containers => "Containers",
        }
    }

    pub fn all() -> [ImageDetailTab; 5] {
        [
            ImageDetailTab::Overview,
            ImageDetailTab::Tags,
            ImageDetailTab::Layers,
            ImageDetailTab::Config,
            ImageDetailTab::Containers,
        ]
    }
}

/// Engine connection status reported to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum EngineStatus {
    /// No engine connection check has completed yet.
    #[default]
    NotConfigured,
    /// A connection attempt is in progress.
    Connecting,
    /// Engine is connected and reachable.
    Connected,
    /// Engine is reachable but unhealthy.
    Degraded,
    /// Recovery (e.g. Docker Desktop start/reconnect) is in progress.
    Recovering,
    /// Engine is unavailable on the host.
    Unavailable,
    /// Connection failed with detail.
    Disconnected(String),
}

impl EngineStatus {
    pub fn label(&self) -> &'static str {
        match self {
            EngineStatus::NotConfigured => "Not configured",
            EngineStatus::Connecting => "Connecting...",
            EngineStatus::Connected => "Connected",
            EngineStatus::Degraded => "Degraded",
            EngineStatus::Recovering => "Recovering...",
            EngineStatus::Unavailable => "Unavailable",
            EngineStatus::Disconnected(_) => "Disconnected",
        }
    }

    pub fn is_connected(&self) -> bool {
        matches!(self, EngineStatus::Connected | EngineStatus::Degraded)
    }
}

/// Real host disk information gathered by sysinfo.
#[derive(Debug, Clone, Default)]
pub struct DiskInfo {
    pub name: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_bytes: u64,
    pub available: bool,
}

impl DiskInfo {
    pub fn usage_percent(&self) -> f64 {
        if self.total_bytes == 0 {
            return 0.0;
        }
        let p = (self.used_bytes as f64 / self.total_bytes as f64) * 100.0;
        if p > 100.0 { 100.0 } else { p }
    }

    pub fn free_bytes(&self) -> u64 {
        self.free_bytes
    }

    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }
}

/// Real activity record sourced from Docker Engine events or completed operations.
#[derive(Debug, Clone)]
pub struct ActivityEntry {
    pub timestamp: String,
    pub kind: String,
    pub action: String,
    pub target: String,
    pub detail: String,
}

/// Severity of an in-app notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationLevel {
    Info,
    Success,
    Warning,
    Error,
}

/// User-visible notification item (bounded list).
#[derive(Debug, Clone)]
pub struct NotificationItem {
    pub level: NotificationLevel,
    pub title: String,
    pub message: String,
    pub timestamp: String,
}

/// Pending destructive confirmation modal.
#[derive(Debug, Clone)]
pub enum ConfirmAction {
    RemoveContainer {
        id: String,
        name: String,
        force: bool,
        remove_volumes: bool,
    },
    RemoveSelectedContainers {
        ids: Vec<String>,
        force: bool,
    },
    PruneContainers,
    KillContainer {
        id: String,
        name: String,
    },
    RemoveImage {
        reference: String,
        force: bool,
    },
    PruneImages {
        dangling_only: bool,
    },
    RemoveVolume {
        name: String,
        force: bool,
    },
    PruneVolumes,
    RemoveNetwork {
        id: String,
        name: String,
    },
    PruneNetworks,
    ComposeDown {
        project: String,
        file: Option<String>,
    },
    DeleteRegistry {
        id: String,
        label: String,
    },
}

impl ConfirmAction {
    pub fn title(&self) -> &'static str {
        match self {
            ConfirmAction::RemoveContainer { .. } => "Remove container",
            ConfirmAction::RemoveSelectedContainers { .. } => "Remove selected containers",
            ConfirmAction::PruneContainers => "Prune stopped containers",
            ConfirmAction::KillContainer { .. } => "Kill container",
            ConfirmAction::RemoveImage { .. } => "Remove image",
            ConfirmAction::PruneImages { .. } => "Prune unused images",
            ConfirmAction::RemoveVolume { .. } => "Remove volume",
            ConfirmAction::PruneVolumes => "Prune unused volumes",
            ConfirmAction::RemoveNetwork { .. } => "Remove network",
            ConfirmAction::PruneNetworks => "Prune unused networks",
            ConfirmAction::ComposeDown { .. } => "Remove Compose stack",
            ConfirmAction::DeleteRegistry { .. } => "Delete registry profile",
        }
    }

    pub fn description(&self) -> String {
        match self {
            ConfirmAction::RemoveContainer {
                name,
                force,
                remove_volumes,
                ..
            } => {
                let mut msg = format!("Permanently remove container '{name}'?");
                if *force {
                    msg.push_str(" (Force remove enabled — running process will be terminated.)");
                }
                if *remove_volumes {
                    msg.push_str(" (Anonymous volumes will also be deleted.)");
                }
                msg
            }
            ConfirmAction::RemoveSelectedContainers { ids, force } => format!(
                "Remove {} selected container(s)?{}",
                ids.len(),
                if *force {
                    " Force remove is enabled."
                } else {
                    ""
                }
            ),
            ConfirmAction::PruneContainers => {
                "Remove all stopped containers? Running containers are unaffected.".into()
            }
            ConfirmAction::KillContainer { name, .. } => {
                format!("Send SIGKILL to terminate container '{name}' immediately?")
            }
            ConfirmAction::RemoveImage { reference, force } => format!(
                "Remove image '{reference}'?{}",
                if *force {
                    " Force remove is enabled."
                } else {
                    ""
                }
            ),
            ConfirmAction::PruneImages { dangling_only } => {
                if *dangling_only {
                    "Remove all untagged (dangling) images?".into()
                } else {
                    "Remove all unused images not referenced by any container?".into()
                }
            }
            ConfirmAction::RemoveVolume { name, force } => format!(
                "Permanently delete volume '{name}' and its stored data?{}",
                if *force {
                    " Force remove is enabled."
                } else {
                    ""
                }
            ),
            ConfirmAction::PruneVolumes => {
                "Permanently delete all unused local volumes not attached to any container?".into()
            }
            ConfirmAction::RemoveNetwork { name, .. } => {
                format!("Remove Docker network '{name}'?")
            }
            ConfirmAction::PruneNetworks => "Remove all unused user-defined networks?".into(),
            ConfirmAction::ComposeDown { project, .. } => format!(
                "Run 'compose down' for project '{project}'? Containers and default networks for this stack will be removed."
            ),
            ConfirmAction::DeleteRegistry { label, .. } => {
                format!(
                    "Delete registry profile '{label}' and remove any stored credentials from the OS credential store?"
                )
            }
        }
    }

    pub fn confirm_label(&self) -> &'static str {
        match self {
            ConfirmAction::KillContainer { .. } => "Kill",
            ConfirmAction::PruneContainers
            | ConfirmAction::PruneImages { .. }
            | ConfirmAction::PruneVolumes
            | ConfirmAction::PruneNetworks => "Prune",
            ConfirmAction::ComposeDown { .. } => "Remove stack",
            _ => "Remove",
        }
    }
}

/// Interactive terminal state for the active exec session.
#[derive(Debug, Clone, Default)]
pub struct TerminalSessionState {
    pub active: bool,
    pub container_id: String,
    pub exec_id: String,
    pub shell: String,
    pub output: String,
    pub input: String,
    pub history: Vec<String>,
    pub history_index: Option<usize>,
    pub exit_code: Option<i64>,
    pub error: Option<String>,
    pub cols: u16,
    pub rows: u16,
}

impl TerminalSessionState {
    pub fn append_output(&mut self, text: &str) {
        self.output.push_str(text);
        if self.output.len() > constants::MAX_EXEC_OUTPUT_BYTES {
            let excess = self.output.len() - constants::MAX_EXEC_OUTPUT_BYTES;
            // Find valid UTF-8 boundary.
            let mut cut = excess;
            while cut < self.output.len() && !self.output.is_char_boundary(cut) {
                cut += 1;
            }
            self.output.drain(..cut);
        }
    }
}

/// Aggregate application state.
#[derive(Debug, Clone)]
pub struct AppState {
    pub page: Page,
    pub settings: Settings,
    pub sidebar_collapsed: bool,

    // Connection & health (independent!)
    pub engine_status: EngineStatus,
    pub engine_metadata: Option<EngineMetadata>,
    pub engine_error: Option<StructuredError>,
    pub daemon_status: crate::daemon::DaemonStatus,
    pub daemon_info: Option<serde_json::Value>,
    pub reconnect_failures: u32,
    pub last_sync_label: String,

    // Host & Docker metrics (strictly separated!)
    pub disk_info: DiskInfo,
    pub all_disks: Vec<DiskInfo>,
    pub host_metrics: HostMetricsSnapshot,
    pub docker_storage: DockerStorageSummary,
    pub host_cpu_history: VecDeque<f32>,
    pub host_mem_history: VecDeque<f32>,
    pub system_refreshing: bool,

    // Containers
    pub containers_loading: bool,
    pub containers: Vec<ContainerSummary>,
    pub container_search: String,
    pub container_state_filter: ContainerStateFilter,
    pub container_sort_key: ContainerSortKey,
    pub container_sort_asc: bool,
    pub selected_containers: HashSet<String>,
    pub active_container_id: Option<String>,
    pub container_detail_tab: ContainerDetailTab,
    pub inspected_container: Option<ContainerInspectResponse>,
    pub inspect_search: String,
    pub show_env_secrets: bool,
    pub rename_dialog_target: Option<(String, String)>,
    pub create_container_open: bool,
    pub create_container_spec: CreateContainerSpec,
    pub create_container_busy: bool,
    pub create_container_error: Option<String>,
    pub create_container_advanced: bool,
    pub create_port_host: String,
    pub create_port_container: String,
    pub create_port_proto: String,
    pub create_env_key: String,
    pub create_env_val: String,
    pub create_env_paste: String,
    pub create_mount_dest: String,
    pub force_remove_container: bool,

    // Container logs (bounded live buffer)
    pub container_logs: BoundedLogBuffer,
    pub log_streaming: bool,
    pub log_reconnecting: bool,
    pub log_manual_refresh_required: bool,
    pub log_subscription_id: Option<u64>,
    pub log_engine_generation: u64,
    pub log_paused: bool,
    pub log_auto_scroll: bool,
    pub log_show_timestamps: bool,
    pub log_search: String,
    pub log_show_stdout: bool,
    pub log_show_stderr: bool,

    // Interactive terminal
    pub terminal: TerminalSessionState,

    // Container live stats
    pub container_stats: HashMap<String, ContainerStatsSnapshot>,
    pub active_cpu_history: VecDeque<f32>,
    pub active_mem_history: VecDeque<f32>,

    // Images
    pub images_loading: bool,
    pub images: Vec<ImageSummary>,
    pub image_search: String,
    pub image_filter: ImageFilter,
    pub active_image_id: Option<String>,
    pub active_image_reference: Option<String>,
    pub image_detail_tab: ImageDetailTab,
    pub inspected_image: Option<ImageInspect>,
    pub image_inspect_error: Option<String>,
    pub image_history: Vec<ImageHistoryResponseItem>,
    pub image_history_error: Option<String>,
    pub pull_repository: String,
    pub pull_tag: String,
    pub pull_registry_id: String,
    pub image_transfer: Option<ImageTransferState>,
    pub pull_progress: VecDeque<String>,
    pub tag_dialog: Option<(String, String, String)>, // (source, repo, tag)
    pub push_dialog: Option<(String, String)>,        // (image_ref, registry_id)
    pub force_remove_image: bool,

    // Volumes
    pub volumes_loading: bool,
    pub volumes: Vec<Volume>,
    pub volume_search: String,
    pub volume_filter_unused_only: bool,
    pub active_volume_name: Option<String>,
    pub inspected_volume: Option<Volume>,
    pub create_volume_open: bool,
    pub create_volume_spec: CreateVolumeSpec,

    // Networks
    pub networks_loading: bool,
    pub networks: Vec<Network>,
    pub network_search: String,
    pub network_driver_filter: String,
    pub active_network_id: Option<String>,
    pub inspected_network: Option<NetworkInspect>,
    pub network_container: String,
    pub create_network_open: bool,
    pub create_network_spec: CreateNetworkSpec,

    // Compose
    pub compose_env: ComposeEnvironment,
    pub compose_projects: Vec<ComposeProject>,
    pub compose_loading: bool,
    pub compose_file_path: String,
    pub compose_project_name: String,
    pub compose_preview: String,
    pub compose_output: String,
    pub compose_active_project: Option<String>,

    // Command Palette (Ctrl+K) & Global Search
    pub command_palette_open: bool,
    pub command_palette_query: String,
    pub global_search: String,

    // Oxen AI
    pub ai_profiles: Vec<AiProfile>,
    pub ai_conversations: Vec<AiConversation>,
    pub active_ai_conversation_id: Option<String>,
    pub ai_conversation_rename_draft: String,
    pub ai_conversation_storage_load_error: Option<String>,
    pub ai_messages: Vec<AiMessage>,
    pub ai_prompt_input: String,
    pub ai_loading: bool,
    pub ai_streaming_buffer: String,
    pub ai_include_docker_context: bool,
    pub ai_last_prompt: Option<String>,
    pub ai_ollama_models: Vec<String>,
    pub ai_new_kind: AiProviderKind,
    pub ai_new_label: String,
    pub ai_new_endpoint: String,
    pub ai_new_model: String,
    pub ai_new_key: String,
    pub ai_status_message: Option<String>,

    // Registries
    pub registry_profiles: Vec<RegistryProfile>,
    pub reg_new_label: String,
    pub reg_new_server: String,
    pub reg_new_username: String,
    pub reg_new_secret: String,
    pub reg_status_message: Option<String>,

    // Cloud Hub
    pub cloud_search: String,
    pub cloud_results: Vec<RegistrySearchResult>,
    pub cloud_loading: bool,

    // Activity & notifications & errors
    pub activity_feed: VecDeque<ActivityEntry>,
    pub notifications: VecDeque<NotificationItem>,
    pub notifications_open: bool,
    pub unread_notifications: usize,
    pub operation_error: Option<String>,
    pub recent_errors: VecDeque<StructuredError>,
    pub confirm_action: Option<ConfirmAction>,
    pub toast_message: Option<(NotificationLevel, String)>,
}

impl AppState {
    pub fn new(settings: Settings) -> Self {
        let sidebar_collapsed = settings.sidebar_collapsed;
        let registry_profiles = load_profiles();
        let ai_profiles = load_ai_profiles();
        let (mut ai_conversations, ai_conversation_storage_load_error) =
            match conversations::load(&conversations::conversations_path()) {
                Ok(conversations) => (conversations, None),
                Err(error) => (Vec::new(), Some(error)),
            };
        ai_conversations.sort_by_key(|conversation| std::cmp::Reverse(conversation.updated_at_ms));
        let active_conversation = ai_conversations.first();
        let active_ai_conversation_id =
            active_conversation.map(|conversation| conversation.id.clone());
        let ai_messages = active_conversation
            .map(|conversation| conversation.messages.clone())
            .unwrap_or_default();
        let ai_conversation_rename_draft = active_conversation
            .map(|conversation| conversation.title.clone())
            .unwrap_or_default();
        let mut state = Self {
            page: Page::default(),
            settings,
            sidebar_collapsed,
            engine_status: EngineStatus::default(),
            engine_metadata: None,
            engine_error: None,
            daemon_status: crate::daemon::DaemonStatus::Disconnected,
            daemon_info: None,
            reconnect_failures: 0,
            last_sync_label: "Pending".into(),
            disk_info: DiskInfo::default(),
            all_disks: Vec::new(),
            host_metrics: HostMetricsSnapshot::default(),
            docker_storage: DockerStorageSummary::default(),
            host_cpu_history: VecDeque::with_capacity(constants::MAX_STATS_HISTORY_SAMPLES),
            host_mem_history: VecDeque::with_capacity(constants::MAX_STATS_HISTORY_SAMPLES),
            system_refreshing: false,
            containers_loading: false,
            containers: Vec::new(),
            container_search: String::new(),
            container_state_filter: ContainerStateFilter::All,
            container_sort_key: ContainerSortKey::Name,
            container_sort_asc: true,
            selected_containers: HashSet::new(),
            active_container_id: None,
            container_detail_tab: ContainerDetailTab::Overview,
            inspected_container: None,
            inspect_search: String::new(),
            show_env_secrets: false,
            rename_dialog_target: None,
            create_container_open: false,
            create_container_busy: false,
            create_container_error: None,
            create_container_spec: CreateContainerSpec {
                restart_policy: "no".into(),
                auto_start: true,
                ..Default::default()
            },
            create_container_advanced: false,
            create_port_host: "8080".into(),
            create_port_container: "80".into(),
            create_port_proto: "tcp".into(),
            create_env_key: String::new(),
            create_env_val: String::new(),
            create_env_paste: String::new(),
            create_mount_dest: "/app".into(),
            force_remove_container: false,
            container_logs: BoundedLogBuffer::new(constants::MAX_LOG_LINES),
            log_streaming: false,
            log_reconnecting: false,
            log_manual_refresh_required: false,
            log_subscription_id: None,
            log_engine_generation: 0,
            log_paused: false,
            log_auto_scroll: true,
            log_show_timestamps: true,
            log_search: String::new(),
            log_show_stdout: true,
            log_show_stderr: true,
            terminal: TerminalSessionState {
                cols: 100,
                rows: 28,
                ..Default::default()
            },
            container_stats: HashMap::new(),
            active_cpu_history: VecDeque::with_capacity(constants::MAX_STATS_HISTORY_SAMPLES),
            active_mem_history: VecDeque::with_capacity(constants::MAX_STATS_HISTORY_SAMPLES),
            images_loading: false,
            images: Vec::new(),
            image_search: String::new(),
            image_filter: ImageFilter::All,
            active_image_id: None,
            active_image_reference: None,
            image_detail_tab: ImageDetailTab::Overview,
            inspected_image: None,
            image_inspect_error: None,
            image_history: Vec::new(),
            image_history_error: None,
            pull_repository: String::new(),
            pull_tag: "latest".into(),
            pull_registry_id: String::new(),
            image_transfer: None,
            pull_progress: VecDeque::with_capacity(constants::MAX_PULL_LOG_LINES),
            tag_dialog: None,
            push_dialog: None,
            force_remove_image: false,
            volumes_loading: false,
            volumes: Vec::new(),
            volume_search: String::new(),
            volume_filter_unused_only: false,
            active_volume_name: None,
            inspected_volume: None,
            create_volume_open: false,
            create_volume_spec: CreateVolumeSpec {
                driver: "local".into(),
                ..Default::default()
            },
            networks_loading: false,
            networks: Vec::new(),
            network_search: String::new(),
            network_driver_filter: String::new(),
            active_network_id: None,
            inspected_network: None,
            network_container: String::new(),
            create_network_open: false,
            create_network_spec: CreateNetworkSpec {
                driver: "bridge".into(),
                ..Default::default()
            },
            compose_env: ComposeEnvironment::default(),
            compose_projects: Vec::new(),
            compose_loading: false,
            compose_file_path: String::new(),
            compose_project_name: String::new(),
            compose_preview: String::new(),
            compose_output: String::new(),
            compose_active_project: None,
            command_palette_open: false,
            command_palette_query: String::new(),
            global_search: String::new(),
            ai_profiles,
            ai_conversations,
            active_ai_conversation_id,
            ai_conversation_rename_draft,
            ai_conversation_storage_load_error,
            ai_messages,
            ai_prompt_input: String::new(),
            ai_loading: false,
            ai_streaming_buffer: String::new(),
            ai_include_docker_context: true,
            ai_last_prompt: None,
            ai_ollama_models: Vec::new(),
            ai_new_kind: AiProviderKind::Ollama,
            ai_new_label: String::new(),
            ai_new_endpoint: AiProviderKind::Ollama.default_endpoint().into(),
            ai_new_model: "llama3.2".into(),
            ai_new_key: String::new(),
            ai_status_message: None,
            registry_profiles,
            reg_new_label: String::new(),
            reg_new_server: "https://index.docker.io/v1/".into(),
            reg_new_username: String::new(),
            reg_new_secret: String::new(),
            reg_status_message: None,
            cloud_search: String::new(),
            cloud_results: Vec::new(),
            cloud_loading: false,
            activity_feed: VecDeque::with_capacity(constants::MAX_ACTIVITY_ENTRIES),
            notifications: VecDeque::with_capacity(constants::MAX_NOTIFICATIONS),
            notifications_open: false,
            unread_notifications: 0,
            operation_error: None,
            recent_errors: VecDeque::with_capacity(constants::MAX_NOTIFICATIONS),
            confirm_action: None,
            toast_message: None,
        };
        if let Some(error) = &state.ai_conversation_storage_load_error {
            state.push_notification(
                NotificationLevel::Error,
                "AI conversation history unavailable",
                error.clone(),
            );
        }
        state
    }

    pub fn create_ai_conversation(
        &mut self,
        kind: AiProviderKind,
        model: &str,
    ) -> Result<(), String> {
        if self.ai_loading {
            return Err("Finish or cancel the active stream before starting a new chat.".into());
        }
        let now = crate::ai::unix_timestamp_ms();
        let conversation = AiConversation {
            id: uuid::Uuid::new_v4().to_string(),
            title: "New chat".into(),
            created_at_ms: now,
            updated_at_ms: now,
            provider_kind: kind,
            model: model.to_string(),
            messages: Vec::new(),
        };
        self.active_ai_conversation_id = Some(conversation.id.clone());
        self.ai_conversation_rename_draft = conversation.title.clone();
        self.ai_messages.clear();
        self.ai_conversations.insert(0, conversation);
        self.persist_active_ai_conversation()
    }

    pub fn select_ai_conversation(&mut self, id: &str) -> Result<(), String> {
        if self.ai_loading {
            return Err("Finish or cancel the active stream before switching chats.".into());
        }
        self.persist_active_ai_conversation()?;
        let conversation = self
            .ai_conversations
            .iter()
            .find(|conversation| conversation.id == id)
            .ok_or_else(|| "Selected AI conversation no longer exists.".to_string())?;
        self.active_ai_conversation_id = Some(conversation.id.clone());
        self.ai_conversation_rename_draft = conversation.title.clone();
        self.ai_messages = conversation.messages.clone();
        Ok(())
    }

    pub fn rename_active_ai_conversation(&mut self, title: &str) -> Result<(), String> {
        let title = title.trim();
        if title.is_empty() {
            return Err("Conversation title cannot be empty.".into());
        }
        let id = self
            .active_ai_conversation_id
            .as_deref()
            .ok_or_else(|| "There is no active conversation to rename.".to_string())?;
        let conversation = self
            .ai_conversations
            .iter_mut()
            .find(|conversation| conversation.id == id)
            .ok_or_else(|| "Active AI conversation no longer exists.".to_string())?;
        conversation.title = title.to_string();
        self.ai_conversation_rename_draft = title.to_string();
        self.persist_active_ai_conversation()
    }

    pub fn clear_active_ai_conversation(&mut self) -> Result<(), String> {
        if self.ai_loading {
            return Err("Finish or cancel the active stream before clearing this chat.".into());
        }
        self.ai_messages.clear();
        self.persist_active_ai_conversation()
    }

    pub fn delete_active_ai_conversation(&mut self) -> Result<(), String> {
        if self.ai_loading {
            return Err("Finish or cancel the active stream before deleting this chat.".into());
        }
        let id = self
            .active_ai_conversation_id
            .take()
            .ok_or_else(|| "There is no active conversation to delete.".to_string())?;
        self.ai_conversations
            .retain(|conversation| conversation.id != id);
        self.ai_messages.clear();
        if let Some(next) = self.ai_conversations.first() {
            self.active_ai_conversation_id = Some(next.id.clone());
            self.ai_conversation_rename_draft = next.title.clone();
            self.ai_messages = next.messages.clone();
        } else {
            self.ai_conversation_rename_draft.clear();
        }
        self.persist_active_ai_conversation()
    }

    pub fn persist_active_ai_conversation(&mut self) -> Result<(), String> {
        if let Some(error) = &self.ai_conversation_storage_load_error {
            return Err(format!(
                "Conversation history was not loaded, so it will not be overwritten: {error}"
            ));
        }
        if let Some(id) = self.active_ai_conversation_id.as_deref()
            && let Some(conversation) = self
                .ai_conversations
                .iter_mut()
                .find(|conversation| conversation.id == id)
        {
            conversation.messages.clone_from(&self.ai_messages);
            conversation.updated_at_ms = crate::ai::unix_timestamp_ms();
        }
        self.ai_conversations
            .sort_by_key(|conversation| std::cmp::Reverse(conversation.updated_at_ms));
        conversations::save(&conversations::conversations_path(), &self.ai_conversations)
    }

    pub fn set_page(&mut self, page: Page) {
        self.page = page;
    }

    pub fn update_disk_info(&mut self, disk: DiskInfo) {
        self.disk_info = disk;
    }

    pub fn set_engine_status(&mut self, status: EngineStatus) {
        if matches!(status, EngineStatus::Connected) {
            self.reconnect_failures = 0;
            self.engine_error = None;
        } else if matches!(
            status,
            EngineStatus::Disconnected(_) | EngineStatus::Unavailable
        ) {
            self.reconnect_failures = self.reconnect_failures.saturating_add(1);
        }
        self.engine_status = status;
    }

    pub fn set_system_refreshing(&mut self, refreshing: bool) {
        self.system_refreshing = refreshing;
    }

    pub fn set_operation_error(&mut self, message: Option<String>) {
        self.operation_error = message;
    }

    pub fn push_activity(&mut self, entry: ActivityEntry) {
        if self.activity_feed.len() >= constants::MAX_ACTIVITY_ENTRIES {
            self.activity_feed.pop_back();
        }
        self.activity_feed.push_front(entry);
    }

    pub fn push_notification(
        &mut self,
        level: NotificationLevel,
        title: impl Into<String>,
        message: impl Into<String>,
    ) {
        let title = title.into();
        let message = message.into();
        if self.notifications.len() >= constants::MAX_NOTIFICATIONS {
            self.notifications.pop_back();
        }
        self.notifications.push_front(NotificationItem {
            level,
            title: title.clone(),
            message: message.clone(),
            timestamp: current_clock_hms(),
        });
        if !self.notifications_open {
            self.unread_notifications = self.unread_notifications.saturating_add(1);
        }
        self.toast_message = Some((level, format!("{title}: {message}")));
    }

    pub fn push_error(&mut self, err: StructuredError) {
        self.operation_error = Some(err.summary());
        if self.recent_errors.len() >= constants::MAX_NOTIFICATIONS {
            self.recent_errors.pop_back();
        }
        self.recent_errors.push_front(err.clone());
        self.push_notification(NotificationLevel::Error, err.title, err.what_happened);
    }

    pub fn push_host_sample(&mut self, snapshot: HostMetricsSnapshot) {
        if self.host_cpu_history.len() >= constants::MAX_STATS_HISTORY_SAMPLES {
            self.host_cpu_history.pop_front();
        }
        self.host_cpu_history.push_back(snapshot.cpu_usage_percent);

        if self.host_mem_history.len() >= constants::MAX_STATS_HISTORY_SAMPLES {
            self.host_mem_history.pop_front();
        }
        self.host_mem_history
            .push_back(snapshot.memory_usage_percent() as f32);

        self.host_metrics = snapshot;
    }

    pub fn push_active_container_stats(&mut self, stats: ContainerStatsSnapshot) {
        if self.active_container_id.as_deref() == Some(stats.container_id.as_str()) {
            if let Some(cpu) = stats.cpu_percent {
                if self.active_cpu_history.len() >= constants::MAX_STATS_HISTORY_SAMPLES {
                    self.active_cpu_history.pop_front();
                }
                self.active_cpu_history
                    .push_back(cpu.clamp(0.0, 100.0) as f32);
            }
            if let Some(mem) = stats.memory_percent() {
                if self.active_mem_history.len() >= constants::MAX_STATS_HISTORY_SAMPLES {
                    self.active_mem_history.pop_front();
                }
                self.active_mem_history.push_back(mem as f32);
            }
        }
        self.container_stats
            .insert(stats.container_id.clone(), stats);
    }

    pub fn push_pull_log(&mut self, line: String) {
        if self.pull_progress.len() >= constants::MAX_PULL_LOG_LINES {
            self.pull_progress.pop_front();
        }
        self.pull_progress.push_back(line);
    }
}

/// Lightweight wall-clock HH:MM:SS string without pulling in `chrono`.
pub fn current_clock_hms() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let h = (secs / 3600) % 24;
    let m = (secs / 60) % 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02}Z")
}

/// Convert a Theme into an egui visual style preference.
pub fn theme_to_visuals(theme: Theme) -> egui::Visuals {
    match theme {
        Theme::Light => egui::Visuals::light(),
        Theme::Dark | Theme::Aubergine | Theme::Ocean | Theme::System => egui::Visuals::dark(),
    }
}
