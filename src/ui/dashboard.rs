// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Operational Docker & OxenDock dashboard.
//!
//! Displays real Docker Engine metrics, independent daemon status, separated
//! Host vs. Docker storage, running container activity, and live Docker events.

use crate::daemon::DaemonStatus;
use crate::docker::containers::container_display_name;
use crate::runtime::events::Command;
use crate::state::app_state::{AppState, ContainerDetailTab, EngineStatus, Page};
use crate::system::disk::format_bytes;
use crate::ui::components::{
    kv_row, metric_card, page_header_with_actions, sparkline_chart, status_badge, surface,
};
use crate::ui::theme;
use bollard::models::ContainerSummaryStateEnum;
use tokio::sync::mpsc::Sender;

pub fn render_dashboard(ui: &mut egui::Ui, state: &mut AppState, command_tx: &Sender<Command>) {
    page_header_with_actions(
        ui,
        "Overview",
        "Real-time Docker Engine, daemon health, smart insights, and container activity",
        |ui| {
            if ui.button("Command Palette (Ctrl+K)").clicked() {
                state.command_palette_open = true;
                state.command_palette_query.clear();
            }
            if ui.button("Ask Oxen AI").clicked() {
                state.set_page(Page::OxenAi);
            }
            if ui.button("+ Create Container").clicked() {
                state.set_page(Page::Containers);
                state.create_container_open = true;
            }
        },
    );

    // Quick Actions & Real Data-Grounded Smart Insights
    ui.horizontal_wrapped(|ui| {
        if ui.small_button("Pull Image").clicked() {
            state.set_page(Page::LocalImages);
        }
        if ui.small_button("Open Compose").clicked() {
            state.set_page(Page::Compose);
        }
        if ui.small_button("Search Docker Hub").clicked() {
            state.set_page(Page::CloudHub);
        }
        if ui.small_button("Resource Monitor").clicked() {
            state.set_page(Page::ResourceMonitor);
        }
        if ui.small_button("Diagnostics").clicked() {
            state.set_page(Page::Diagnostics);
        }
    });
    ui.add_space(8.0);

    // Smart Insights grounded strictly in live Docker state
    let exited_count = state
        .containers
        .iter()
        .filter(|c| c.state == Some(ContainerSummaryStateEnum::EXITED))
        .count();
    let untagged_count = state
        .images
        .iter()
        .filter(|i| crate::docker::images::is_dangling(i))
        .count();
    if exited_count > 0 || untagged_count > 0 {
        surface(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("Insights")
                        .small()
                        .strong()
                        .color(theme::accent_color()),
                );
                if exited_count > 0 {
                    status_badge(
                        ui,
                        &format!("{exited_count} exited container(s)"),
                        theme::warn_color(),
                    );
                }
                if untagged_count > 0 {
                    status_badge(
                        ui,
                        &format!("{untagged_count} untagged image(s)"),
                        theme::info_color(),
                    );
                }
            });
        });
        ui.add_space(8.0);
    }

    // Actionable recovery banner when Docker Engine is offline / unavailable.
    if !state.engine_status.is_connected()
        && !matches!(
            state.engine_status,
            EngineStatus::NotConfigured | EngineStatus::Connecting
        )
    {
        egui::Frame::none()
            .fill(theme::error_color().gamma_multiply(0.08))
            .stroke(egui::Stroke::new(
                1.0_f32,
                theme::error_color().gamma_multiply(0.35),
            ))
            .rounding(egui::Rounding::same(theme::RADIUS_MD))
            .inner_margin(egui::Margin::same(12.0))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("Docker Engine is not connected")
                                .strong()
                                .color(theme::error_color()),
                        );
                        let hint = state
                            .engine_error
                            .as_ref()
                            .map(|e| e.suggested_action.as_str())
                            .unwrap_or("Start Docker Desktop or check your configured endpoint, then click Retry.");
                        ui.label(egui::RichText::new(hint).small().color(theme::muted_fg()));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Retry connection").clicked() {
                            let _ = command_tx.try_send(Command::ConnectDocker);
                        }
                        if ui.button("Start Docker Desktop").clicked() {
                            let _ = command_tx.try_send(Command::StartDockerDesktop);
                        }
                        if ui.button("Repair / Install").clicked() {
                            let _ = command_tx.try_send(Command::InstallDockerDesktop);
                        }
                    });
                });
            });
        ui.add_space(10.0);
    }

    // 6 real top metrics (responsive 6 or 3x2 depending on window width)
    let total_containers = state.containers.len();
    let running = state
        .containers
        .iter()
        .filter(|c| c.state == Some(ContainerSummaryStateEnum::RUNNING))
        .count();
    let stopped = total_containers.saturating_sub(running);
    let total_images = state.images.len();
    let total_volumes = state.volumes.len();
    let total_networks = state.networks.len();

    let metrics = [
        (
            "Total Containers",
            total_containers.to_string(),
            "Engine reported",
            theme::accent_color(),
        ),
        (
            "Running",
            running.to_string(),
            "Active workloads",
            theme::ok_color(),
        ),
        (
            "Stopped",
            stopped.to_string(),
            "Idle / exited",
            theme::muted_fg(),
        ),
        (
            "Images",
            total_images.to_string(),
            "Local store",
            theme::info_color(),
        ),
        (
            "Volumes",
            total_volumes.to_string(),
            "Persistent mounts",
            theme::accent_color(),
        ),
        (
            "Networks",
            total_networks.to_string(),
            "Configured bridges",
            theme::info_color(),
        ),
    ];

    if ui.available_width() >= 920.0 {
        ui.columns(6, |cols| {
            for (col, (title, val, detail, accent)) in cols.iter_mut().zip(metrics) {
                metric_card(col, title, &val, detail, accent);
            }
        });
    } else {
        ui.columns(3, |cols| {
            for (col, (title, val, detail, accent)) in cols.iter_mut().zip(&metrics[..3]) {
                metric_card(col, title, val, detail, *accent);
            }
        });
        ui.add_space(8.0);
        ui.columns(3, |cols| {
            for (col, (title, val, detail, accent)) in cols.iter_mut().zip(&metrics[3..]) {
                metric_card(col, title, val, detail, *accent);
            }
        });
    }

    ui.add_space(10.0);

    // Row 2: Docker Engine & OxenDock Daemon (independent cards)
    ui.columns(2, |cols| {
        cols[0].vertical(|ui| {
            surface(ui, |ui| {
                ui.set_min_height(178.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Docker Engine").strong().size(14.5));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (color, label) = engine_badge(&state.engine_status);
                        status_badge(ui, label, color);
                    });
                });
                ui.add_space(6.0);
                if let Some(meta) = &state.engine_metadata {
                    egui::Grid::new("dash-engine-meta")
                        .num_columns(2)
                        .spacing([14.0, 3.0])
                        .show(ui, |ui| {
                            kv_row(ui, "Engine Version", &meta.version);
                            kv_row(ui, "API Version", &format!("{} (min {})", meta.api_version, meta.min_api_version));
                            kv_row(ui, "OS / Arch", &format!("{} / {}", meta.os, meta.architecture));
                            kv_row(ui, "Endpoint", &meta.endpoint);
                            kv_row(ui, "Ping Latency", &format!("{} ms", meta.latency_ms));
                        });
                } else {
                    ui.label(
                        egui::RichText::new(engine_description(&state.engine_status))
                            .small()
                            .color(theme::muted_fg()),
                    );
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("Start Desktop").clicked() {
                        let _ = command_tx.try_send(Command::StartDockerDesktop);
                    }
                    if ui.small_button("Repair").clicked() {
                        let _ = command_tx.try_send(Command::InstallDockerDesktop);
                    }
                    if ui.small_button("Retry").clicked() {
                        let _ = command_tx.try_send(Command::ConnectDocker);
                    }
                    if state.engine_status.is_connected() && ui.small_button("Refresh Info").clicked() {
                        let _ = command_tx.try_send(Command::FetchEngineMetadata);
                        let _ = command_tx.try_send(Command::FetchDockerStorage);
                    }
                });
            });
        });

        cols[1].vertical(|ui| {
            surface(ui, |ui| {
                ui.set_min_height(178.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("OxenDock Daemon").strong().size(14.5));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (color, label) = daemon_badge(&state.daemon_status);
                        status_badge(ui, label, color);
                    });
                });
                ui.add_space(6.0);
                if let Some(info) = &state.daemon_info {
                    egui::Grid::new("dash-daemon-meta")
                        .num_columns(2)
                        .spacing([14.0, 3.0])
                        .show(ui, |ui| {
                            kv_row(
                                ui,
                                "Platform",
                                &format!(
                                    "{} / {}",
                                    info.get("os").and_then(|v| v.as_str()).unwrap_or("-"),
                                    info.get("architecture").and_then(|v| v.as_str()).unwrap_or("-")
                                ),
                            );
                            kv_row(
                                ui,
                                "IPC Transport",
                                info.get("ipc_transport").and_then(|v| v.as_str()).unwrap_or("-"),
                            );
                            kv_row(
                                ui,
                                "Endpoint",
                                info.get("ipc_endpoint").and_then(|v| v.as_str()).unwrap_or("-"),
                            );
                            kv_row(
                                ui,
                                "Process ID",
                                &info
                                    .get("process_id")
                                    .and_then(|v| v.as_u64())
                                    .map(|p| p.to_string())
                                    .unwrap_or_else(|| "-".into()),
                            );
                        });
                } else {
                    ui.label(
                        egui::RichText::new("Background daemon is optional while Docker Engine is managed directly. Start it to enable local IPC services.")
                            .small()
                            .color(theme::muted_fg()),
                    );
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("Start Daemon").clicked() {
                        let _ = command_tx.try_send(Command::StartDaemon);
                    }
                    if ui.small_button("Stop Daemon").clicked() {
                        let _ = command_tx.try_send(Command::StopDaemon);
                    }
                    if ui.small_button("Check Health").clicked() {
                        let _ = command_tx.try_send(Command::RefreshDaemon);
                    }
                });
            });
        });
    });

    ui.add_space(10.0);

    // Row 3: Resource Usage (Host vs Docker storage strictly separated) & Container Activity
    ui.columns(2, |cols| {
        cols[0].vertical(|ui| {
            surface(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Resource Usage").strong().size(14.5));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Monitor").clicked() {
                            state.set_page(Page::ResourceMonitor);
                        }
                    });
                });
                ui.add_space(6.0);
                ui.columns(2, |sc| {
                    sparkline_chart(
                        &mut sc[0],
                        &state.host_cpu_history,
                        100.0,
                        48.0,
                        theme::accent_color(),
                        &format!("Host CPU {:.1}%", state.host_metrics.cpu_usage_percent),
                    );
                    sparkline_chart(
                        &mut sc[1],
                        &state.host_mem_history,
                        100.0,
                        48.0,
                        theme::info_color(),
                        &format!("Host RAM {:.1}%", state.host_metrics.memory_usage_percent()),
                    );
                });
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(4.0);
                // Clearly separated Docker storage vs Host storage
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Docker Storage:").small().strong());
                    if state.docker_storage.available {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} total (Images {} · Volumes {} · Cache {})",
                                format_bytes(state.docker_storage.total_bytes),
                                format_bytes(state.docker_storage.images_size_bytes),
                                format_bytes(state.docker_storage.volumes_size_bytes),
                                format_bytes(state.docker_storage.build_cache_bytes),
                            ))
                            .small()
                            .color(theme::muted_fg()),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new("Unavailable (connect Docker Engine)")
                                .small()
                                .color(theme::muted_fg()),
                        );
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Host Disk:").small().strong());
                    if state.disk_info.available {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} free of {} ({:.1}% used)",
                                format_bytes(state.disk_info.free_bytes),
                                format_bytes(state.disk_info.total_bytes),
                                state.disk_info.usage_percent()
                            ))
                            .small()
                            .color(theme::muted_fg()),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new("Unavailable")
                                .small()
                                .color(theme::muted_fg()),
                        );
                    }
                });
            });
        });

        cols[1].vertical(|ui| {
            surface(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Container Activity")
                            .strong()
                            .size(14.5),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!("{running} running"))
                                .small()
                                .color(theme::ok_color()),
                        );
                    });
                });
                ui.add_space(6.0);
                if state.containers.is_empty() {
                    ui.label(
                        egui::RichText::new(if state.engine_status.is_connected() {
                            "No containers reported by Docker Engine."
                        } else {
                            "Connect Docker Engine to view container activity."
                        })
                        .small()
                        .color(theme::muted_fg()),
                    );
                } else {
                    let mut indices: Vec<usize> = (0..state.containers.len()).collect();
                    indices.sort_by_key(|&idx| {
                        if state.containers[idx].state == Some(ContainerSummaryStateEnum::RUNNING) {
                            0
                        } else {
                            1
                        }
                    });
                    let top_items: Vec<(
                        String,
                        String,
                        Option<ContainerSummaryStateEnum>,
                        String,
                    )> = indices
                        .into_iter()
                        .take(6)
                        .map(|idx| {
                            let c = &state.containers[idx];
                            (
                                c.id.clone().unwrap_or_default(),
                                container_display_name(c).to_string(),
                                c.state,
                                c.status.clone().unwrap_or_else(|| "-".into()),
                            )
                        })
                        .collect();
                    for (id, name, c_state, c_status) in top_items {
                        let is_running = c_state == Some(ContainerSummaryStateEnum::RUNNING);
                        let color = if is_running {
                            theme::ok_color()
                        } else if c_state == Some(ContainerSummaryStateEnum::PAUSED) {
                            theme::warn_color()
                        } else {
                            theme::muted_fg()
                        };
                        ui.horizontal(|ui| {
                            let (dot, _) =
                                ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
                            ui.painter().circle_filled(dot.center(), 3.2, color);
                            if ui
                                .link(egui::RichText::new(&name).small().strong())
                                .clicked()
                            {
                                state.active_container_id = Some(id.clone());
                                state.container_detail_tab = ContainerDetailTab::Overview;
                                state.set_page(Page::Containers);
                                let _ = command_tx.try_send(Command::InspectContainer(id.clone()));
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(&c_status)
                                            .size(11.0)
                                            .color(theme::muted_fg()),
                                    );
                                },
                            );
                        });
                    }
                }
            });
        });
    });

    ui.add_space(10.0);

    // Row 4: Real Recent Activity Feed (from Docker events + actions)
    surface(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Recent Activity").strong().size(14.5));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new("Live Docker Engine events")
                        .size(11.0)
                        .color(theme::muted_fg()),
                );
            });
        });
        ui.add_space(6.0);
        if state.activity_feed.is_empty() {
            ui.label(
                egui::RichText::new(
                    "No engine events recorded in this session yet. Events appear automatically when containers, images, volumes, or networks change.",
                )
                .small()
                .color(theme::muted_fg()),
            );
        } else {
            egui::Grid::new("dashboard-activity-feed")
                .num_columns(4)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    for entry in state.activity_feed.iter().take(12) {
                        ui.label(
                            egui::RichText::new(&entry.timestamp)
                                .size(11.0)
                                .monospace()
                                .color(theme::muted_fg()),
                        );
                        status_badge(
                            ui,
                            &entry.kind.to_uppercase(),
                            match entry.kind.as_str() {
                                "container" => theme::accent_color(),
                                "image" => theme::info_color(),
                                "volume" => theme::warn_color(),
                                _ => theme::muted_fg(),
                            },
                        );
                        ui.label(
                            egui::RichText::new(&entry.action)
                                .small()
                                .strong()
                                .color(theme::text_color()),
                        );
                        ui.label(
                            egui::RichText::new(if entry.detail.is_empty() {
                                entry.target.clone()
                            } else {
                                format!("{} ({})", entry.target, entry.detail)
                            })
                            .small()
                            .color(theme::muted_fg()),
                        );
                        ui.end_row();
                    }
                });
        }
    });
}

