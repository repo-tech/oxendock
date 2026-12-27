//! Dashboard page.
//!
//! Shows aggregate cards with honest state when no container engine is
//! configured, plus a getting-started section.

use crate::runtime::events::Command;
use crate::state::app_state::{AppState, EngineStatus};
use crate::system::disk::format_bytes;
use crate::ui::theme;
use tokio::sync::mpsc;

pub fn render_dashboard(
    ui: &mut egui::Ui,
    state: &AppState,
    command_tx: &mpsc::UnboundedSender<Command>,
) {
    ui.heading("Dashboard");
    ui.add_space(8.0);

    egui::Grid::new("dashboard-grid")
        .num_columns(3)
        .spacing([16.0, 16.0])
        .show(ui, |ui| {
            metric_card(
                ui,
                "Containers",
                &state.containers.len().to_string(),
                if state.containers.is_empty() {
                    "reported by Docker"
                } else {
                    "total containers"
                },
                theme::accent_color(),
            );
            let running = state
                .containers
                .iter()
                .filter(|c| c.state == Some(bollard::models::ContainerSummaryStateEnum::RUNNING))
                .count();
            let stopped = state.containers.len().saturating_sub(running);
            metric_card(
                ui,
                "Running",
                &running.to_string(),
                "Docker reported",
                theme::ok_color(),
            );
            metric_card(
                ui,
                "Stopped",
                &stopped.to_string(),
                "Docker reported",
                theme::muted_fg(),
            );

            metric_card(
                ui,
                "Local Images",
                &state.images.len().to_string(),
                "local Docker images",
                theme::accent_color(),
            );
            metric_card(
                ui,
                "Storage",
                &storage_label(state),
                "host disk usage",
                theme::accent_color(),
            );
            metric_card(
                ui,
                "Engine",
                &engine_label(state),
                engine_hint(state),
                engine_color(state),
            );
            let daemon_label = match &state.daemon_status {
                crate::daemon::DaemonStatus::Connected => "Connected",
                crate::daemon::DaemonStatus::Connecting => "Connecting",
                crate::daemon::DaemonStatus::Disconnected => "Stopped",
                crate::daemon::DaemonStatus::Error(_) => "Unavailable",
            };
            metric_card(
                ui,
                "OxenDock Daemon",
                daemon_label,
                daemon_subtitle(state),
                daemon_color(state),
            );
        });

    ui.add_space(16.0);
    separator(ui);

    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Docker Engine").strong());
        if ui.button("Start Docker Desktop").clicked() {
            let _ = command_tx.send(Command::StartDockerDesktop);
        }
        if ui.button("Install Docker Desktop").clicked() {
            let _ = command_tx.send(Command::InstallDockerDesktop);
        }
        if ui.button("Retry connection").clicked() {
            let _ = command_tx.send(Command::ConnectDocker);
            let _ = command_tx.send(Command::ListContainers);
            let _ = command_tx.send(Command::ListImages);
            let _ = command_tx.send(Command::ListNetworks);
        }
    });

    if let crate::state::app_state::EngineStatus::Disconnected(reason) = &state.engine_status {
        ui.colored_label(theme::error_color(), format!("Docker Engine: {reason}"));
    }

    ui.add_space(12.0);
    separator(ui);

    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Daemon").strong());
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
    if let Some(info) = &state.daemon_info {
        ui.label(
            egui::RichText::new(format!(
                "{} {} · {}",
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
    }

    ui.add_space(16.0);
    separator(ui);

    ui.add_space(8.0);
    ui.heading("Getting started");
    ui.add_space(4.0);
    ui.label(
        "OxenDock is a lightweight native desktop container manager. Docker status, \
         containers, images, networks, and host disk information are loaded at runtime.",
    );
    ui.add_space(8.0);
    ui.label("Next steps:");
    ui.label("1. Install Docker Engine or Podman on this machine.");
    ui.label("2. Ensure the engine API endpoint is reachable.");
    ui.label("3. Return here — engine status and container counts will appear automatically.");

    if !matches!(state.engine_status, EngineStatus::NotConfigured) {
        ui.add_space(8.0);
        ui.label(format!(
            "Current engine status: {}",
            state.engine_status.label()
        ));
    }
}

fn metric_card(ui: &mut egui::Ui, title: &str, value: &str, subtitle: &str, accent: egui::Color32) {
    egui::Frame::none()
        .fill(egui::Color32::from_rgb(33, 36, 42))
        .inner_margin(14.0)
        .rounding(8.0)
        .stroke(egui::Stroke::new(
            1.0_f32,
            egui::Color32::from_rgb(55, 60, 68),
        ))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(title).small().color(theme::muted_fg()));
            ui.add_space(4.0);
            ui.label(egui::RichText::new(value).strong().size(22.0).color(accent));
            ui.label(
                egui::RichText::new(subtitle)
                    .small()
                    .color(theme::muted_fg()),
            );
        });
    ui.end_row();
}

fn storage_label(state: &AppState) -> String {
    if state.disk_info.available {
        format!(
            "{} free of {}",
            format_bytes(state.disk_info.free_bytes),
            format_bytes(state.disk_info.total_bytes)
        )
    } else {
        "unavailable".into()
    }
}

fn engine_label(state: &AppState) -> String {
    state.engine_status.label().to_string()
}

fn engine_hint(state: &AppState) -> &'static str {
    match state.engine_status {
        EngineStatus::NotConfigured => "no engine configured",
        EngineStatus::Connected => "reachable",
        _ => "check connection",
    }
}

fn engine_color(state: &AppState) -> egui::Color32 {
    match state.engine_status {
        EngineStatus::Connected => theme::ok_color(),
        EngineStatus::NotConfigured | EngineStatus::Connecting => theme::warn_color(),
        EngineStatus::Degraded | EngineStatus::Disconnected(_) => theme::error_color(),
    }
}

fn daemon_subtitle(state: &AppState) -> &'static str {
    match &state.daemon_status {
        crate::daemon::DaemonStatus::Connected => "IPC health verified",
        crate::daemon::DaemonStatus::Connecting => "polling daemon",
        crate::daemon::DaemonStatus::Disconnected => "not currently reachable",
        crate::daemon::DaemonStatus::Error(_) => "check daemon logs",
    }
}

fn daemon_color(state: &AppState) -> egui::Color32 {
    match &state.daemon_status {
        crate::daemon::DaemonStatus::Connected => theme::ok_color(),
        crate::daemon::DaemonStatus::Connecting => theme::warn_color(),
        crate::daemon::DaemonStatus::Disconnected => theme::muted_fg(),
        crate::daemon::DaemonStatus::Error(_) => theme::error_color(),
    }
}

fn separator(ui: &mut egui::Ui) {
    ui.separator();
}
