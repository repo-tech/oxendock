//! Core application state.
//!
//! Holds navigation, system information, and engine status. The UI renders from
//! this state; backend tasks produce events that update it.

use crate::state::settings::{Settings, Theme};
use bollard::models::{ContainerInspectResponse, ContainerSummary, ImageSummary, Network};

/// Navigation pages available in the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Dashboard,
    Containers,
    LocalImages,
    CloudHub,
    Volumes,
    Settings,
}

impl Page {
    pub fn title(&self) -> &'static str {
        match self {
            Page::Dashboard => "Dashboard",
            Page::Containers => "Containers",
            Page::LocalImages => "Local Images",
            Page::CloudHub => "Cloud Hub",
            Page::Volumes => "Volumes",
            Page::Settings => "Settings",
        }
    }

    /// All pages in sidebar display order.
    pub fn all() -> [Page; 6] {
        [
            Page::Dashboard,
            Page::Containers,
            Page::LocalImages,
            Page::CloudHub,
            Page::Volumes,
            Page::Settings,
        ]
    }

    pub fn index(&self) -> usize {
        Self::all().iter().position(|p| *p == *self).unwrap_or(0)
    }
}

/// Engine connection status reported to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum EngineStatus {
    /// No engine has been configured yet (Phase 1 honest state).
    #[default]
    NotConfigured,
    /// A connection attempt is in progress.
    Connecting,
    /// Engine is connected and reachable.
    Connected,
    /// Engine is reachable but unhealthy.
    Degraded,
    /// Connection failed.
    Disconnected(String),
}

impl EngineStatus {
    pub fn label(&self) -> &'static str {
        match self {
            EngineStatus::NotConfigured => "Not configured",
            EngineStatus::Connecting => "Connecting...",
            EngineStatus::Connected => "Connected",
            EngineStatus::Degraded => "Degraded",
            EngineStatus::Disconnected(_) => "Disconnected",
        }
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

/// Aggregate application state.
#[derive(Debug, Clone)]
pub struct AppState {
    pub page: Page,
    pub settings: Settings,
    pub engine_status: EngineStatus,
    pub disk_info: DiskInfo,
    pub system_refreshing: bool,
    pub containers_loading: bool,
    pub containers: Vec<ContainerSummary>,
    pub images_loading: bool,
    pub images: Vec<ImageSummary>,
    pub networks_loading: bool,
    pub networks: Vec<Network>,
    pub inspected_container: Option<ContainerInspectResponse>,
    pub container_logs: Vec<String>,
    pub operation_error: Option<String>,
    pub pull_progress: Vec<String>,
    pub pull_repository: String,
    pub pull_tag: String,
    pub network_container: String,
    pub daemon_status: crate::daemon::DaemonStatus,
    pub daemon_info: Option<serde_json::Value>,
    pub container_search: String,
    pub image_search: String,
    pub cloud_search: String,
}

impl AppState {
    pub fn new(settings: Settings) -> Self {
        Self {
            page: Page::default(),
            settings,
            engine_status: EngineStatus::default(),
            disk_info: DiskInfo::default(),
            system_refreshing: false,
            containers_loading: false,
            containers: Vec::new(),
            images_loading: false,
            images: Vec::new(),
            networks_loading: false,
            networks: Vec::new(),
            inspected_container: None,
            container_logs: Vec::new(),
            operation_error: None,
            pull_progress: Vec::new(),
            pull_repository: "hello-world".into(),
            pull_tag: "latest".into(),
            network_container: String::new(),
            daemon_status: crate::daemon::DaemonStatus::Disconnected,
            daemon_info: None,
            container_search: String::new(),
            image_search: String::new(),
            cloud_search: String::new(),
        }
    }

    pub fn set_page(&mut self, page: Page) {
        self.page = page;
    }

    pub fn update_disk_info(&mut self, disk: DiskInfo) {
        self.disk_info = disk;
    }

    pub fn set_engine_status(&mut self, status: EngineStatus) {
        self.engine_status = status;
    }

    pub fn set_system_refreshing(&mut self, refreshing: bool) {
        self.system_refreshing = refreshing;
    }

    pub fn set_operation_error(&mut self, message: Option<String>) {
        self.operation_error = message;
    }
}

/// Convert a Theme into an egui visual style preference.
pub fn theme_to_visuals(theme: Theme) -> egui::Visuals {
    match theme {
        Theme::Dark => egui::Visuals::dark(),
        Theme::Light => egui::Visuals::light(),
        Theme::System => egui::Visuals::dark(),
    }
}
