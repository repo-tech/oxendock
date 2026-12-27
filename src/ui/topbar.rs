//! Top information bar.
//!
//! Shows OxenDock identity, engine connection status, and real host disk
//! information. All disk figures come from sysinfo; nothing is hardcoded.

use crate::state::app_state::AppState;
use crate::system::disk::format_bytes;
use crate::ui::theme;

pub fn render_topbar(ui: &mut egui::Ui, state: &AppState) {
    ui.columns(4, |columns| {
        // Column 0: identity.
        columns[0].vertical_centered(|ui| {
            ui.heading(egui::RichText::new("OXENDOCK").strong());
            ui.label(
                egui::RichText::new("Native Power. Minimal Footprint.")
                    .small()
                    .color(theme::muted_fg()),
            );
        });

        // Column 1: engine status.
        columns[1].vertical_centered(|ui| {
            ui.label(
                egui::RichText::new("Engine")
                    .small()
                    .color(theme::muted_fg()),
            );
            let (color, label) = engine_status_row(&state.engine_status);
            ui.label(egui::RichText::new(label).strong().color(color));
            let daemon_color = match &state.daemon_status {
                crate::daemon::DaemonStatus::Connected => theme::ok_color(),
                crate::daemon::DaemonStatus::Connecting => theme::warn_color(),
                crate::daemon::DaemonStatus::Disconnected => theme::muted_fg(),
                crate::daemon::DaemonStatus::Error(_) => theme::error_color(),
            };
            ui.label(
                egui::RichText::new(state.daemon_status.label())
                    .small()
                    .color(daemon_color),
            );
        });

        // Column 2: disk usage.
        columns[2].vertical_centered(|ui| {
            ui.label(
                egui::RichText::new("Disk usage")
                    .small()
                    .color(theme::muted_fg()),
            );
            if state.disk_info.available {
                ui.label(
                    egui::RichText::new(format!(
                        "{} / {}",
                        format_bytes(state.disk_info.used_bytes),
                        format_bytes(state.disk_info.total_bytes)
                    ))
                    .strong(),
                );
                ui.label(
                    egui::RichText::new(format!("{:.1}%", state.disk_info.usage_percent())).small(),
                );
            } else {
                ui.label(egui::RichText::new("unavailable").color(theme::muted_fg()));
            }
        });

        // Column 3: refresh status.
        columns[3].vertical_centered(|ui| {
            ui.label(
                egui::RichText::new("Refresh")
                    .small()
                    .color(theme::muted_fg()),
            );
            if state.system_refreshing {
                ui.label(egui::RichText::new("refreshing…").color(theme::warn_color()));
            } else {
                ui.label(egui::RichText::new("idle").color(theme::muted_fg()));
            }
        });
    });
}

fn engine_status_row(status: &crate::state::app_state::EngineStatus) -> (egui::Color32, String) {
    match status {
        crate::state::app_state::EngineStatus::NotConfigured => {
            (theme::warn_color(), status.label().to_string())
        }
        crate::state::app_state::EngineStatus::Connecting => {
            (theme::warn_color(), status.label().to_string())
        }
        crate::state::app_state::EngineStatus::Connected => {
            (theme::ok_color(), status.label().to_string())
        }
        crate::state::app_state::EngineStatus::Degraded => {
            (theme::warn_color(), status.label().to_string())
        }
        crate::state::app_state::EngineStatus::Disconnected(_) => {
            (theme::error_color(), status.label().to_string())
        }
    }
}
