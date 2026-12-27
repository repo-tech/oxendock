//! Live Docker container management.

use crate::runtime::Command;
use crate::state::app_state::{AppState, EngineStatus};
use crate::ui::theme;
use tokio::sync::mpsc;

pub fn render_containers(
    ui: &mut egui::Ui,
    state: &mut AppState,
    command_tx: &mpsc::UnboundedSender<Command>,
) {
    ui.heading("Containers");
    ui.add_space(8.0);

    ui.horizontal(|ui| {
        if ui.button("Refresh").clicked() {
            state.containers_loading = true;
            let _ = command_tx.send(Command::ConnectDocker);
            let _ = command_tx.send(Command::ListContainers);
        }
        ui.label(match &state.engine_status {
            EngineStatus::Connected => "Engine connected",
            EngineStatus::Connecting => "Connecting...",
            EngineStatus::Disconnected(reason) => reason.as_str(),
            EngineStatus::Degraded => "Engine degraded",
            EngineStatus::NotConfigured => "Engine not configured",
        });
    });

    if let Some(error) = &state.operation_error {
        if matches!(state.engine_status, EngineStatus::Disconnected(_)) {
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(48, 38, 38))
                .inner_margin(14.0)
                .rounding(8.0)
                .show(ui, |ui| {
                    ui.strong("Docker Engine is not connected");
                    ui.label(error);
                    ui.horizontal(|ui| {
                        if ui.button("Start Docker Desktop").clicked() {
                            let _ = command_tx.send(Command::StartDockerDesktop);
                        }
                        if ui.button("Install Docker Desktop").clicked() {
                            let _ = command_tx.send(Command::InstallDockerDesktop);
                        }
                        if ui.button("Retry connection").clicked() {
                            state.containers_loading = true;
                            let _ = command_tx.send(Command::ConnectDocker);
                            let _ = command_tx.send(Command::ListContainers);
                        }
                    });
                });
        } else {
            ui.colored_label(theme::error_color(), error);
        }
    }

    if state.containers_loading {
        ui.spinner();
    }

    if state.containers.is_empty() {
        egui::Frame::none()
            .fill(egui::Color32::from_rgb(33, 36, 42))
            .inner_margin(24.0)
            .rounding(10.0)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new("No containers").strong().size(20.0));
                    ui.label("Containers returned by Docker will appear here.");
                });
            });
        return;
    }

    egui::Grid::new("container-table")
        .num_columns(6)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label(egui::RichText::new("Name").strong());
            ui.label(egui::RichText::new("Status").strong());
            ui.label(egui::RichText::new("Image").strong());
            ui.label(egui::RichText::new("Start").strong());
            ui.label(egui::RichText::new("Manage").strong());
            ui.label(egui::RichText::new("Inspect").strong());
            ui.end_row();

            for container in &state.containers {
                let id = container.id.as_deref().unwrap_or("");
                let name = container
                    .names
                    .as_ref()
                    .and_then(|names| names.first())
                    .map(|name| name.trim_start_matches('/'))
                    .unwrap_or("(unnamed)");
                ui.label(name);
                ui.label(container.status.as_deref().unwrap_or("unknown"));
                ui.label(container.image.as_deref().unwrap_or("unknown"));
                if ui
                    .add_enabled(!id.is_empty(), egui::Button::new("Start"))
                    .clicked()
                {
                    let _ = command_tx.send(Command::StartContainer(id.to_string()));
                }
                ui.horizontal(|ui| {
                    if ui.button("Stop").clicked() {
                        let _ = command_tx.send(Command::StopContainer(id.to_string(), 10));
                    }
                    if ui.button("Restart").clicked() {
                        let _ = command_tx.send(Command::RestartContainer(id.to_string(), 10));
                    }
                    if ui.button("Pause").clicked() {
                        let _ = command_tx.send(Command::PauseContainer(id.to_string()));
                    }
                    if ui.button("Unpause").clicked() {
                        let _ = command_tx.send(Command::UnpauseContainer(id.to_string()));
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("Details").clicked() {
                        let _ = command_tx.send(Command::InspectContainer(id.to_string()));
                    }
                    if ui.button("Logs").clicked() {
                        let _ = command_tx.send(Command::StreamLogs(id.to_string()));
                    }
                    if ui.button("Remove").clicked() {
                        let _ = command_tx.send(Command::RemoveContainer(id.to_string(), 10));
                    }
                });
                ui.end_row();
            }
        });

    if let Some(details) = &state.inspected_container {
        ui.add_space(12.0);
        ui.collapsing("Container details", |ui| {
            ui.label(format!("{details:#?}"));
        });
    }

    if !state.container_logs.is_empty() {
        ui.add_space(12.0);
        ui.collapsing("Container logs", |ui| {
            egui::ScrollArea::vertical()
                .max_height(240.0)
                .show(ui, |ui| {
                    for line in &state.container_logs {
                        ui.label(line);
                    }
                });
        });
    }

    ui.add_space(12.0);
    ui.collapsing("Networks", |ui| {
        ui.horizontal(|ui| {
            if ui.button("Refresh networks").clicked() {
                let _ = command_tx.send(Command::ListNetworks);
            }
            ui.label("Container ID/name");
            ui.text_edit_singleline(&mut state.network_container);
        });
        if state.networks_loading {
            ui.spinner();
        }
        egui::Grid::new("network-table")
            .num_columns(4)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label(egui::RichText::new("Network").strong());
                ui.label(egui::RichText::new("Driver").strong());
                ui.label(egui::RichText::new("Scope").strong());
                ui.label(egui::RichText::new("Actions").strong());
                ui.end_row();
                for network in &state.networks {
                    let network_id = network.id.as_deref().unwrap_or("");
                    let network_name = network.name.as_deref().unwrap_or("(unnamed)");
                    ui.label(network_name);
                    ui.label(network.driver.as_deref().unwrap_or("unknown"));
                    ui.label(network.scope.as_deref().unwrap_or("unknown"));
                    ui.horizontal(|ui| {
                        if ui.button("Connect").clicked() && !state.network_container.is_empty() {
                            let _ = command_tx.send(Command::ConnectNetwork(
                                network_id.to_string(),
                                state.network_container.clone(),
                            ));
                        }
                        if ui.button("Disconnect").clicked() && !state.network_container.is_empty()
                        {
                            let _ = command_tx.send(Command::DisconnectNetwork(
                                network_id.to_string(),
                                state.network_container.clone(),
                            ));
                        }
                    });
                    ui.end_row();
                }
            });
    });
}
