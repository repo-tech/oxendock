// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! System health diagnostics and actionable error recovery page.

use crate::cloud::authentication::credential_store_status;
use crate::daemon::DaemonStatus;
use crate::runtime::events::Command;
use crate::state::app_state::{AppState, EngineStatus};
use crate::ui::components::{error_state, kv_row, page_header_with_actions, status_badge, surface};
use crate::ui::theme;
use tokio::sync::mpsc::Sender;

pub fn render_diagnostics(ui: &mut egui::Ui, state: &mut AppState, command_tx: &Sender<Command>) {
    page_header_with_actions(
        ui,
        "Diagnostics",
        "Inspect Docker Engine, OxenDock daemon IPC, Compose CLI, credential store, and error history",
        |ui| {
            if ui.button("Copy Report").clicked() {
                let report = build_diagnostic_report(state);
                ui.output_mut(|o| o.copied_text = report);
            }
            if ui.button("Run All Checks").clicked() {
                let _ = command_tx.try_send(Command::ConnectDocker);
                let _ = command_tx.try_send(Command::RefreshDaemon);
                let _ = command_tx.try_send(Command::DetectCompose);
                let _ = command_tx.try_send(Command::RefreshSystemInformation);
            }
        },
    );

    ui.columns(2, |cols| {
        surface(&mut cols[0], |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Docker Engine Probe")
                        .strong()
                        .size(14.5),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (c, l) = if state.engine_status.is_connected() {
                        (theme::ok_color(), "HEALTHY")
                    } else if matches!(
                        state.engine_status,
                        EngineStatus::Connecting | EngineStatus::Recovering
                    ) {
                        (theme::warn_color(), "PROBING")
                    } else {
                        (theme::error_color(), "UNREACHABLE")
                    };
                    status_badge(ui, l, c);
                });
            });
            ui.add_space(6.0);
            egui::Grid::new("diag-docker-grid")
                .num_columns(2)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    kv_row(ui, "Status", state.engine_status.label());
                    kv_row(
                        ui,
                        "Endpoint",
                        state
                            .engine_metadata
                            .as_ref()
                            .map(|m| m.endpoint.as_str())
                            .unwrap_or(if state.settings.docker_endpoint.is_empty() {
                                "auto-discovery"
                            } else {
                                &state.settings.docker_endpoint
                            }),
                    );
                    kv_row(
                        ui,
                        "Version",
                        state
                            .engine_metadata
                            .as_ref()
                            .map(|m| m.version.as_str())
                            .unwrap_or("-"),
                    );
                    kv_row(
                        ui,
                        "API Version",
                        state
                            .engine_metadata
                            .as_ref()
                            .map(|m| m.api_version.as_str())
                            .unwrap_or("-"),
                    );
                    kv_row(
                        ui,
                        "Latency",
                        &state
                            .engine_metadata
                            .as_ref()
                            .map(|m| format!("{} ms", m.latency_ms))
                            .unwrap_or_else(|| "-".into()),
                    );
                    kv_row(
                        ui,
                        "Reconnect Attempts",
                        &state.reconnect_failures.to_string(),
                    );
                });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Retry Connect").clicked() {
                    let _ = command_tx.try_send(Command::ConnectDocker);
                }
                if ui.small_button("Start Docker Desktop").clicked() {
                    let _ = command_tx.try_send(Command::StartDockerDesktop);
                }
                if ui.small_button("Install / Repair").clicked() {
                    let _ = command_tx.try_send(Command::InstallDockerDesktop);
                }
            });
        });

        surface(&mut cols[1], |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Daemon & Subsystems")
                        .strong()
                        .size(14.5),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (c, l) = match state.daemon_status {
                        DaemonStatus::Connected => (theme::ok_color(), "DAEMON UP"),
                        DaemonStatus::Connecting => (theme::warn_color(), "CONNECTING"),
                        DaemonStatus::Disconnected => (theme::muted_fg(), "STOPPED"),
                        DaemonStatus::Error(_) => (theme::error_color(), "ERROR"),
                    };
                    status_badge(ui, l, c);
                });
            });
            ui.add_space(6.0);
            egui::Grid::new("diag-subsystems-grid")
                .num_columns(2)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    kv_row(ui, "Daemon IPC", state.daemon_status.label());
                    kv_row(
                        ui,
                        "Compose CLI",
                        if state.compose_env.available {
                            &state.compose_env.version
                        } else {
                            "Not detected"
                        },
                    );
                    let (store_name, store_available) = credential_store_status();
                    let store_status = if store_available {
                        format!("{store_name} (available)")
                    } else {
                        format!("{store_name} (unavailable)")
                    };
                    kv_row(ui, "Credential Store", &store_status);
                    kv_row(
                        ui,
                        "Settings File",
                        &crate::state::settings::Settings::path()
                            .display()
                            .to_string(),
                    );
                });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Start Daemon").clicked() {
                    let _ = command_tx.try_send(Command::StartDaemon);
                }
                if ui.small_button("Stop Daemon").clicked() {
                    let _ = command_tx.try_send(Command::StopDaemon);
                }
                if ui.small_button("Probe Daemon").clicked() {
                    let _ = command_tx.try_send(Command::RefreshDaemon);
                }
                if ui.small_button("Detect Compose").clicked() {
                    let _ = command_tx.try_send(Command::DetectCompose);
                }
            });
        });
    });

    ui.add_space(10.0);

    surface(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Recent Error Diagnostics")
                    .strong()
                    .size(14.5),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !state.recent_errors.is_empty() && ui.small_button("Clear History").clicked() {
                    state.recent_errors.clear();
                }
            });
        });
        ui.add_space(6.0);
        if state.recent_errors.is_empty() {
            ui.label(
                egui::RichText::new("No errors recorded in this session.")
                    .small()
                    .color(theme::ok_color()),
            );
        } else {
            let errors: Vec<_> = state.recent_errors.iter().cloned().collect();
            for err in &errors {
                error_state(ui, err, || {
                    let _ = command_tx.try_send(Command::ConnectDocker);
                });
                ui.add_space(6.0);
            }
        }
    });
}

