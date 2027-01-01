// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Application settings and product configuration.

use crate::constants;
use crate::runtime::events::Command;
use crate::state::app_state::AppState;
use crate::state::settings::Theme;
use crate::ui::components::{kv_row, page_header, surface};
use tokio::sync::mpsc::Sender;

pub fn render_settings(ui: &mut egui::Ui, state: &mut AppState, command_tx: &Sender<Command>) {
    page_header(
        ui,
        "Settings",
        "Appearance, Docker Engine endpoint, polling intervals, and runtime preferences",
    );

    ui.columns(2, |cols| {
        surface(&mut cols[0], |ui| {
            ui.label(egui::RichText::new("Appearance").strong().size(14.5));
            ui.add_space(6.0);
            let prev = state.settings.theme;
            egui::ComboBox::from_id_salt("appearance-theme")
                .selected_text(state.settings.theme.as_str())
                .show_ui(ui, |ui| {
                    for t in [
                        Theme::Dark,
                        Theme::Aubergine,
                        Theme::Ocean,
                        Theme::Light,
                        Theme::System,
                    ] {
                        ui.selectable_value(&mut state.settings.theme, t, t.as_str());
                    }
                });
            if state.settings.theme != prev {
                let _ = state.settings.save();
            }
            ui.add_space(6.0);
            if ui.small_button("Reopen Welcome / Theme Setup").clicked() {
                state.settings.onboarding_completed = false;
            }
            ui.add_space(8.0);
            let mut collapsed = state.sidebar_collapsed;
            if ui
                .checkbox(&mut collapsed, "Start with compact sidebar")
                .changed()
            {
                state.sidebar_collapsed = collapsed;
                state.settings.sidebar_collapsed = collapsed;
                let _ = state.settings.save();
            }
        });

        surface(&mut cols[1], |ui| {
            ui.label(
                egui::RichText::new("Polling & Recovery")
                    .strong()
                    .size(14.5),
            );
            ui.add_space(6.0);
            let mut interval = state.settings.system_refresh_ms;
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Dashboard refresh:").small());
                ui.add(
                    egui::DragValue::new(&mut interval)
                        .speed(500.0)
                        .range(1_000..=60_000)
                        .suffix(" ms"),
                );
            });
            if interval != state.settings.system_refresh_ms {
                state.settings.system_refresh_ms = interval;
                let _ = state.settings.save();
            }
            ui.add_space(6.0);
            if ui
                .checkbox(
                    &mut state.settings.auto_reconnect,
                    "Automatically reconnect with exponential backoff when offline",
                )
                .changed()
            {
                let _ = state.settings.save();
            }
        });
    });

    ui.add_space(10.0);

    surface(ui, |ui| {
        ui.label(
            egui::RichText::new("Docker Engine Endpoint & Shell")
                .strong()
                .size(14.5),
        );
        ui.add_space(6.0);
        egui::Grid::new("settings-engine-grid")
            .num_columns(2)
            .spacing([14.0, 8.0])
            .show(ui, |ui| {
                ui.label(egui::RichText::new("Custom Endpoint").small());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.settings.docker_endpoint)
                            .desired_width(320.0)
                            .hint_text(
                                "Leave empty for auto-discovery (npipe://, unix://, tcp://)",
                            ),
                    );
                    if ui.small_button("Apply & Connect").clicked() {
                        let _ = state.settings.save();
                        let _ = command_tx.try_send(Command::ConnectDocker);
                    }
                    if !state.settings.docker_endpoint.is_empty()
                        && ui.small_button("Reset").clicked()
                    {
                        state.settings.docker_endpoint.clear();
                        let _ = state.settings.save();
                        let _ = command_tx.try_send(Command::ConnectDocker);
                    }
                });
                ui.end_row();

                ui.label(egui::RichText::new("Default Terminal Shell").small());
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut state.settings.default_shell)
                                .desired_width(220.0)
                                .hint_text("auto (/bin/sh, /bin/bash, cmd.exe)"),
                        )
                        .changed()
                    {
                        let _ = state.settings.save();
                    }
                });
                ui.end_row();
            });
    });

    ui.add_space(10.0);

    surface(ui, |ui| {
        ui.label(egui::RichText::new("About OxenDock").strong().size(14.5));
        ui.add_space(6.0);
        egui::Grid::new("about-oxendock")
            .num_columns(2)
            .spacing([16.0, 4.0])
            .show(ui, |ui| {
                kv_row(ui, "Application", constants::APP_NAME);
                kv_row(ui, "Version", constants::APP_VERSION);
                kv_row(ui, "License", "MIT");
                kv_row(
                    ui,
                    "Platform",
                    &format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH),
                );
                kv_row(
                    ui,
                    "Settings File",
                    &crate::state::settings::Settings::path()
                        .display()
                        .to_string(),
                );
            });
    });
}
