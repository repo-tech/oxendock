//! Compact top navigation and live status bar.

use crate::runtime::events::Command;
use crate::state::app_state::{AppState, EngineStatus};
use crate::system::disk::format_bytes;
use crate::ui::components::status_badge;
use crate::ui::theme;
use tokio::sync::mpsc;

pub fn render_topbar(
    ui: &mut egui::Ui,
    state: &AppState,
    command_tx: &mpsc::UnboundedSender<Command>,
) {
    egui::Frame::none()
        .fill(theme::surface_color())
        .stroke(egui::Stroke::new(1.0_f32, theme::border_color()))
        .inner_margin(egui::Margin::symmetric(16.0, 9.0))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("OXENDOCK")
                            .strong()
                            .size(16.0)
                            .color(theme::text_color()),
                    );
                    ui.label(
                        egui::RichText::new("Native container workspace")
                            .small()
                            .color(theme::muted_fg()),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_sized(
                            [72.0, 32.0],
                            egui::Button::new("Refresh")
                                .fill(theme::accent_color().gamma_multiply(0.22)),
                        )
                        .clicked()
                    {
                        let _ = command_tx.send(Command::ConnectDocker);
                        let _ = command_tx.send(Command::RefreshDaemon);
                        let _ = command_tx.send(Command::RefreshSystemInformation);
                        let _ = command_tx.send(Command::ListContainers);
                        let _ = command_tx.send(Command::ListImages);
                        let _ = command_tx.send(Command::ListNetworks);
                    }
                    ui.separator();
                    if state.system_refreshing {
                        ui.spinner();
                    } else {
                        status_badge(ui, "SYNCED", theme::ok_color());
                    }

                    ui.separator();

                    if state.disk_info.available {
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} free",
                                    format_bytes(state.disk_info.free_bytes)
                                ))
                                .small()
                                .strong()
                                .color(theme::text_color()),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "{:.1}% used",
                                    state.disk_info.usage_percent()
                                ))
                                .small()
                                .color(theme::muted_fg()),
                            );
                        });
                    }

                    ui.separator();

                    let (engine_color, engine_label) = engine_status_row(&state.engine_status);
                    status_badge(ui, engine_label, engine_color);
                });
            });
        });
}

fn engine_status_row(status: &EngineStatus) -> (egui::Color32, &'static str) {
    match status {
        EngineStatus::Connected => (theme::ok_color(), "ENGINE CONNECTED"),
        EngineStatus::Connecting => (theme::warn_color(), "ENGINE CONNECTING"),
        EngineStatus::Degraded => (theme::warn_color(), "ENGINE DEGRADED"),
        EngineStatus::Disconnected(_) => (theme::error_color(), "ENGINE OFFLINE"),
        EngineStatus::NotConfigured => (theme::muted_fg(), "ENGINE READY"),
    }
}
