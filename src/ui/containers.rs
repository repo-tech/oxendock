//! Live Docker container management.

use crate::runtime::Command;
use crate::state::app_state::{AppState, EngineStatus};
use crate::ui::components::{empty_state, page_header, status_badge, surface};
use crate::ui::theme;
use tokio::sync::mpsc;

pub fn render_containers(
    ui: &mut egui::Ui,
    state: &mut AppState,
    command_tx: &mpsc::UnboundedSender<Command>,
) {
    page_header(
        ui,
        "Containers",
        "Create, inspect, and control Docker containers",
    );

    surface(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.container_search)
                    .desired_width(260.0)
                    .hint_text("Search containers"),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Refresh").clicked() {
                    state.containers_loading = true;
                    let _ = command_tx.send(Command::ConnectDocker);
                    let _ = command_tx.send(Command::ListContainers);
                }
                match &state.engine_status {
                    EngineStatus::Connected => status_badge(ui, "CONNECTED", theme::ok_color()),
                    EngineStatus::Connecting => status_badge(ui, "CONNECTING", theme::warn_color()),
                    EngineStatus::Disconnected(_) => {
                        status_badge(ui, "OFFLINE", theme::error_color())
                    }
                    EngineStatus::Degraded => status_badge(ui, "DEGRADED", theme::warn_color()),
                    EngineStatus::NotConfigured => status_badge(ui, "READY", theme::muted_fg()),
                }
            });
        });
    });

    ui.add_space(10.0);

    if let Some(error) = &state.operation_error
        && matches!(state.engine_status, EngineStatus::Disconnected(_))
    {
        surface(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Docker engine unavailable")
                        .strong()
                        .color(theme::error_color()),
                );
                ui.label(egui::RichText::new(error).small().color(theme::muted_fg()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Retry").clicked() {
                        state.containers_loading = true;
                        let _ = command_tx.send(Command::ConnectDocker);
                        let _ = command_tx.send(Command::ListContainers);
                    }
                    if ui.button("Start Desktop").clicked() {
                        let _ = command_tx.send(Command::StartDockerDesktop);
                    }
                });
            });
        });
        ui.add_space(10.0);
    }

    if state.containers_loading {
        surface(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Loading containers...");
            });
        });
        ui.add_space(10.0);
    }

    let query = state.container_search.to_lowercase();
    let filtered: Vec<_> = state
        .containers
        .iter()
        .filter(|container| {
            if query.is_empty() {
                true
            } else {
                let name = container
                    .names
                    .as_ref()
                    .and_then(|names| names.first())
                    .map(|name| name.to_lowercase())
                    .unwrap_or_default();
                let image = container.image.as_deref().unwrap_or("").to_lowercase();
                name.contains(&query) || image.contains(&query)
            }
        })
        .collect();

    if filtered.is_empty() {
        let mut refresh_clicked = false;
        let description = if !state.container_search.is_empty() {
            "No containers match the current search."
        } else if matches!(state.engine_status, EngineStatus::Connected) {
            "Docker is connected. Run or create a container to populate this view."
        } else {
            "Connect Docker Desktop to see containers."
        };
        empty_state(
            ui,
            if state.container_search.is_empty() {
                "No containers"
            } else {
                "No matches"
            },
            description,
            Some("Refresh"),
            &mut refresh_clicked,
        );
        if refresh_clicked {
            state.containers_loading = true;
            let _ = command_tx.send(Command::ConnectDocker);
            let _ = command_tx.send(Command::ListContainers);
        }
    } else {
        surface(ui, |ui| {
            egui::Grid::new("container-list")
                .num_columns(5)
                .spacing([12.0, 8.0])
                .min_col_width(90.0)
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Container").strong().small());
                    ui.label(egui::RichText::new("Image").strong().small());
                    ui.label(egui::RichText::new("Status").strong().small());
                    ui.label(egui::RichText::new("Actions").strong().small());
                    ui.label(egui::RichText::new("Details").strong().small());
                    ui.end_row();

                    for container in filtered {
                        let id = container.id.as_deref().unwrap_or("");
                        let name = container
                            .names
                            .as_ref()
                            .and_then(|names| names.first())
                            .map(|name| name.trim_start_matches('/'))
                            .unwrap_or("(unnamed)");
                        let status = container.status.as_deref().unwrap_or("unknown");
                        let image = container.image.as_deref().unwrap_or("unknown");

                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(name).strong());
                            ui.label(
                                egui::RichText::new(short_id(id))
                                    .small()
                                    .color(theme::muted_fg()),
                            );
                        });
                        ui.label(image);
                        ui.label(status);
                        ui.horizontal(|ui| {
                            if ui.small_button("Start").clicked() {
                                let _ = command_tx.send(Command::StartContainer(id.to_string()));
                            }
                            if ui.small_button("Stop").clicked() {
                                let _ = command_tx.send(Command::StopContainer(id.to_string(), 10));
                            }
                            if ui.small_button("Restart").clicked() {
                                let _ =
                                    command_tx.send(Command::RestartContainer(id.to_string(), 10));
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.small_button("Logs").clicked() {
                                let _ = command_tx.send(Command::StreamLogs(id.to_string()));
                            }
                            if ui.small_button("Inspect").clicked() {
                                let _ = command_tx.send(Command::InspectContainer(id.to_string()));
                            }
                            if ui.small_button("Remove").clicked() {
                                let _ =
                                    command_tx.send(Command::RemoveContainer(id.to_string(), 10));
                            }
                        });
                        ui.end_row();
                        ui.separator();
                        ui.end_row();
                    }
                });
        });
    }

    if let Some(details) = &state.inspected_container {
        ui.add_space(10.0);
        surface(ui, |ui| {
            ui.collapsing("Container inspection", |ui| {
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .show(ui, |ui| {
                        ui.label(format!("{details:#?}"));
                    });
            });
        });
    }

    if !state.container_logs.is_empty() {
        ui.add_space(10.0);
        surface(ui, |ui| {
            ui.collapsing("Container logs", |ui| {
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .show(ui, |ui| {
                        for line in &state.container_logs {
                            ui.label(egui::RichText::new(line).monospace().small());
                        }
                    });
            });
        });
    }

    render_network_panel(ui, state, command_tx);
}

