// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Main OxenDock desktop application shell.
//!
//! Coordinates the pure presentation layer (`ui`), application state
//! (`AppState`), adaptive background polling, keyboard navigation, and the
//! bounded Tokio runtime channels. The render loop never performs blocking I/O.

use crate::cloud::authentication::{delete_secret, save_profiles};
use crate::constants;
use crate::docker::images::ImageTransferState;
use crate::runtime::events::{Command, Event, LogStreamStatus};
use crate::state::app_state::{
    AppState, ConfirmAction, ContainerDetailTab, EngineStatus, NotificationLevel, Page,
    current_clock_hms,
};
use crate::ui;
use bollard::models::ContainerSummaryStateEnum;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// The OxenDock desktop application (eframe frontend).
pub struct OxenDockApp {
    state: AppState,
    command_tx: mpsc::Sender<Command>,
    event_rx: mpsc::Receiver<Event>,
    last_host_refresh: Option<Instant>,
    last_inventory_refresh: Option<Instant>,
    last_daemon_refresh: Option<Instant>,
    last_stats_refresh: Option<Instant>,
    last_df_refresh: Option<Instant>,
    last_reconnect_attempt: Option<Instant>,
    engine_generation: u64,
    theme_applied: bool,
    last_theme: crate::state::settings::Theme,
}

impl OxenDockApp {
    pub fn new(
        state: AppState,
        command_tx: mpsc::Sender<Command>,
        event_rx: mpsc::Receiver<Event>,
    ) -> Self {
        let last_theme = state.settings.theme;
        Self {
            state,
            command_tx,
            event_rx,
            last_host_refresh: None,
            last_inventory_refresh: None,
            last_daemon_refresh: None,
            last_stats_refresh: None,
            last_df_refresh: None,
            last_reconnect_attempt: None,
            engine_generation: 0,
            theme_applied: false,
            last_theme,
        }
    }

    /// Called once after the window is created to kick off non-blocking startup probes.
    pub fn initialize(&mut self) {
        self.state.set_system_refreshing(true);
        self.state.containers_loading = true;
        self.state.images_loading = true;
        self.state.volumes_loading = true;
        self.state.networks_loading = true;
        let _ = self.command_tx.try_send(Command::RefreshSystemInformation);
        let _ = self.command_tx.try_send(Command::RefreshDaemon);
        let _ = self.command_tx.try_send(Command::DetectCompose);
        let _ = self.command_tx.try_send(Command::ConnectDocker);
        let now = Instant::now();
        self.last_host_refresh = Some(now);
        self.last_inventory_refresh = Some(now);
        self.last_daemon_refresh = Some(now);
        self.last_df_refresh = Some(now);
        self.last_reconnect_attempt = Some(now);
    }
}

