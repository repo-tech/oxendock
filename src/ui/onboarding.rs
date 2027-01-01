// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! First-run Welcome & Setup Onboarding screen.
//!
//! Lets new users pick a visual theme with live color previews, verify Docker
//! Engine / daemon readiness, configure optional defaults, and enter OxenDock.

use crate::daemon::DaemonStatus;
use crate::runtime::events::Command;
use crate::state::app_state::{AppState, EngineStatus};
use crate::state::settings::Theme;
use crate::ui::components::status_badge;
use crate::ui::theme;
use tokio::sync::mpsc::Sender;

pub fn render_onboarding(ui: &mut egui::Ui, state: &mut AppState, command_tx: &Sender<Command>) {
    let available = ui.available_size();
    egui::ScrollArea::vertical()
        .id_salt("onboarding-scroll")
        .show(ui, |ui| {
            ui.add_space((available.y * 0.06).clamp(16.0, 56.0));
            ui.vertical_centered(|ui| {
                egui::Frame::none()
                    .fill(theme::surface_color())
                    .stroke(egui::Stroke::new(1.0_f32, theme::border_color()))
                    .rounding(egui::Rounding::same(theme::RADIUS_LG))
                    .inner_margin(egui::Margin::symmetric(34.0, 28.0))
                    .show(ui, |ui| {
                        ui.set_max_width(720.0);

                        // Brand Header
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new("Welcome to OxenDock")
                                    .strong()
                                    .size(28.0)
                                    .color(theme::text_color()),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(
                                    "A fast, lightweight, native Rust workspace for Docker containers, Compose stacks, and AI-assisted workflows.",
                                )
                                .size(13.5)
                                .color(theme::muted_fg()),
                            );
                        });

                        ui.add_space(18.0);
                        ui.separator();
                        ui.add_space(16.0);

                        // Step 1: Theme Picker with Live Preview Cards
                        ui.label(
                            egui::RichText::new("1. Choose your workspace theme")
                                .strong()
                                .size(14.5)
                                .color(theme::text_color()),
                        );
                        ui.label(
                            egui::RichText::new(
                                "Click any theme below to preview it live. You can change it anytime in Settings.",
                            )
                            .small()
                            .color(theme::muted_fg()),
                        );
                        ui.add_space(10.0);

                        ui.columns(2, |cols| {
                            for (idx, t) in Theme::selectable().iter().enumerate() {
                                let col = &mut cols[idx % 2];
                                render_theme_card(col, state, *t);
                                col.add_space(8.0);
                            }
                        });

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(14.0);

                        // Step 2: Live Environment Readiness Check
                        ui.label(
                            egui::RichText::new("2. Environment readiness")
                                .strong()
                                .size(14.5)
                                .color(theme::text_color()),
                        );
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            let (ec, el) = match &state.engine_status {
                                EngineStatus::Connected => (theme::ok_color(), "DOCKER CONNECTED"),
                                EngineStatus::Connecting => (theme::warn_color(), "DOCKER CHECKING"),
                                _ => (theme::warn_color(), "DOCKER OFFLINE"),
                            };
                            status_badge(ui, el, ec);

                            let (dc, dl) = match &state.daemon_status {
                                DaemonStatus::Connected => (theme::ok_color(), "DAEMON READY"),
                                _ => (theme::muted_fg(), "DAEMON OPTIONAL"),
                            };
                            status_badge(ui, dl, dc);

                            if ui.small_button("Re-check").clicked() {
                                let _ = command_tx.try_send(Command::ConnectDocker);
                                let _ = command_tx.try_send(Command::RefreshDaemon);
                            }
                        });

                        ui.add_space(10.0);
                        let mut compact = state.settings.sidebar_collapsed;
                        if ui
                            .checkbox(
                                &mut compact,
                                "Start with compact icon-only sidebar (more screen space)",
                            )
                            .changed()
                        {
                            state.settings.sidebar_collapsed = compact;
                            state.sidebar_collapsed = compact;
                        }

                        ui.add_space(18.0);

                        // Action Buttons
                        ui.horizontal(|ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new("Launch OxenDock")
                                                    .strong()
                                                    .size(13.5)
                                                    .color(egui::Color32::WHITE),
                                            )
                                            .fill(theme::accent_color())
                                            .min_size(egui::vec2(160.0, 36.0)),
                                        )
                                        .clicked()
                                    {
                                        state.settings.onboarding_completed = true;
                                        let _ = state.settings.save();
                                    }
                                    if ui.button("Skip for now").clicked() {
                                        state.settings.onboarding_completed = true;
                                        let _ = state.settings.save();
                                    }
                                },
                            );
                        });
                    });
            });
            ui.add_space(24.0);
        });
}

/// Interactive mini-preview card for selecting a theme with live swatch bars.
pub fn render_theme_card(ui: &mut egui::Ui, state: &mut AppState, candidate: Theme) {
    let selected = state.settings.theme == candidate;
    let p = theme::palette_for(candidate);
    let border = if selected {
        egui::Stroke::new(2.0_f32, p.accent)
    } else {
        egui::Stroke::new(1.0_f32, theme::border_color())
    };

    let frame = egui::Frame::none()
        .fill(p.surface)
        .stroke(border)
        .rounding(egui::Rounding::same(theme::RADIUS_MD))
        .inner_margin(egui::Margin::same(10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Mini UI preview swatch: sidebar strip + window + accent pill
            let (preview_rect, _) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 34.0), egui::Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(preview_rect, 4.0, p.window_fill);
            let sidebar = egui::Rect::from_min_size(
                preview_rect.min,
                egui::vec2(preview_rect.width() * 0.24, preview_rect.height()),
            );
            painter.rect_filled(sidebar, 4.0, p.panel_fill);
            let pill = egui::Rect::from_min_size(
                preview_rect.min + egui::vec2(preview_rect.width() * 0.30, 8.0),
                egui::vec2(48.0, 10.0),
            );
            painter.rect_filled(pill, 3.0, p.accent);
            let bar = egui::Rect::from_min_size(
                preview_rect.min + egui::vec2(preview_rect.width() * 0.30, 22.0),
                egui::vec2(preview_rect.width() * 0.52, 5.0),
            );
            painter.rect_filled(bar, 2.0, p.border);
            painter.circle_filled(
                preview_rect.right_top() + egui::vec2(-10.0, 10.0),
                3.5,
                p.ok,
            );

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(candidate.as_str())
                        .strong()
                        .small()
                        .color(p.text),
                );
                if selected {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new("ACTIVE")
                                .size(9.5)
                                .strong()
                                .color(p.accent),
                        );
                    });
                }
            });
            ui.label(
                egui::RichText::new(candidate.description())
                    .size(10.5)
                    .color(p.muted),
            );
        });

    let resp = ui.interact(
        frame.response.rect,
        ui.id().with(candidate.as_str()),
        egui::Sense::click(),
    );
    if resp.clicked() {
        state.settings.theme = candidate;
        let _ = state.settings.save();
    }
}