fn short_id(id: &str) -> String {
    if id.len() > 12 {
        id[..12].to_string()
    } else {
        id.to_string()
    }
}

fn render_network_panel(
    ui: &mut egui::Ui,
    state: &mut AppState,
    command_tx: &mpsc::UnboundedSender<Command>,
) {
    ui.add_space(10.0);
    ui.collapsing("Networks", |ui| {
        surface(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Refresh").clicked() {
                    let _ = command_tx.send(Command::ListNetworks);
                }
                ui.label("Container");
                ui.add(
                    egui::TextEdit::singleline(&mut state.network_container)
                        .desired_width(220.0)
                        .hint_text("Container ID or name"),
                );
            });
            ui.add_space(8.0);
            if state.networks.is_empty() {
                ui.label(
                    egui::RichText::new("No networks reported")
                        .small()
                        .color(theme::muted_fg()),
                );
            } else {
                egui::Grid::new("container-network-list")
                    .num_columns(4)
                    .spacing([12.0, 7.0])
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("Network").strong().small());
                        ui.label(egui::RichText::new("Driver").strong().small());
                        ui.label(egui::RichText::new("Scope").strong().small());
                        ui.label(egui::RichText::new("Actions").strong().small());
                        ui.end_row();
                        for network in &state.networks {
                            ui.label(network.name.as_deref().unwrap_or("(unnamed)"));
                            ui.label(network.driver.as_deref().unwrap_or("unknown"));
                            ui.label(network.scope.as_deref().unwrap_or("unknown"));
                            ui.horizontal(|ui| {
                                if !state.network_container.is_empty() {
                                    if ui.small_button("Connect").clicked() {
                                        let _ = command_tx.send(Command::ConnectNetwork(
                                            network.id.as_deref().unwrap_or("").to_string(),
                                            state.network_container.clone(),
                                        ));
                                    }
                                    if ui.small_button("Disconnect").clicked() {
                                        let _ = command_tx.send(Command::DisconnectNetwork(
                                            network.id.as_deref().unwrap_or("").to_string(),
                                            state.network_container.clone(),
                                        ));
                                    }
                                }
                            });
                            ui.end_row();
                        }
                    });
            }
        });
    });
}