fn build_diagnostic_report(state: &AppState) -> String {
    let mut out = String::new();
    out.push_str(&format!("OxenDock v{}\n", env!("CARGO_PKG_VERSION")));
    out.push_str(&format!(
        "OS: {} ({})\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    out.push_str(&format!(
        "Docker Engine Status: {}\n",
        state.engine_status.label()
    ));
    if let Some(m) = &state.engine_metadata {
        out.push_str(&format!(
            "Engine Version: {} (API {})\n",
            m.version, m.api_version
        ));
        out.push_str(&format!("Engine Endpoint: {}\n", m.endpoint));
        out.push_str(&format!("Engine OS/Arch: {} / {}\n", m.os, m.architecture));
        out.push_str(&format!("Ping Latency: {} ms\n", m.latency_ms));
    }
    out.push_str(&format!("Daemon Status: {}\n", state.daemon_status.label()));
    out.push_str(&format!(
        "Compose CLI: {}\n",
        if state.compose_env.available {
            &state.compose_env.version
        } else {
            "not detected"
        }
    ));
    let (store_name, store_available) = credential_store_status();
    out.push_str(&format!(
        "Credential Store: {store_name} ({})\n",
        if store_available {
            "available"
        } else {
            "unavailable"
        }
    ));
    out.push_str(&format!(
        "Inventory: {} containers, {} images, {} volumes, {} networks\n",
        state.containers.len(),
        state.images.len(),
        state.volumes.len(),
        state.networks.len()
    ));
    if !state.recent_errors.is_empty() {
        out.push_str("\nRecent Errors:\n");
        for e in &state.recent_errors {
            out.push_str(&format!(
                "- [{}] {}: {}\n",
                e.title, e.what_happened, e.raw_detail
            ));
        }
    }
    out
}
