// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Full Docker volume management page.

use crate::docker::volumes::volume_usage_map;
use crate::runtime::events::Command;
use crate::state::app_state::{AppState, ConfirmAction};
use crate::ui::components::{
    empty_state, filter_chip, kv_row, loading_state, page_header_with_actions, search_field,
    status_badge, surface,
};
use crate::ui::theme;
use tokio::sync::mpsc::Sender;

pub fn render_volumes(ui: &mut egui::Ui, state: &mut AppState, command_tx: &Sender<Command>) {
    let usage = volume_usage_map(&state.containers);
    let unused_count = state
        .volumes
        .iter()
        .filter(|v| !usage.contains_key(&v.name))
        .count();

    page_header_with_actions(
        ui,
        "Volumes",
        &format!(
            "{} total · {} unused — persistent Docker storage management",
            state.volumes.len(),
            unused_count
        ),
        |ui| {
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new("+ Create Volume")
                            .color(egui::Color32::WHITE)
                            .strong(),
                    )
                    .fill(theme::accent_color()),
                )
                .clicked()
            {
                state.create_volume_open = true;
            }
            if ui.button("Prune Unused").clicked() {
                state.confirm_action = Some(ConfirmAction::PruneVolumes);
            }
            if ui.button("Refresh").clicked() {
                state.volumes_loading = true;
                let _ = command_tx.try_send(Command::ListVolumes);
            }
        },
    );

    surface(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            search_field(
                ui,
                &mut state.volume_search,
                "Search volume name or driver...",
                250.0,
            );
            ui.separator();
            if filter_chip(ui, "All", !state.volume_filter_unused_only) {
                state.volume_filter_unused_only = false;
            }
            if filter_chip(ui, "Unused", state.volume_filter_unused_only) {
                state.volume_filter_unused_only = true;
            }
        });
    });

    ui.add_space(8.0);

    if state.volumes_loading {
        loading_state(ui, "Loading Docker volumes...");
        ui.add_space(8.0);
    }

    let q = state.volume_search.to_lowercase();
    let filtered: Vec<_> = state
        .volumes
        .iter()
        .filter(|v| {
            if state.volume_filter_unused_only && usage.contains_key(&v.name) {
                return false;
            }
            if q.is_empty() {
                true
            } else {
                v.name.to_lowercase().contains(&q) || v.driver.to_lowercase().contains(&q)
            }
        })
        .cloned()
        .collect();

    if filtered.is_empty() {
        let mut clicked = false;
        empty_state(
            ui,
            "No volumes to display",
            if state.engine_status.is_connected() {
                "Create a volume or adjust your search/filter criteria."
            } else {
                "Connect Docker Engine to manage volumes."
            },
            Some("Refresh"),
            &mut clicked,
        );
        if clicked {
            state.volumes_loading = true;
            let _ = command_tx.try_send(Command::ListVolumes);
        }
    } else {
        surface(ui, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt("volumes-table-hscroll")
                .show(ui, |ui| {
                    egui::Grid::new("volumes-data-table")
                        .num_columns(5)
                        .striped(true)
                        .spacing([14.0, 6.0])
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("Name").small().strong());
                            ui.label(egui::RichText::new("Driver").small().strong());
                            ui.label(egui::RichText::new("Scope").small().strong());
                            ui.label(egui::RichText::new("Used By").small().strong());
                            ui.label(egui::RichText::new("Actions").small().strong());
                            ui.end_row();

                            for vol in &filtered {
                                let is_active =
                                    state.active_volume_name.as_deref() == Some(vol.name.as_str());
                                let used_by = usage.get(&vol.name);

                                if ui
                                    .selectable_label(
                                        is_active,
                                        egui::RichText::new(&vol.name).small().strong(),
                                    )
                                    .clicked()
                                {
                                    state.active_volume_name = Some(vol.name.clone());
                                    state.inspected_volume = Some(vol.clone());
                                    let _ = command_tx
                                        .try_send(Command::InspectVolume(vol.name.clone()));
                                }
                                ui.label(egui::RichText::new(&vol.driver).small().monospace());
                                ui.label(
                                    egui::RichText::new(
                                        vol.scope.as_ref().map(|s| s.as_ref()).unwrap_or("-"),
                                    )
                                    .small(),
                                );
                                if let Some(containers) = used_by {
                                    status_badge(
                                        ui,
                                        &format!("{} container(s)", containers.len()),
                                        theme::ok_color(),
                                    );
                                } else {
                                    status_badge(ui, "UNUSED", theme::muted_fg());
                                }
                                ui.horizontal(|ui| {
                                    if ui.small_button("Inspect").clicked() {
                                        state.active_volume_name = Some(vol.name.clone());
                                        state.inspected_volume = Some(vol.clone());
                                        let _ = command_tx
                                            .try_send(Command::InspectVolume(vol.name.clone()));
                                    }
                                    if ui.small_button("Remove").clicked() {
                                        state.confirm_action = Some(ConfirmAction::RemoveVolume {
                                            name: vol.name.clone(),
                                            force: false,
                                        });
                                    }
                                });
                                ui.end_row();
                            }
                        });
                });
        });
    }

    if let Some(vol) = state.inspected_volume.clone() {
        ui.add_space(10.0);
        surface(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("Volume Details: {}", vol.name))
                        .strong()
                        .size(14.5),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        state.inspected_volume = None;
                        state.active_volume_name = None;
                    }
                });
            });
            ui.separator();
            egui::Grid::new("volume-inspect-kv")
                .num_columns(2)
                .spacing([18.0, 4.0])
                .show(ui, |ui| {
                    kv_row(ui, "Name", &vol.name);
                    kv_row(ui, "Driver", &vol.driver);
                    kv_row(ui, "Mountpoint", &vol.mountpoint);
                    kv_row(
                        ui,
                        "Scope",
                        vol.scope.as_ref().map(|s| s.as_ref()).unwrap_or("-"),
                    );
                    kv_row(ui, "Created", vol.created_at.as_deref().unwrap_or("-"));
                    let used = usage
                        .get(&vol.name)
                        .map(|v| v.join(", "))
                        .unwrap_or_else(|| "None".into());
                    kv_row(ui, "Containers", &used);
                });
            if !vol.labels.is_empty() {
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Labels").small().strong());
                for (k, v) in &vol.labels {
                    ui.label(egui::RichText::new(format!("{k}={v}")).small().monospace());
                }
            }
        });
    }

    render_create_volume_modal(ui.ctx(), state, command_tx);
}

fn render_create_volume_modal(
    ctx: &egui::Context,
    state: &mut AppState,
    command_tx: &Sender<Command>,
) {
    if !state.create_volume_open {
        return;
    }
    let mut open = state.create_volume_open;
    egui::Window::new("Create Volume")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .default_width(400.0)
        .show(ctx, |ui| {
            egui::Grid::new("create-volume-form")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Name");
                    ui.add(
                        egui::TextEdit::singleline(&mut state.create_volume_spec.name)
                            .desired_width(240.0)
                            .hint_text("leave empty for auto-generated"),
                    );
                    ui.end_row();
                    ui.label("Driver");
                    ui.add(
                        egui::TextEdit::singleline(&mut state.create_volume_spec.driver)
                            .desired_width(240.0)
                            .hint_text("local"),
                    );
                    ui.end_row();
                });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Create").clicked() {
                        let spec = state.create_volume_spec.clone();
                        let _ = command_tx.try_send(Command::CreateVolume(spec));
                        state.create_volume_spec.name.clear();
                        state.create_volume_open = false;
                    }
                    if ui.button("Cancel").clicked() {
                        state.create_volume_open = false;
                    }
                });
            });
        });
    if !open {
        state.create_volume_open = false;
    }
}
