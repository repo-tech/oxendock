//! Live Docker and daemon overview.

use crate::runtime::events::Command;
use crate::state::app_state::{AppState, EngineStatus};
use crate::system::disk::format_bytes;
use crate::ui::components::{metric_card, page_header, status_badge, surface};
use crate::ui::theme;
use tokio::sync::mpsc;

pub fn render_dashboard(
    ui: &mut egui::Ui,
    state: &AppState,
    command_tx: &mpsc::UnboundedSender<Command>,
) {
    page_header(
        ui,
        "Overview",
        "Docker engine, daemon health, storage, and resources",
    );

    ui.columns(4, |columns| {
        let running = state
            .containers
            .iter()
            .filter(|container| {
                container.state == Some(bollard::models::ContainerSummaryStateEnum::RUNNING)
            })
            .count();
        let stopped = state.containers.len().saturating_sub(running);

        columns[0].vertical(|ui| {
            metric_card(
                ui,
                "Containers",
                &state.containers.len().to_string(),
                "Total reported",
                theme::accent_color(),
            );
        });
        columns[1].vertical(|ui| {
            metric_card(
                ui,
                "Running",
                &running.to_string(),
                "Docker reported",
                theme::ok_color(),
            );
        });
        columns[2].vertical(|ui| {
            metric_card(
                ui,
                "Stopped",
                &stopped.to_string(),
                "Docker reported",
                theme::muted_fg(),
            );
        });
        columns[3].vertical(|ui| {
            metric_card(
                ui,
                "Images",
                &state.images.len().to_string(),
                "Local cache",
                theme::accent_color(),
            );
        });
    });

    ui.add_space(12.0);

    ui.columns(2, |columns| {
        columns[0].vertical(|ui| {
            surface(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Docker Engine").strong().size(16.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (color, label) = engine_status(&state.engine_status);
                        status_badge(ui, label, color);
                    });
                });
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(engine_detail(state))
                        .small()
                        .color(theme::muted_fg()),
                );
                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Start Desktop").clicked() {
                        let _ = command_tx.send(Command::StartDockerDesktop);
                    }
                    if ui.button("Repair").clicked() {
                        let _ = command_tx.send(Command::InstallDockerDesktop);
                    }
                    if ui.button("Retry").clicked() {
                        let _ = command_tx.send(Command::ConnectDocker);
                        let _ = command_tx.send(Command::ListContainers);
                        let _ = command_tx.send(Command::ListImages);
                        let _ = command_tx.send(Command::ListNetworks);
                    }
                });
            });
        });

        columns[1].vertical(|ui| {
            surface(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("OxenDock Daemon").strong().size(16.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (color, label) = daemon_status(&state.daemon_status);
                        status_badge(ui, label, color);
                    });
                });
                ui.add_space(10.0);
                if let Some(info) = &state.daemon_info {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} / {} · {}",
                            info.get("os")
                                .and_then(|value| value.as_str())
                                .unwrap_or("unknown"),
                            info.get("architecture")
                                .and_then(|value| value.as_str())
                                .unwrap_or("unknown"),
                            info.get("ipc_transport")
                                .and_then(|value| value.as_str())
                                .unwrap_or("unknown")
                        ))
                        .small()
                        .color(theme::muted_fg()),
                    );
                } else {
                    ui.label(
                        egui::RichText::new("Daemon health has not been reported")
                            .small()
                            .color(theme::muted_fg()),
                    );
                }
                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Start").clicked() {
                        let _ = command_tx.send(Command::StartDaemon);
                    }
                    if ui.button("Stop").clicked() {
                        let _ = command_tx.send(Command::StopDaemon);
                    }
                    if ui.button("Refresh").clicked() {
                        let _ = command_tx.send(Command::RefreshDaemon);
                    }
                });
            });
        });
    });

    ui.add_space(12.0);

    ui.columns(2, |columns| {
        columns[0].vertical(|ui| {
            surface(ui, |ui| {
                ui.label(egui::RichText::new("Host storage").strong().size(16.0));
                ui.add_space(10.0);
                if state.disk_info.available {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format_bytes(state.disk_info.free_bytes))
                                .strong()
                                .size(20.0),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "free of {}",
                                format_bytes(state.disk_info.total_bytes)
                            ))
                            .small()
                            .color(theme::muted_fg()),
                        );
                    });
                    let percent = state.disk_info.usage_percent() as f32 / 100.0;
                    ui.add_space(8.0);
                    ui.add(
                        egui::ProgressBar::new(percent)
                            .show_percentage()
                            .fill(theme::accent_color()),
                    );
                } else {
                    ui.label(
                        egui::RichText::new("Host disk metrics unavailable")
                            .small()
                            .color(theme::muted_fg()),
                    );
                }
            });
        });

        columns[1].vertical(|ui| {
            surface(ui, |ui| {
                ui.label(
                    egui::RichText::new("Recent workspace state")
                        .strong()
                        .size(16.0),
                );
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(format!(
                        "{} containers · {} images · {} networks",
                        state.containers.len(),
                        state.images.len(),
                        state.networks.len()
                    ))
                    .small()
                    .color(theme::muted_fg()),
                );
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Values reflect the latest successful engine polls")
                        .small()
                        .color(theme::muted_fg()),
                );
            });
        });
    });
}

fn engine_status(status: &EngineStatus) -> (egui::Color32, &'static str) {
    match status {
        EngineStatus::Connected => (theme::ok_color(), "CONNECTED"),
        EngineStatus::Connecting => (theme::warn_color(), "CONNECTING"),
        EngineStatus::Degraded => (theme::warn_color(), "DEGRADED"),
        EngineStatus::Disconnected(_) => (theme::error_color(), "OFFLINE"),
        EngineStatus::NotConfigured => (theme::muted_fg(), "READY"),
    }
}

fn engine_detail(state: &AppState) -> &'static str {
    match &state.engine_status {
        EngineStatus::Connected => "Docker API is reachable and responding.",
        EngineStatus::Connecting => "Checking Docker named pipes and TCP endpoints.",
        EngineStatus::Disconnected(_) => "The Docker API is unavailable.",
        EngineStatus::Degraded => "Docker is reachable but reports degraded state.",
        EngineStatus::NotConfigured => "Waiting for the first Docker connection check.",
    }
}

fn daemon_status(status: &crate::daemon::DaemonStatus) -> (egui::Color32, &'static str) {
    match status {
        crate::daemon::DaemonStatus::Connected => (theme::ok_color(), "CONNECTED"),
        crate::daemon::DaemonStatus::Connecting => (theme::warn_color(), "CONNECTING"),
        crate::daemon::DaemonStatus::Disconnected => (theme::muted_fg(), "STOPPED"),
        crate::daemon::DaemonStatus::Error(_) => (theme::error_color(), "UNAVAILABLE"),
    }
}