impl eframe::App for OxenDockApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Apply theme only on startup or when changed (avoids per-frame style clones!).
        if !self.theme_applied || self.last_theme != self.state.settings.theme {
            ui::theme::apply_theme(ctx, self.state.settings.theme);
            self.theme_applied = true;
            self.last_theme = self.state.settings.theme;
        }

        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));

        // Keyboard shortcuts for workspace navigation and refresh.
        self.handle_shortcuts(ctx);

        // Drain all pending background events without blocking the render loop.
        self.process_events(ctx, minimized);

        // Adaptive, non-blocking polling based on active page, minimized state, and engine state.
        if !minimized {
            self.maybe_poll(ctx);
        }

        // First-run Onboarding / Setup Wizard with live theme selection.
        if !self.state.settings.onboarding_completed {
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::none()
                        .fill(ctx.style().visuals.window_fill)
                        .inner_margin(egui::Margin::symmetric(24.0, 18.0)),
                )
                .show(ctx, |ui| {
                    ui::onboarding::render_onboarding(ui, &mut self.state, &self.command_tx);
                });
            ctx.request_repaint_after(Duration::from_secs(2));
            return;
        }

        // Left collapsible sidebar navigation.
        let sidebar_width = if self.state.sidebar_collapsed {
            constants::SIDEBAR_WIDTH_COLLAPSED
        } else {
            constants::SIDEBAR_WIDTH_EXPANDED
        };
        let selected_page = egui::SidePanel::left("oxendock_sidebar")
            .resizable(false)
            .exact_width(sidebar_width)
            .frame(egui::Frame::none())
            .show(ctx, |ui| ui::sidebar::render_sidebar(ui, &mut self.state))
            .inner;

        if let Some(page) = selected_page {
            self.switch_page(page);
            ctx.request_repaint();
        }

        // Top navigation bar (adapts cleanly to available width).
        egui::TopBottomPanel::top("oxendock_topbar")
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                ui::topbar::render_topbar(ui, &mut self.state, &self.command_tx);
            });

        // Central content area.
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(ctx.style().visuals.window_fill)
                    .inner_margin(egui::Margin::symmetric(16.0, 12.0)),
            )
            .show(ctx, |ui| {
                if let Some((level, msg)) = self.state.toast_message.clone() {
                    let mut dismissed = false;
                    ui::components::toast_banner(ui, level, &msg, &mut dismissed);
                    ui.add_space(6.0);
                    if dismissed {
                        self.state.toast_message = None;
                    }
                }

                egui::ScrollArea::vertical()
                    .id_salt("oxendock-main-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.render_current_page(ui);
                    });
            });

        // Notifications popover window.
        ui::topbar::render_notifications_window(ctx, &mut self.state);

        // Command Palette (Ctrl+K).
        ui::command_palette::render_command_palette(ctx, &mut self.state, &self.command_tx);

        // Drag-and-drop Compose YAML or .env files.
        self.handle_dropped_files(ctx);

        // Global destructive-action confirmation modal.
        if let Some(action) = self.state.confirm_action.clone()
            && let Some(confirmed) = ui::components::render_confirm_dialog(ctx, &action)
        {
            self.state.confirm_action = None;
            if confirmed {
                self.execute_confirmed_action(action);
            }
        }

        // Demand-driven repaint scheduling: sleep until the next active stream or poll interval.
        if !minimized {
            let repaint_interval = if self.state.log_streaming
                || self.state.terminal.active
                || self.state.ai_loading
                || self.state.image_transfer.as_ref().is_some_and(|t| t.active)
            {
                Duration::from_millis(120)
            } else if self.state.page == Page::ResourceMonitor
                || (self.state.page == Page::Containers
                    && self.state.container_detail_tab == ContainerDetailTab::Stats
                    && self.state.active_container_id.is_some())
            {
                Duration::from_millis(constants::ACTIVE_STATS_REFRESH_MS)
            } else if self.state.page == Page::Dashboard {
                Duration::from_millis(self.state.settings.system_refresh_ms.max(2_000))
            } else {
                Duration::from_millis(constants::INACTIVE_REFRESH_MS)
            };
            ctx.request_repaint_after(repaint_interval);
        }
    }
}