fn engine_badge(status: &EngineStatus) -> (egui::Color32, &'static str) {
    match status {
        EngineStatus::Connected => (theme::ok_color(), "CONNECTED"),
        EngineStatus::Connecting => (theme::warn_color(), "CONNECTING"),
        EngineStatus::Recovering => (theme::warn_color(), "RECOVERING"),
        EngineStatus::Degraded => (theme::warn_color(), "DEGRADED"),
        EngineStatus::Unavailable => (theme::error_color(), "UNAVAILABLE"),
        EngineStatus::Disconnected(_) => (theme::error_color(), "OFFLINE"),
        EngineStatus::NotConfigured => (theme::muted_fg(), "INITIALIZING"),
    }
}

fn engine_description(status: &EngineStatus) -> &'static str {
    match status {
        EngineStatus::Connected => "Docker Engine API is reachable.",
        EngineStatus::Connecting => "Checking configured and default Docker endpoints...",
        EngineStatus::Recovering => "Waiting for Docker Desktop to start...",
        EngineStatus::Degraded => "Docker Engine is responding in a degraded state.",
        EngineStatus::Unavailable => "Docker Engine is unavailable on this host.",
        EngineStatus::Disconnected(_) => "Unable to reach the Docker Engine API.",
        EngineStatus::NotConfigured => "Waiting for initial connection check.",
    }
}

fn daemon_badge(status: &DaemonStatus) -> (egui::Color32, &'static str) {
    match status {
        DaemonStatus::Connected => (theme::ok_color(), "RUNNING"),
        DaemonStatus::Connecting => (theme::warn_color(), "CONNECTING"),
        DaemonStatus::Disconnected => (theme::muted_fg(), "STOPPED"),
        DaemonStatus::Error(_) => (theme::error_color(), "ERROR"),
    }
}
