// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Dedicated Resource Monitor page.
//!
//! Strictly separates Host machine metrics (sysinfo), OxenDock's own process
//! footprint, Docker-managed storage (`/system/df`), and per-container stats.

use crate::docker::containers::container_display_name;
use crate::runtime::events::Command;
use crate::state::app_state::AppState;
use crate::system::disk::format_bytes;
use crate::ui::components::{
    kv_row, metric_card, page_header_with_actions, sparkline_chart, surface,
};
use crate::ui::theme;
use bollard::models::ContainerSummaryStateEnum;
use tokio::sync::mpsc::Sender;

pub fn render_resources(ui: &mut egui::Ui, state: &AppState, command_tx: &Sender<Command>) {
    page_header_with_actions(
        ui,
        "Resource Monitor",
        "Host system usage, OxenDock footprint, Docker storage, and per-container stats",
        |ui| {
            if ui.button("Refresh Now").clicked() {
                let _ = command_tx.try_send(Command::RefreshSystemInformation);
                if state.engine_status.is_connected() {
                    let _ = command_tx.try_send(Command::FetchDockerStorage);
                    for c in &state.containers {
                        if c.state == Some(ContainerSummaryStateEnum::RUNNING)
                            && let Some(id) = &c.id
                        {
                            let _ = command_tx.try_send(Command::FetchContainerStats(id.clone()));
                        }
                    }
                }
            }
        },
    );

    // Top summary row: Host vs OxenDock footprint
    ui.columns(4, |cols| {
        metric_card(
            &mut cols[0],
            "Host CPU",
            &format!("{:.1}%", state.host_metrics.cpu_usage_percent),
            &format!("{} logical cores", state.host_metrics.logical_cpu_count),
            theme::accent_color(),
        );
        metric_card(
            &mut cols[1],
            "Host Memory",
            &format!("{:.1}%", state.host_metrics.memory_usage_percent()),
            &format!(
                "{} / {}",
                format_bytes(state.host_metrics.used_memory_bytes),
                format_bytes(state.host_metrics.total_memory_bytes)
            ),
            theme::info_color(),
        );
        metric_card(
            &mut cols[2],
            "OxenDock Memory",
            &format_bytes(state.host_metrics.app_memory_bytes),
            &format!("App CPU {:.1}%", state.host_metrics.app_cpu_percent),
            theme::ok_color(),
        );
        let storage_label = if state.docker_storage.available {
            format_bytes(state.docker_storage.total_bytes)
        } else {
            "n/a".into()
        };
        metric_card(
            &mut cols[3],
            "Docker Storage",
            &storage_label,
            "Engine-reported /system/df",
            theme::warn_color(),
        );
    });

    ui.add_space(10.0);

    // Live Sparkline Charts (Host)
    ui.columns(2, |cols| {
        surface(&mut cols[0], |ui| {
            ui.label(egui::RichText::new("Host CPU History").strong().size(14.0));
            ui.add_space(6.0);
            sparkline_chart(
                ui,
                &state.host_cpu_history,
                100.0,
                90.0,
                theme::accent_color(),
                &state.host_metrics.cpu_brand,
            );
        });
        surface(&mut cols[1], |ui| {
            ui.label(
                egui::RichText::new("Host Memory History")
                    .strong()
                    .size(14.0),
            );
            ui.add_space(6.0);
            sparkline_chart(
                ui,
                &state.host_mem_history,
                100.0,
                90.0,
                theme::info_color(),
                &format!(
                    "{} available",
                    format_bytes(state.host_metrics.available_memory_bytes)
                ),
            );
        });
    });

    ui.add_space(10.0);

    // Docker-managed storage vs Host Disks (strictly separated)
    ui.columns(2, |cols| {
        surface(&mut cols[0], |ui| {
            ui.label(
                egui::RichText::new("Docker-Managed Storage (/system/df)")
                    .strong()
                    .size(14.0),
            );
            ui.add_space(6.0);
            if state.docker_storage.available {
                egui::Grid::new("res-docker-df-grid")
                    .num_columns(2)
                    .spacing([18.0, 4.0])
                    .show(ui, |ui| {
                        kv_row(
                            ui,
                            "Images",
                            &format_bytes(state.docker_storage.images_size_bytes),
                        );
                        kv_row(
                            ui,
                            "Container Writable Layers",
                            &format_bytes(state.docker_storage.containers_rw_bytes),
                        );
                        kv_row(
                            ui,
                            "Volumes",
                            &format_bytes(state.docker_storage.volumes_size_bytes),
                        );
                        kv_row(
                            ui,
                            "Build Cache",
                            &format_bytes(state.docker_storage.build_cache_bytes),
                        );
                        kv_row(
                            ui,
                            "Total Docker Usage",
                            &format_bytes(state.docker_storage.total_bytes),
                        );
                    });
            } else {
                ui.label(
                    egui::RichText::new(
                        "Connect Docker Engine to inspect engine-reported storage.",
                    )
                    .small()
                    .color(theme::muted_fg()),
                );
            }
        });

        surface(&mut cols[1], |ui| {
            ui.label(
                egui::RichText::new("Host Disks (sysinfo)")
                    .strong()
                    .size(14.0),
            );
            ui.add_space(6.0);
            if state.all_disks.is_empty() {
                ui.label(
                    egui::RichText::new("No host disk telemetry available.")
                        .small()
                        .color(theme::muted_fg()),
                );
            } else {
                for disk in &state.all_disks {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(if disk.name.is_empty() {
                                "Disk"
                            } else {
                                &disk.name
                            })
                            .small()
                            .strong(),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "{} free / {}",
                                format_bytes(disk.free_bytes),
                                format_bytes(disk.total_bytes)
                            ))
                            .small()
                            .color(theme::muted_fg()),
                        );
                    });
                    ui.add(
                        egui::ProgressBar::new((disk.usage_percent() / 100.0) as f32)
                            .show_percentage()
                            .fill(theme::accent_color()),
                    );
                    ui.add_space(4.0);
                }
            }
        });
    });

    ui.add_space(10.0);

    // Per-container resource consumption table
    surface(ui, |ui| {
        ui.label(
            egui::RichText::new("Container Resource Consumption")
                .strong()
                .size(14.0),
        );
        ui.add_space(6.0);
        let running: Vec<_> = state
            .containers
            .iter()
            .filter(|c| c.state == Some(ContainerSummaryStateEnum::RUNNING))
            .collect();
        if running.is_empty() {
            ui.label(
                egui::RichText::new("No running containers to monitor.")
                    .small()
                    .color(theme::muted_fg()),
            );
        } else {
            egui::Grid::new("res-container-stats-table")
                .num_columns(6)
                .striped(true)
                .spacing([14.0, 5.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Container").small().strong());
                    ui.label(egui::RichText::new("CPU").small().strong());
                    ui.label(egui::RichText::new("Memory").small().strong());
                    ui.label(egui::RichText::new("Net RX/TX").small().strong());
                    ui.label(egui::RichText::new("Block R/W").small().strong());
                    ui.label(egui::RichText::new("PIDs").small().strong());
                    ui.end_row();
                    for c in running {
                        let id = c.id.as_deref().unwrap_or("");
                        let s = state.container_stats.get(id);
                        ui.label(
                            egui::RichText::new(container_display_name(c))
                                .small()
                                .strong(),
                        );
                        ui.label(
                            egui::RichText::new(
                                s.and_then(|x| x.cpu_percent)
                                    .map(|v| format!("{v:.2}%"))
                                    .unwrap_or_else(|| "-".into()),
                            )
                            .small()
                            .monospace(),
                        );
                        ui.label(
                            egui::RichText::new(
                                s.and_then(|x| x.memory_usage_bytes)
                                    .map(format_bytes)
                                    .unwrap_or_else(|| "-".into()),
                            )
                            .small()
                            .monospace(),
                        );
                        ui.label(
                            egui::RichText::new(
                                s.map(|x| {
                                    format!(
                                        "{} / {}",
                                        format_bytes(x.network_rx_bytes),
                                        format_bytes(x.network_tx_bytes)
                                    )
                                })
                                .unwrap_or_else(|| "-".into()),
                            )
                            .small()
                            .monospace(),
                        );
                        ui.label(
                            egui::RichText::new(
                                s.map(|x| {
                                    format!(
                                        "{} / {}",
                                        format_bytes(x.block_read_bytes),
                                        format_bytes(x.block_write_bytes)
                                    )
                                })
                                .unwrap_or_else(|| "-".into()),
                            )
                            .small()
                            .monospace(),
                        );
                        ui.label(
                            egui::RichText::new(
                                s.and_then(|x| x.pids)
                                    .map(|p| p.to_string())
                                    .unwrap_or_else(|| "-".into()),
                            )
                            .small()
                            .monospace(),
                        );
                        ui.end_row();
                    }
                });
        }
    });
}
