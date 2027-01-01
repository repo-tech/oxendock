// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Adaptive, overlap-free top navigation bar with Command Palette trigger.

use crate::daemon::DaemonStatus;
use crate::runtime::events::Command;
use crate::state::app_state::{AppState, EngineStatus, NotificationLevel, Page};
use crate::system::disk::format_bytes;
use crate::ui::components::status_badge;
use crate::ui::theme;
use tokio::sync::mpsc::Sender;

pub fn render_topbar(ui: &mut egui::Ui, state: &mut AppState, command_tx: &Sender<Command>) {
    let available_w = ui.available_width();
    let show_host_metrics = available_w >= 960.0;
    let show_daemon_badge = available_w >= 720.0;

    egui::Frame::none()
        .fill(theme::surface_color())
        .stroke(egui::Stroke::new(1.0_f32, theme::border_color()))
        .inner_margin(egui::Margin::symmetric(14.0, 7.0))
        .show(ui, |ui| {
            ui.set_min_height(32.0);
            ui.horizontal_centered(|ui| {
                if state.sidebar_collapsed {
                    ui.label(
                        egui::RichText::new("OXENDOCK")
                            .strong()
                            .size(13.0)
                            .color(theme::text_color()),
                    );
                    ui.label(egui::RichText::new("/").color(theme::muted_fg()));
                }
                ui.label(
                    egui::RichText::new(state.page.title())
                        .strong()
                        .size(13.5)
                        .color(theme::text_color()),
                );

                ui.add_space(10.0);
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Search / Command Palette   Ctrl+K")
                                .size(11.5)
                                .color(theme::muted_fg()),
                        )
                        .fill(theme::panel_color())
                        .stroke(egui::Stroke::new(1.0_f32, theme::border_color()))
                        .min_size(egui::vec2(220.0, 24.0)),
                    )
                    .on_hover_text("Open Command Palette (Ctrl+K)")
                    .clicked()
                {
                    state.command_palette_open = true;
                    state.command_palette_query.clear();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;

                    if ui
                        .small_button("Settings")
                        .on_hover_text("Open Settings (Ctrl+,)")
                        .clicked()
                    {
                        state.set_page(Page::Settings);
                    }

                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("Refresh")
                                    .size(11.5)
                                    .color(theme::text_color()),
                            )
                            .fill(theme::accent_color().gamma_multiply(0.22))
                            .stroke(egui::Stroke::new(
                                1.0_f32,
                                theme::accent_color().gamma_multiply(0.45),
                            )),
                        )
                        .on_hover_text("Synchronize engine, daemon, and host metrics (Ctrl+R)")
                        .clicked()
                    {
                        state.set_system_refreshing(true);
                        let _ = command_tx.try_send(Command::RefreshSystemInformation);
                        let _ = command_tx.try_send(Command::RefreshDaemon);
                        let _ = command_tx.try_send(Command::ConnectDocker);
                    }

                    let bell_label = if state.unread_notifications > 0 {
                        format!("Alerts ({})", state.unread_notifications)
                    } else {
                        "Alerts".into()
                    };
                    let bell_color = if state.unread_notifications > 0 {
                        theme::warn_color()
                    } else {
                        theme::muted_fg()
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(bell_label).size(11.5).color(bell_color),
                            )
                            .fill(egui::Color32::TRANSPARENT)
                            .stroke(egui::Stroke::new(1.0_f32, theme::border_color())),
                        )
                        .on_hover_text("View recent notifications")
                        .clicked()
                    {
                        state.notifications_open = !state.notifications_open;
                        if state.notifications_open {
                            state.unread_notifications = 0;
                        }
                    }

                    if state.system_refreshing {
                        status_badge(ui, "SYNCING", theme::info_color());
                    }

                    if show_host_metrics && state.host_metrics.available {
                        ui.separator();
                        let cpu = state.host_metrics.cpu_usage_percent;
                        let mem_pct = state.host_metrics.memory_usage_percent();
                        let disk_text = if state.disk_info.available {
                            format!(" · Disk {} free", format_bytes(state.disk_info.free_bytes))
                        } else {
                            String::new()
                        };
                        ui.label(
                            egui::RichText::new(format!(
                                "Host CPU {cpu:.0}% · RAM {mem_pct:.0}%{disk_text}"
                            ))
                            .size(11.0)
                            .monospace()
                            .color(theme::muted_fg()),
                        );
                    }

                    if show_daemon_badge {
                        ui.separator();
                        let (d_color, d_label) = match &state.daemon_status {
                            DaemonStatus::Connected => (theme::ok_color(), "DAEMON UP"),
                            DaemonStatus::Connecting => (theme::warn_color(), "DAEMON ..."),
                            DaemonStatus::Disconnected => (theme::muted_fg(), "DAEMON OFF"),
                            DaemonStatus::Error(_) => (theme::error_color(), "DAEMON ERR"),
                        };
                        status_badge(ui, d_label, d_color);
                    }

                    let (e_color, e_label) = match &state.engine_status {
                        EngineStatus::Connected => (theme::ok_color(), "ENGINE UP"),
                        EngineStatus::Connecting => (theme::warn_color(), "ENGINE ..."),
                        EngineStatus::Recovering => (theme::warn_color(), "RECOVERING"),
                        EngineStatus::Degraded => (theme::warn_color(), "DEGRADED"),
                        EngineStatus::Unavailable => (theme::error_color(), "UNAVAILABLE"),
                        EngineStatus::Disconnected(_) => (theme::error_color(), "ENGINE OFF"),
                        EngineStatus::NotConfigured => (theme::muted_fg(), "ENGINE INIT"),
                    };
                    status_badge(ui, e_label, e_color);
                });
            });
        });
}

pub fn render_notifications_window(ctx: &egui::Context, state: &mut AppState) {
    if !state.notifications_open {
        return;
    }
    let mut open = state.notifications_open;
    egui::Window::new("Notifications")
        .open(&mut open)
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-14.0, 56.0))
        .resizable(false)
        .collapsible(false)
        .default_width(340.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("{} recent", state.notifications.len()))
                        .small()
                        .color(theme::muted_fg()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !state.notifications.is_empty() && ui.small_button("Clear all").clicked() {
                        state.notifications.clear();
                    }
                });
            });
            ui.separator();
            if state.notifications.is_empty() {
                ui.label(
                    egui::RichText::new("No notifications yet.")
                        .small()
                        .color(theme::muted_fg()),
                );
            } else {
                egui::ScrollArea::vertical()
                    .max_height(280.0)
                    .show(ui, |ui| {
                        for item in &state.notifications {
                            let color = match item.level {
                                NotificationLevel::Info => theme::info_color(),
                                NotificationLevel::Success => theme::ok_color(),
                                NotificationLevel::Warning => theme::warn_color(),
                                NotificationLevel::Error => theme::error_color(),
                            };
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(&item.title)
                                        .small()
                                        .strong()
                                        .color(color),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            egui::RichText::new(&item.timestamp)
                                                .size(10.0)
                                                .monospace()
                                                .color(theme::muted_fg()),
                                        );
                                    },
                                );
                            });
                            ui.label(
                                egui::RichText::new(&item.message)
                                    .small()
                                    .color(theme::text_color()),
                            );
                            ui.separator();
                        }
                    });
            }
        });
    state.notifications_open = open;
}
