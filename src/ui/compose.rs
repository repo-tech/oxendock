// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Docker Compose project discovery and lifecycle management page.

use crate::docker::compose::ComposeAction;
use crate::runtime::events::Command;
use crate::state::app_state::{AppState, ConfirmAction};
use crate::ui::components::{
    empty_state, loading_state, page_header_with_actions, status_badge, surface,
};
use crate::ui::theme;
use tokio::sync::mpsc::Sender;

pub fn render_compose(ui: &mut egui::Ui, state: &mut AppState, command_tx: &Sender<Command>) {
    page_header_with_actions(
        ui,
        "Compose",
        "Discover and control multi-container Docker Compose stacks",
        |ui| {
            if ui.button("Refresh").clicked() {
                state.compose_loading = true;
                let _ = command_tx.try_send(Command::DetectCompose);
                let _ = command_tx.try_send(Command::ListComposeProjects);
            }
            if state.compose_env.available {
                status_badge(ui, "COMPOSE READY", theme::ok_color());
            } else {
                status_badge(ui, "CLI UNAVAILABLE", theme::warn_color());
            }
        },
    );

    // Environment & YAML Runner Card
    surface(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Detected CLI:").small().strong());
            if state.compose_env.available {
                ui.label(
                    egui::RichText::new(format!(
                        "{} {}",
                        state.compose_env.program, state.compose_env.version
                    ))
                    .small()
                    .monospace()
                    .color(theme::text_color()),
                );
            } else {
                ui.label(
                    egui::RichText::new(&state.compose_env.note)
                        .small()
                        .color(theme::warn_color()),
                );
            }
        });
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(
                "Launch or Validate Compose Stack (browse or drag & drop a .yml/.yaml file)",
            )
            .small()
            .strong(),
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button("Browse YAML...").clicked() {
                let _ = command_tx.try_send(Command::PickComposeFile);
            }
            if !state.settings.recent_compose_files.is_empty() {
                egui::ComboBox::from_id_salt("compose-recent-files")
                    .selected_text("Recent files")
                    .show_ui(ui, |ui| {
                        for recent in state.settings.recent_compose_files.clone() {
                            if ui.selectable_label(false, &recent).clicked() {
                                state.compose_file_path = recent.clone();
                                state.compose_preview =
                                    std::fs::read_to_string(&recent).unwrap_or_default();
                            }
                        }
                    });
            }
            ui.add(
                egui::TextEdit::singleline(&mut state.compose_file_path)
                    .desired_width(280.0)
                    .hint_text("Select or drop docker-compose.yml"),
            );
            if !state.compose_file_path.trim().is_empty() && ui.small_button("Reveal").clicked() {
                let _ = crate::system::dialogs::reveal_in_file_manager(std::path::Path::new(
                    state.compose_file_path.trim(),
                ));
            }
            ui.add(
                egui::TextEdit::singleline(&mut state.compose_project_name)
                    .desired_width(130.0)
                    .hint_text("Project name (opt)"),
            );
            let file_ok = !state.compose_file_path.trim().is_empty() && state.compose_env.available;
            for action in [
                ComposeAction::Validate,
                ComposeAction::Up,
                ComposeAction::Pull,
                ComposeAction::Rebuild,
            ] {
                if ui
                    .add_enabled(file_ok, egui::Button::new(action.label()))
                    .clicked()
                {
                    let file_str = state.compose_file_path.trim().to_string();
                    state.settings.push_recent_compose(&file_str);
                    let _ = command_tx.try_send(Command::RunComposeAction {
                        project: (!state.compose_project_name.trim().is_empty())
                            .then(|| state.compose_project_name.trim().to_string()),
                        file: Some(file_str),
                        action,
                    });
                }
            }
        });
        if !state.compose_preview.is_empty() {
            ui.add_space(6.0);
            ui.collapsing("Configuration Preview", |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("compose-yaml-preview")
                    .max_height(160.0)
                    .show(ui, |ui| {
                        let preview_text: String =
                            state.compose_preview.chars().take(4000).collect();
                        ui.label(
                            egui::RichText::new(preview_text)
                                .monospace()
                                .size(11.0)
                                .color(theme::muted_fg()),
                        );
                    });
            });
        }
    });

    ui.add_space(8.0);

    if state.compose_loading {
        loading_state(ui, "Discovering Compose projects...");
        ui.add_space(8.0);
    }

    if state.compose_projects.is_empty() {
        let mut clicked = false;
        empty_state(
            ui,
            "No Compose projects found",
            "Start a Compose stack via the YAML runner above or refresh discovery.",
            Some("Refresh"),
            &mut clicked,
        );
        if clicked {
            state.compose_loading = true;
            let _ = command_tx.try_send(Command::ListComposeProjects);
        }
    } else {
        for project in state.compose_projects.clone() {
            surface(ui, |ui| {
                let first_file = project.config_files.first().cloned();
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(&project.name)
                            .strong()
                            .size(14.5)
                            .color(theme::text_color()),
                    );
                    let status_color = if project.status.to_lowercase().contains("running") {
                        theme::ok_color()
                    } else if project.status.to_lowercase().contains("partial") {
                        theme::warn_color()
                    } else {
                        theme::muted_fg()
                    };
                    status_badge(ui, &project.status, status_color);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let enabled = state.compose_env.available;
                        if ui.add_enabled(enabled, egui::Button::new("Down")).clicked() {
                            state.confirm_action = Some(ConfirmAction::ComposeDown {
                                project: project.name.clone(),
                                file: first_file.clone(),
                            });
                        }
                        for action in [
                            ComposeAction::Logs,
                            ComposeAction::Pull,
                            ComposeAction::Rebuild,
                            ComposeAction::Restart,
                            ComposeAction::Stop,
                            ComposeAction::Start,
                        ] {
                            if ui
                                .add_enabled(enabled, egui::Button::new(action.label()))
                                .clicked()
                            {
                                let _ = command_tx.try_send(Command::RunComposeAction {
                                    project: Some(project.name.clone()),
                                    file: first_file.clone(),
                                    action,
                                });
                            }
                        }
                    });
                });

                if !project.config_files.is_empty() {
                    ui.label(
                        egui::RichText::new(project.config_files.join(", "))
                            .size(11.0)
                            .monospace()
                            .color(theme::muted_fg()),
                    );
                }

                if !project.services.is_empty() {
                    ui.add_space(6.0);
                    egui::Grid::new(format!("compose-services-{}", project.name))
                        .num_columns(4)
                        .striped(true)
                        .spacing([14.0, 4.0])
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("Service").small().strong());
                            ui.label(egui::RichText::new("Image").small().strong());
                            ui.label(egui::RichText::new("State").small().strong());
                            ui.label(egui::RichText::new("Status").small().strong());
                            ui.end_row();
                            for svc in &project.services {
                                ui.label(egui::RichText::new(&svc.name).small().strong());
                                ui.label(egui::RichText::new(&svc.image).small().monospace());
                                ui.label(egui::RichText::new(&svc.state).small());
                                ui.label(
                                    egui::RichText::new(&svc.status)
                                        .small()
                                        .color(theme::muted_fg()),
                                );
                                ui.end_row();
                            }
                        });
                }
            });
            ui.add_space(8.0);
        }
    }

    if !state.compose_output.is_empty() {
        surface(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Compose Output").small().strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Clear").clicked() {
                        state.compose_output.clear();
                    }
                });
            });
            ui.add_space(4.0);
            egui::Frame::none()
                .fill(theme::console_bg_color())
                .stroke(egui::Stroke::new(1.0_f32, theme::border_color()))
                .rounding(egui::Rounding::same(theme::RADIUS_SM))
                .inner_margin(egui::Margin::same(8.0))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("compose-output-scroll")
                        .max_height(220.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new(&state.compose_output)
                                    .monospace()
                                    .size(11.0)
                                    .color(egui::Color32::from_rgb(214, 222, 235)),
                            );
                        });
                });
        });
    }
}
