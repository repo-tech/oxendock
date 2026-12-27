//! Main application.
//!
//! Ties together state, the background runtime, and the UI. The UI render loop
//! never performs blocking work: it polls incoming events non-blockingly and
//! dispatches commands to the shared Tokio runtime.

use crate::runtime::events::{Command, Event};
use crate::state::app_state::{AppState, Page};
use crate::ui;
use std::time::Instant;
use tokio::sync::mpsc;

/// The OxenDock desktop application (eframe frontend).
pub struct OxenDockApp {
    state: AppState,
    command_tx: mpsc::UnboundedSender<Command>,
    event_rx: mpsc::UnboundedReceiver<Event>,
    last_system_refresh: Option<Instant>,
}

impl OxenDockApp {
    pub fn new(
        state: AppState,
        command_tx: mpsc::UnboundedSender<Command>,
        event_rx: mpsc::UnboundedReceiver<Event>,
    ) -> Self {
        Self {
            state,
            command_tx,
            event_rx,
            last_system_refresh: None,
        }
    }

    /// Eframe entry point: called once after the window is created.
    pub fn initialize(&mut self) {
        // Kick off an initial asynchronous system information refresh.
        let _ = self.command_tx.send(Command::RefreshSystemInformation);
        let _ = self.command_tx.send(Command::RefreshDaemon);
        let _ = self.command_tx.send(Command::ConnectDocker);
        self.state.containers_loading = true;
        self.state.images_loading = true;
        self.state.networks_loading = true;
        let _ = self.command_tx.send(Command::ListContainers);
        let _ = self.command_tx.send(Command::ListImages);
        let _ = self.command_tx.send(Command::ListNetworks);
        self.last_system_refresh = Some(Instant::now());
    }
}

impl eframe::App for OxenDockApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Apply the user's theme preference every frame (cheap, idempotent).
        ui::theme::apply_theme(ctx, self.state.settings.theme);

        // Drain all pending background events without blocking the render loop.
        self.process_events(ctx);

        // Controlled, non-blocking periodic system refresh.
        self.maybe_refresh_system(ctx);

        // Build the shell: top bar, sidebar, and central content area.
        egui::TopBottomPanel::top("oxendock_topbar").show(ctx, |ui| {
            ui::topbar::render_topbar(ui, &self.state, &self.command_tx);
        });

        // Left sidebar navigation.
        let selected_page = egui::SidePanel::left("oxendock_sidebar")
            .resizable(false)
            .default_width(208.0)
            .show(ctx, |ui| {
                ui::sidebar::render_sidebar(ui, &self.state, &self.command_tx)
            })
            .inner;

        if let Some(page) = selected_page {
            self.state.set_page(page);
            ctx.request_repaint();
        }

        // Central content area for the currently selected page.
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::Frame::none()
                .inner_margin(egui::Margin::symmetric(18.0, 14.0))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("oxendock-main-scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            self.render_current_page(ui);
                        });
                });
        });
    }
}

impl OxenDockApp {
    /// Drain pending events and apply them to state. Never blocks.
    fn process_events(&mut self, ctx: &egui::Context) {
        let mut repaint = false;
        while let Ok(event) = self.event_rx.try_recv() {
            repaint = true;
            match event {
                Event::SystemInformationUpdated(disk) => {
                    tracing::debug!("system information updated: {:?}", disk.name);
                    self.state.set_system_refreshing(false);
                    self.state.update_disk_info(disk);
                }
                Event::EngineConnectionChanged(status) => {
                    tracing::debug!("engine connection changed: {:?}", status.label());
                    self.state.set_engine_status(status);
                }
                Event::DaemonConnectionChanged(status) => {
                    self.state.daemon_status = status;
                }
                Event::DaemonInfo(info) => {
                    self.state.daemon_info = Some(info);
                }
                Event::OperationFailed(message) => {
                    tracing::warn!("background operation failed: {}", message);
                    self.state.set_system_refreshing(false);
                    self.state.set_operation_error(Some(message));
                }
                Event::ContainerStarted(id) => {
                    self.state.set_operation_error(None);
                    let _ = self.command_tx.send(Command::ListContainers);
                    tracing::info!("container started: {}", id);
                }
                Event::ContainerStopped(id) => {
                    self.state.set_operation_error(None);
                    let _ = self.command_tx.send(Command::ListContainers);
                    tracing::info!("container stopped: {}", id);
                }
                Event::ContainerDied(id) => {
                    tracing::warn!("container died: {}", id);
                }
                Event::ContainerProgress(id, status) => {
                    self.state.pull_progress.push(format!("{id}: {status}"));
                    let _ = self.command_tx.send(Command::ListContainers);
                }
                Event::ContainerList(containers) => {
                    self.state.containers_loading = false;
                    self.state.containers = containers;
                }
                Event::ContainerInspect(details) => {
                    self.state.inspected_container = Some(*details);
                }
                Event::ContainerLogs(lines) => {
                    self.state.container_logs = lines;
                }
                Event::ImageList(images) => {
                    self.state.images_loading = false;
                    self.state.images = images;
                }
                Event::NetworkList(networks) => {
                    self.state.networks_loading = false;
                    self.state.networks = networks;
                }
                Event::ImagePullProgress(image, progress) => {
                    self.state
                        .pull_progress
                        .push(format!("{image}: {:.0}%", progress));
                }
            }
        }
        if repaint {
            ctx.request_repaint();
        }
    }

    /// Send a RefreshSystemInformation command when the configured interval has
    /// elapsed. The actual disk gathering happens on the background runtime.
    fn maybe_refresh_system(&mut self, ctx: &egui::Context) {
        let interval_ms = self.state.settings.system_refresh_ms;
        let due = self
            .last_system_refresh
            .is_none_or(|last| last.elapsed() >= std::time::Duration::from_millis(interval_ms));

        if due {
            self.state.set_system_refreshing(true);
            let _ = self.command_tx.send(Command::RefreshSystemInformation);
            let _ = self.command_tx.send(Command::RefreshDaemon);
            let _ = self.command_tx.send(Command::ConnectDocker);
            let _ = self.command_tx.send(Command::ListContainers);
            let _ = self.command_tx.send(Command::ListImages);
            let _ = self.command_tx.send(Command::ListNetworks);
            self.last_system_refresh = Some(Instant::now());
            ctx.request_repaint();
        }
    }

    /// Render the page currently selected in the navigation state.
    fn render_current_page(&mut self, ui: &mut egui::Ui) {
        match self.state.page {
            Page::Dashboard => ui::dashboard::render_dashboard(ui, &self.state, &self.command_tx),
            Page::Containers => {
                ui::containers::render_containers(ui, &mut self.state, &self.command_tx)
            }
            Page::LocalImages => ui::images::render_images(ui, &mut self.state, &self.command_tx),
            Page::CloudHub => ui::cloud_hub::render_cloud_hub(ui, &mut self.state),
            Page::Volumes => ui::volumes::render_volumes(ui),
            Page::Settings => ui::settings::render_settings(ui, &mut self.state, &self.command_tx),
        }
    }
}