impl OxenDockApp {
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| (i.modifiers.command || i.modifiers.ctrl) && i.key_pressed(egui::Key::K)) {
            self.state.command_palette_open = !self.state.command_palette_open;
            self.state.command_palette_query.clear();
            return;
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        let target = ctx.input(|i| {
            if !i.modifiers.command && !i.modifiers.ctrl {
                return None;
            }
            if i.key_pressed(egui::Key::Num1) {
                Some(Page::Dashboard)
            } else if i.key_pressed(egui::Key::Num2) {
                Some(Page::Containers)
            } else if i.key_pressed(egui::Key::Num3) {
                Some(Page::LocalImages)
            } else if i.key_pressed(egui::Key::Num4) {
                Some(Page::Volumes)
            } else if i.key_pressed(egui::Key::Num5) {
                Some(Page::Networks)
            } else if i.key_pressed(egui::Key::Num6) {
                Some(Page::Compose)
            } else if i.key_pressed(egui::Key::Num7) {
                Some(Page::Registries)
            } else if i.key_pressed(egui::Key::Num8) {
                Some(Page::CloudHub)
            } else if i.key_pressed(egui::Key::Num9) {
                Some(Page::OxenAi)
            } else if i.key_pressed(egui::Key::Comma) {
                Some(Page::Settings)
            } else {
                None
            }
        });
        if let Some(page) = target {
            self.switch_page(page);
            ctx.request_repaint();
        }
        if ctx.input(|i| (i.modifiers.command || i.modifiers.ctrl) && i.key_pressed(egui::Key::R)) {
            let _ = self.command_tx.try_send(Command::RefreshSystemInformation);
            if self.state.engine_status.is_connected() {
                let _ = self.command_tx.try_send(Command::ListContainers);
                let _ = self.command_tx.try_send(Command::ListImages);
                let _ = self.command_tx.try_send(Command::ListVolumes);
                let _ = self.command_tx.try_send(Command::ListNetworks);
            } else {
                let _ = self.command_tx.try_send(Command::ConnectDocker);
            }
        }
    }

    fn switch_page(&mut self, page: Page) {
        let prev = self.state.page;
        if prev == page {
            return;
        }
        // Release heavy page-specific inspect/search payloads when leaving a page.
        match prev {
            Page::Containers => {
                if self.state.log_streaming {
                    let _ = self.command_tx.try_send(Command::StopLogStream);
                    self.state.log_streaming = false;
                }
                if self.state.terminal.active {
                    let _ = self.command_tx.try_send(Command::StopExecSession);
                    self.state.terminal.active = false;
                }
                self.state.inspected_container = None;
            }
            Page::LocalImages => {
                self.state.inspected_image = None;
                self.state.image_history.clear();
            }
            Page::Volumes => {
                self.state.inspected_volume = None;
            }
            Page::Networks => {
                self.state.inspected_network = None;
            }
            Page::CloudHub => {
                self.state.cloud_results.clear();
            }
            _ => {}
        }
        self.state.set_page(page);
        if self.state.engine_status.is_connected() {
            match page {
                Page::Containers => {
                    let _ = self.command_tx.try_send(Command::ListContainers);
                }
                Page::LocalImages => {
                    let _ = self.command_tx.try_send(Command::ListImages);
                }
                Page::Volumes => {
                    let _ = self.command_tx.try_send(Command::ListVolumes);
                }
                Page::Networks => {
                    let _ = self.command_tx.try_send(Command::ListNetworks);
                }
                Page::Compose => {
                    self.state.compose_loading = true;
                    let _ = self.command_tx.try_send(Command::ListComposeProjects);
                }
                Page::ResourceMonitor => {
                    let _ = self.command_tx.try_send(Command::FetchDockerStorage);
                    let _ = self.command_tx.try_send(Command::RefreshSystemInformation);
                }
                _ => {}
            }
        } else if page == Page::Compose {
            let _ = self.command_tx.try_send(Command::DetectCompose);
        }
    }

    fn process_events(&mut self, ctx: &egui::Context, minimized: bool) {
        let mut repaint = false;
        while let Ok(event) = self.event_rx.try_recv() {
            repaint = true;
            match event {
                Event::SystemInformationUpdated(disk) => {
                    self.state.set_system_refreshing(false);
                    self.state.update_disk_info(disk);
                    self.state.last_sync_label = format!("Synced {}", current_clock_hms());
                }
                Event::AllDisksUpdated(disks) => {
                    self.state.all_disks = disks;
                }
                Event::HostMetricsUpdated(snapshot) => {
                    self.state.set_system_refreshing(false);
                    self.state.push_host_sample(snapshot);
                }
                Event::EngineConnectionChanged(status) => {
                    if matches!(status, EngineStatus::Disconnected(_)) {
                        self.state.containers_loading = false;
                        self.state.images_loading = false;
                        self.state.volumes_loading = false;
                        self.state.networks_loading = false;
                    }
                    self.state.set_engine_status(status);
                }
                Event::EngineConnectionGeneration(generation) => {
                    self.engine_generation = generation;
                }
                Event::EngineMetadataUpdated(meta) => {
                    self.state.engine_metadata = Some(*meta);
                }
                Event::DockerStorageUpdated(df) => {
                    self.state.docker_storage = df;
                }
                Event::DaemonConnectionChanged(status) => {
                    self.state.daemon_status = status;
                }
                Event::DaemonInfo(info) => {
                    self.state.daemon_info = Some(info);
                }
                Event::OperationFailed(message) => {
                    self.state.set_system_refreshing(false);
                    self.state.set_operation_error(Some(message.clone()));
                    self.state.push_notification(
                        NotificationLevel::Error,
                        "Operation failed",
                        message,
                    );
                }
                Event::StructuredError(err) => {
                    self.state.set_system_refreshing(false);
                    self.state.containers_loading = false;
                    self.state.images_loading = false;
                    self.state.volumes_loading = false;
                    self.state.networks_loading = false;
                    self.state.compose_loading = false;
                    self.state.cloud_loading = false;
                    if matches!(
                        err.title.as_str(),
                        "Docker Engine unavailable"
                            | "Docker Desktop not installed"
                            | "Docker named pipe unavailable"
                            | "Docker Engine access denied"
                            | "Docker Engine connection timed out"
                            | "Docker Engine connection interrupted"
                            | "Endpoint unreachable"
                            | "API version mismatch"
                    ) {
                        self.state.engine_error = Some(err.clone());
                    }
                    self.state.push_error(err);
                }
                Event::OperationSucceeded { title, message } => {
                    self.state.set_operation_error(None);
                    if title == "Container created" {
                        self.state.create_container_busy = false;
                        self.state.create_container_error = None;
                        self.state.create_container_open = false;
                    }
                    self.state
                        .push_notification(NotificationLevel::Success, title, message);
                }
                Event::ActivityEvent(entry) => {
                    self.state.push_activity(entry);
                }
                Event::ContainerList(containers) => {
                    self.state.containers_loading = false;
                    self.state.containers = containers;
                    self.state.last_sync_label = format!("Synced {}", current_clock_hms());
                }
                Event::CreateContainerFailed(message) => {
                    self.state.create_container_busy = false;
                    self.state.create_container_error = Some(message.clone());
                    self.state.push_notification(
                        NotificationLevel::Error,
                        "Container not created",
                        message,
                    );
                }
                Event::ContainerInspect(details) => {
                    self.state.inspected_container = Some(*details);
                }
                Event::ContainerStats(snapshot) => {
                    self.state.push_active_container_stats(snapshot);
                }
                Event::ContainerStarted(id) => {
                    let short = &id[..id.len().min(12)];
                    self.state.push_notification(
                        NotificationLevel::Success,
                        "Container started",
                        format!("Container {short}"),
                    );
                }
                Event::ContainerStopped(id) => {
                    let short = &id[..id.len().min(12)];
                    self.state.push_notification(
                        NotificationLevel::Info,
                        "Container stopped",
                        format!("Container {short}"),
                    );
                }
                Event::ContainerDied(id) => {
                    tracing::warn!("container died: {id}");
                }
                Event::ContainerProgress(id, status) => {
                    self.state.push_pull_log(format!("{id}: {status}"));
                }
                Event::ContainerLogBatch {
                    container_id,
                    subscription_id,
                    engine_generation,
                    entries,
                } => {
                    if self.state.active_container_id.as_deref() == Some(&container_id)
                        && self.state.log_subscription_id == Some(subscription_id)
                        && self.engine_generation == engine_generation
                        && self.state.log_engine_generation == engine_generation
                        && !self.state.log_paused
                    {
                        self.state.container_logs.extend(entries);
                    }
                }
                Event::ContainerLogStreamState {
                    container_id,
                    subscription_id,
                    engine_generation,
                    status,
                } if self.state.active_container_id.as_deref() == Some(&container_id)
                    && status == LogStreamStatus::CapacityReached
                    && self
                        .state
                        .log_subscription_id
                        .is_none_or(|current| subscription_id >= current) =>
                {
                    self.state.log_subscription_id = Some(subscription_id);
                    self.state.log_engine_generation = engine_generation;
                    self.state.log_streaming = false;
                    self.state.log_reconnecting = false;
                    self.state.log_manual_refresh_required = false;
                    self.state.push_notification(
                        NotificationLevel::Warning,
                        "Log stream limit reached",
                        "Stop an existing log stream before opening another.",
                    );
                }
                Event::ContainerLogStreamState {
                    container_id,
                    subscription_id,
                    engine_generation,
                    status,
                } if self.state.active_container_id.as_deref() == Some(&container_id) => {
                    match status {
                        LogStreamStatus::Starting => {
                            self.state.log_subscription_id = Some(subscription_id);
                            self.state.log_engine_generation = engine_generation;
                            self.state.log_streaming = true;
                            self.state.log_reconnecting = false;
                            self.state.log_manual_refresh_required = false;
                        }
                        _ if self.state.log_subscription_id == Some(subscription_id) => {
                            self.state.log_engine_generation = engine_generation;
                            match status {
                                LogStreamStatus::Reconnecting => {
                                    self.state.log_streaming = true;
                                    self.state.log_reconnecting = true;
                                }
                                LogStreamStatus::Active => {
                                    self.state.log_streaming = true;
                                    self.state.log_reconnecting = false;
                                }
                                LogStreamStatus::ManualRefreshRequired => {
                                    self.state.log_reconnecting = false;
                                    self.state.log_streaming = false;
                                    self.state.log_manual_refresh_required = true;
                                }
                                LogStreamStatus::CapacityReached => {
                                    self.state.log_reconnecting = false;
                                    self.state.log_streaming = false;
                                    self.state.push_notification(
                                        NotificationLevel::Warning,
                                        "Log stream limit reached",
                                        "Stop an existing log stream before opening another.",
                                    );
                                }
                                LogStreamStatus::ContainerUnavailable(reason) => {
                                    self.state.log_reconnecting = false;
                                    self.state.log_streaming = false;
                                    self.state.log_manual_refresh_required = false;
                                    self.state.push_notification(
                                        NotificationLevel::Warning,
                                        "Log stream stopped",
                                        reason,
                                    );
                                }
                                LogStreamStatus::Stopped => {
                                    self.state.log_reconnecting = false;
                                    self.state.log_streaming = false;
                                }
                                LogStreamStatus::Starting => unreachable!(),
                            }
                        }
                        _ => {}
                    }
                }
                Event::ContainerLogStreamState { .. } => {}
                Event::ExecStarted {
                    container_id,
                    exec_id,
                    shell,
                } => {
                    self.state.terminal.active = true;
                    self.state.terminal.container_id = container_id;
                    self.state.terminal.exec_id = exec_id;
                    self.state.terminal.shell = shell;
                    self.state.terminal.error = None;
                    self.state.terminal.exit_code = None;
                }
                Event::ExecOutput { exec_id, text } => {
                    if self.state.terminal.exec_id == exec_id {
                        self.state.terminal.append_output(&text);
                    }
                }
                Event::ExecExited {
                    exec_id,
                    exit_code,
                    error,
                } => {
                    if exec_id
                        .as_deref()
                        .is_none_or(|exec_id| self.state.terminal.exec_id == exec_id)
                    {
                        self.state.terminal.active = false;
                        self.state.terminal.exit_code = exit_code;
                        if let Some(err) = error {
                            self.state.terminal.error = Some(err);
                        }
                    }
                }
                Event::ImageList(images) => {
                    self.state.images_loading = false;
                    self.state.images = images;
                }
                Event::ImageInspect { reference, inspect } => {
                    if self.state.active_image_reference.as_deref() == Some(&reference) {
                        self.state.inspected_image = Some(*inspect);
                        self.state.image_inspect_error = None;
                    }
                }
                Event::ImageInspectFailed { reference, error } => {
                    if self.state.active_image_reference.as_deref() == Some(&reference) {
                        self.state.inspected_image = None;
                        self.state.image_inspect_error = Some(error);
                    }
                }
                Event::ImageHistory { reference, history } => {
                    if self.state.active_image_reference.as_deref() == Some(&reference) {
                        self.state.image_history = history;
                        self.state.image_history_error = None;
                    }
                }
                Event::ImageHistoryFailed { reference, error } => {
                    if self.state.active_image_reference.as_deref() == Some(&reference) {
                        self.state.image_history.clear();
                        self.state.image_history_error = Some(error);
                    }
                }
                Event::ImageTransferStarted {
                    transfer_id,
                    reference,
                    operation,
                    registry_id,
                } => {
                    self.state.image_transfer = Some(ImageTransferState::new_with_registry(
                        transfer_id,
                        reference,
                        &operation,
                        registry_id,
                    ));
                }
                Event::ImageLayerProgress {
                    transfer_id,
                    reference: _,
                    operation: _,
                    layer,
                } => {
                    if let Some(transfer) = &mut self.state.image_transfer
                        && transfer.matches_transfer(&transfer_id)
                    {
                        transfer.update_layer(layer);
                    }
                }
                Event::ImageTransferFinished {
                    transfer_id,
                    reference: _,
                    operation: _,
                    error,
                } => {
                    if let Some(transfer) = &mut self.state.image_transfer
                        && transfer.matches_transfer(&transfer_id)
                    {
                        transfer.active = false;
                        transfer.error = error;
                        if transfer.error.is_none() {
                            transfer.last_status = "Complete".into();
                        }
                    }
                }
                Event::VolumeList(vols) => {
                    self.state.volumes_loading = false;
                    self.state.volumes = vols;
                }
                Event::VolumeInspect(vol) => {
                    self.state.inspected_volume = Some(*vol);
                }
                Event::NetworkList(nets) => {
                    self.state.networks_loading = false;
                    self.state.networks = nets;
                }
                Event::NetworkInspect(net) => {
                    self.state.inspected_network = Some(*net);
                }
                Event::ComposeEnvDetected(env) => {
                    self.state.compose_env = env;
                }
                Event::ComposeProjectList(projects) => {
                    self.state.compose_loading = false;
                    self.state.compose_projects = projects;
                }
                Event::ComposeActionOutput {
                    action,
                    output,
                    is_error,
                } => {
                    self.state.compose_output = format!("[{action}]\n{output}");
                    self.state.push_notification(
                        if is_error {
                            NotificationLevel::Error
                        } else {
                            NotificationLevel::Success
                        },
                        format!("Compose {action}"),
                        if is_error {
                            "Check Compose output for details."
                        } else {
                            "Completed."
                        },
                    );
                }
                Event::CloudSearchResults(results) => {
                    self.state.cloud_loading = false;
                    self.state.cloud_results = results;
                }
                Event::ComposeFilePicked(path) => {
                    let s = path.display().to_string();
                    self.state.compose_file_path = s.clone();
                    self.state.compose_preview = std::fs::read_to_string(&path).unwrap_or_default();
                    self.state.settings.push_recent_compose(&s);
                    self.state.set_page(Page::Compose);
                }
                Event::EnvFileImported(pairs) => {
                    let count = pairs.len();
                    for (k, v) in pairs {
                        self.state
                            .create_container_spec
                            .env
                            .retain(|e| e.split_once('=').map(|(ek, _)| ek != k).unwrap_or(true));
                        self.state
                            .create_container_spec
                            .env
                            .push(format!("{k}={v}"));
                    }
                    self.state.push_notification(
                        NotificationLevel::Success,
                        "Environment imported",
                        format!("Loaded {count} variable(s) from .env file."),
                    );
                }
                Event::MountFolderPicked(folder) => {
                    let dest = if self.state.create_mount_dest.trim().is_empty() {
                        "/app"
                    } else {
                        self.state.create_mount_dest.trim()
                    };
                    self.state
                        .create_container_spec
                        .mounts
                        .push(format!("{folder}:{dest}"));
                }
                Event::OllamaModelsDetected(res) => match res {
                    Ok(models) => {
                        self.state.ai_ollama_models = models.clone();
                        if let Some(first) = models.first()
                            && self.state.ai_new_model.is_empty()
                        {
                            self.state.ai_new_model = first.clone();
                        }
                        self.state.ai_status_message =
                            Some(format!("Detected Ollama with {} model(s).", models.len()));
                    }
                    Err(e) => {
                        self.state.ai_status_message = Some(e);
                    }
                },
                Event::AiConnectionResult(res) => match res {
                    Ok(msg) => {
                        self.state.ai_status_message = Some(msg);
                    }
                    Err(e) => {
                        self.state.ai_status_message = Some(format!("Connection failed: {e}"));
                    }
                },
                Event::AiChatChunk(chunk) => {
                    self.state.ai_streaming_buffer.push_str(&chunk);
                }
                Event::AiChatResult(res) => {
                    self.state.ai_loading = false;
                    self.state.ai_streaming_buffer.clear();
                    match res {
                        Ok(reply) => {
                            let (provider_kind, model) = self
                                .state
                                .active_ai_conversation_id
                                .as_deref()
                                .and_then(|id| {
                                    self.state
                                        .ai_conversations
                                        .iter()
                                        .find(|conversation| conversation.id == id)
                                })
                                .map(|conversation| {
                                    (conversation.provider_kind, conversation.model.clone())
                                })
                                .unwrap_or((crate::ai::AiProviderKind::Ollama, String::new()));
                            self.state.ai_messages.push(crate::ai::AiMessage {
                                role: crate::ai::AiRole::Assistant,
                                content: reply.text,
                                timestamp: current_clock_hms(),
                                created_at_ms: crate::ai::unix_timestamp_ms(),
                                provider_kind,
                                model,
                                token_info: reply.token_info,
                                proposed_action: reply.proposed_action,
                                action_submitted: false,
                            });
                            if let Err(error) = self.state.persist_active_ai_conversation() {
                                self.state.push_notification(
                                    NotificationLevel::Error,
                                    "AI history not saved",
                                    error,
                                );
                            }
                        }
                        Err(e) => {
                            self.state.ai_status_message = Some(e.clone());
                            self.state.push_notification(
                                NotificationLevel::Error,
                                "Oxen AI error",
                                e,
                            );
                        }
                    }
                }
            }
        }
        if repaint && !minimized {
            ctx.request_repaint();
        }
    }

    /// Adaptive polling: avoids unnecessary API calls and uses exponential backoff when offline.
    fn maybe_poll(&mut self, _ctx: &egui::Context) {
        let base_ms = self.state.settings.system_refresh_ms.max(2_000);
        let is_connected = self.state.engine_status.is_connected();

        // 1. Host system metrics (moderate on Dashboard/Resources, slower elsewhere).
        let host_interval = match self.state.page {
            Page::Dashboard | Page::ResourceMonitor => Duration::from_millis(base_ms),
            _ => Duration::from_millis(constants::INACTIVE_REFRESH_MS),
        };
        if self
            .last_host_refresh
            .is_none_or(|t| t.elapsed() >= host_interval)
        {
            self.last_host_refresh = Some(Instant::now());
            let _ = self.command_tx.try_send(Command::RefreshSystemInformation);
        }

        // 1b. Daemon health check (15s when connected, 30s when disconnected).
        let daemon_interval = if matches!(
            self.state.daemon_status,
            crate::daemon::DaemonStatus::Connected
        ) {
            Duration::from_secs(15)
        } else {
            Duration::from_secs(30)
        };
        if self
            .last_daemon_refresh
            .is_none_or(|t| t.elapsed() >= daemon_interval)
        {
            self.last_daemon_refresh = Some(Instant::now());
            let _ = self.command_tx.try_send(Command::RefreshDaemon);
        }

        // 2. When disconnected, submit a bounded automatic recovery request.
        // The runtime actor owns exponential backoff and connection attempts.
        if !is_connected {
            if self.state.settings.auto_reconnect
                && !matches!(
                    self.state.engine_status,
                    EngineStatus::Connecting | EngineStatus::NotConfigured
                )
                && self
                    .last_reconnect_attempt
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(5))
            {
                self.last_reconnect_attempt = Some(Instant::now());
                let _ = self.command_tx.try_send(Command::ReconnectDocker);
            }
            return;
        }

        // 3. Connected: Docker Engine event stream handles real-time lifecycle updates;
        //    keep a lightweight 15s heartbeat ping + active page inventory sync.
        let inv_interval = Duration::from_millis(constants::INACTIVE_REFRESH_MS);
        if self
            .last_inventory_refresh
            .is_none_or(|t| t.elapsed() >= inv_interval)
        {
            self.last_inventory_refresh = Some(Instant::now());
            let _ = self.command_tx.try_send(Command::PingDocker);
            match self.state.page {
                Page::Dashboard | Page::Containers => {
                    let _ = self.command_tx.try_send(Command::ListContainers);
                }
                Page::LocalImages => {
                    let _ = self.command_tx.try_send(Command::ListImages);
                }
                Page::Volumes => {
                    let _ = self.command_tx.try_send(Command::ListVolumes);
                }
                Page::Networks => {
                    let _ = self.command_tx.try_send(Command::ListNetworks);
                }
                _ => {}
            }
        }

        // 4. Docker `/system/df` storage summary (heavier API call — every 20s on Dashboard/Resources).
        if matches!(self.state.page, Page::Dashboard | Page::ResourceMonitor)
            && self
                .last_df_refresh
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(20))
        {
            self.last_df_refresh = Some(Instant::now());
            let _ = self.command_tx.try_send(Command::FetchDockerStorage);
        }

        // 5. Higher-frequency container stats when actively inspecting stats or on Resource Monitor.
        let stats_due = self.last_stats_refresh.is_none_or(|t| {
            t.elapsed() >= Duration::from_millis(constants::ACTIVE_STATS_REFRESH_MS)
        });
        if stats_due {
            if self.state.page == Page::Containers
                && self.state.container_detail_tab == ContainerDetailTab::Stats
                && let Some(id) = &self.state.active_container_id
            {
                self.last_stats_refresh = Some(Instant::now());
                let _ = self
                    .command_tx
                    .try_send(Command::FetchContainerStats(id.clone()));
            } else if self.state.page == Page::ResourceMonitor {
                self.last_stats_refresh = Some(Instant::now());
                for c in self
                    .state
                    .containers
                    .iter()
                    .filter(|c| c.state == Some(ContainerSummaryStateEnum::RUNNING))
                    .take(12)
                {
                    if let Some(id) = &c.id {
                        let _ = self
                            .command_tx
                            .try_send(Command::FetchContainerStats(id.clone()));
                    }
                }
            }
        }
    }

    fn execute_confirmed_action(&mut self, action: ConfirmAction) {
        match action {
            ConfirmAction::RemoveContainer {
                id,
                force,
                remove_volumes,
                ..
            } => {
                if self.state.active_container_id.as_deref() == Some(id.as_str()) {
                    self.state.active_container_id = None;
                }
                self.state.selected_containers.remove(&id);
                let _ =
                    self.command_tx
                        .try_send(Command::RemoveContainer(id, force, remove_volumes));
            }
            ConfirmAction::RemoveSelectedContainers { ids, force } => {
                for id in ids {
                    self.state.selected_containers.remove(&id);
                    let _ = self
                        .command_tx
                        .try_send(Command::RemoveContainer(id, force, false));
                }
            }
            ConfirmAction::PruneContainers => {
                let _ = self.command_tx.try_send(Command::PruneContainers);
            }
            ConfirmAction::KillContainer { id, .. } => {
                let _ = self.command_tx.try_send(Command::KillContainer(id));
            }
            ConfirmAction::RemoveImage { reference, force } => {
                let _ = self
                    .command_tx
                    .try_send(Command::RemoveImage { reference, force });
            }
            ConfirmAction::PruneImages { dangling_only } => {
                let _ = self
                    .command_tx
                    .try_send(Command::PruneImages { dangling_only });
            }
            ConfirmAction::RemoveVolume { name, force } => {
                if self.state.active_volume_name.as_deref() == Some(name.as_str()) {
                    self.state.active_volume_name = None;
                    self.state.inspected_volume = None;
                }
                let _ = self
                    .command_tx
                    .try_send(Command::RemoveVolume { name, force });
            }
            ConfirmAction::PruneVolumes => {
                let _ = self.command_tx.try_send(Command::PruneVolumes);
            }
            ConfirmAction::RemoveNetwork { id, .. } => {
                if self.state.active_network_id.as_deref() == Some(id.as_str()) {
                    self.state.active_network_id = None;
                    self.state.inspected_network = None;
                }
                let _ = self.command_tx.try_send(Command::RemoveNetwork(id));
            }
            ConfirmAction::PruneNetworks => {
                let _ = self.command_tx.try_send(Command::PruneNetworks);
            }
            ConfirmAction::ComposeDown { project, file } => {
                let _ = self.command_tx.try_send(Command::RunComposeAction {
                    project: Some(project),
                    file,
                    action: crate::docker::compose::ComposeAction::Down,
                });
            }
            ConfirmAction::DeleteRegistry { id, .. } => {
                if let Some(pos) = self.state.registry_profiles.iter().position(|p| p.id == id) {
                    let removed = self.state.registry_profiles.remove(pos);
                    let _ = delete_secret(&removed.credential_target());
                    let _ = save_profiles(&self.state.registry_profiles);
                    self.state.push_notification(
                        NotificationLevel::Info,
                        "Registry deleted",
                        format!(
                            "Removed '{}' and cleared stored credentials.",
                            removed.label
                        ),
                    );
                }
            }
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for file in dropped {
            if let Some(path) = file.path {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if name.ends_with(".yml") || name.ends_with(".yaml") {
                    let s = path.display().to_string();
                    self.state.compose_file_path = s.clone();
                    self.state.compose_preview = std::fs::read_to_string(&path).unwrap_or_default();
                    self.state.settings.push_recent_compose(&s);
                    self.state.set_page(Page::Compose);
                } else if name.ends_with(".env")
                    && let Ok(content) = std::fs::read_to_string(&path)
                {
                    let pairs = crate::system::dialogs::parse_dotenv(&content);
                    for (k, v) in pairs {
                        self.state
                            .create_container_spec
                            .env
                            .push(format!("{k}={v}"));
                    }
                    self.state.set_page(Page::Containers);
                    self.state.create_container_open = true;
                }
            }
        }
    }

    fn render_current_page(&mut self, ui: &mut egui::Ui) {
        match self.state.page {
            Page::Dashboard => {
                ui::dashboard::render_dashboard(ui, &mut self.state, &self.command_tx)
            }
            Page::Containers => {
                ui::containers::render_containers(ui, &mut self.state, &self.command_tx)
            }
            Page::LocalImages => ui::images::render_images(ui, &mut self.state, &self.command_tx),
            Page::Volumes => ui::volumes::render_volumes(ui, &mut self.state, &self.command_tx),
            Page::Networks => ui::networks::render_networks(ui, &mut self.state, &self.command_tx),
            Page::Compose => ui::compose::render_compose(ui, &mut self.state, &self.command_tx),
            Page::Registries => ui::registries::render_registries(ui, &mut self.state),
            Page::CloudHub => {
                ui::cloud_hub::render_cloud_hub(ui, &mut self.state, &self.command_tx)
            }
            Page::OxenAi => ui::oxen_ai::render_oxen_ai(ui, &mut self.state, &self.command_tx),
            Page::CommandCenter => {
                ui::command_palette::render_command_center(ui, &mut self.state, &self.command_tx)
            }
            Page::ResourceMonitor => {
                ui::resources::render_resources(ui, &self.state, &self.command_tx)
            }
            Page::Diagnostics => {
                ui::diagnostics::render_diagnostics(ui, &mut self.state, &self.command_tx)
            }
            Page::Settings => ui::settings::render_settings(ui, &mut self.state, &self.command_tx),
        }
    }
}
