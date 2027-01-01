// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Complete local Docker image management page with real layer pull progress
//! and 5-tab image details panel.

use crate::docker::images::{ImageFilter, is_dangling, short_image_id, split_repo_tag};
use crate::runtime::events::Command;
use crate::state::app_state::{AppState, ConfirmAction, ImageDetailTab};
use crate::system::disk::format_bytes;
use crate::ui::components::{
    empty_state, filter_chip, kv_row, loading_state, page_header_with_actions, progress_panel,
    search_field, status_badge, surface,
};
use crate::ui::theme;
use tokio::sync::mpsc::Sender;

pub fn render_images(ui: &mut egui::Ui, state: &mut AppState, command_tx: &Sender<Command>) {
    let total_size_bytes: u64 = state.images.iter().map(|i| i.size.max(0) as u64).sum();

    page_header_with_actions(
        ui,
        "Images",
        &format!(
            "{} local images ({} combined virtual size)",
            state.images.len(),
            format_bytes(total_size_bytes)
        ),
        |ui| {
            if ui.button("Prune Untagged").clicked() {
                state.confirm_action = Some(ConfirmAction::PruneImages {
                    dangling_only: true,
                });
            }
            if ui.button("Prune Unused").clicked() {
                state.confirm_action = Some(ConfirmAction::PruneImages {
                    dangling_only: false,
                });
            }
            if ui.button("Refresh").clicked() {
                state.images_loading = true;
                let _ = command_tx.try_send(Command::ListImages);
            }
        },
    );

    // Pull image bar with optional registry auth profile
    surface(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Pull").small().strong());
            ui.add(
                egui::TextEdit::singleline(&mut state.pull_repository)
                    .desired_width(210.0)
                    .hint_text("repository (e.g. alpine)"),
            );
            ui.add(
                egui::TextEdit::singleline(&mut state.pull_tag)
                    .desired_width(90.0)
                    .hint_text("tag"),
            );
            if !state.registry_profiles.is_empty() {
                let selected_label = state
                    .registry_profiles
                    .iter()
                    .find(|p| p.id == state.pull_registry_id)
                    .map(|p| p.label.as_str())
                    .unwrap_or("Anonymous");
                egui::ComboBox::from_id_salt("pull-registry-select")
                    .selected_text(selected_label)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut state.pull_registry_id,
                            String::new(),
                            "Anonymous",
                        );
                        for p in &state.registry_profiles {
                            ui.selectable_value(
                                &mut state.pull_registry_id,
                                p.id.clone(),
                                &p.label,
                            );
                        }
                    });
            }
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new("Pull Image").color(egui::Color32::WHITE),
                    )
                    .fill(theme::accent_color()),
                )
                .clicked()
                && !state.pull_repository.trim().is_empty()
            {
                let _ = command_tx.try_send(Command::PullImage {
                    repository: state.pull_repository.trim().to_string(),
                    tag: state.pull_tag.trim().to_string(),
                    registry_id: (!state.pull_registry_id.is_empty())
                        .then(|| state.pull_registry_id.clone()),
                });
            }
        });
    });

    if let Some(transfer) = state.image_transfer.clone() {
        ui.add_space(8.0);
        progress_panel(
            ui,
            &transfer,
            || {
                let _ = command_tx.try_send(Command::CancelImageTransfer);
            },
            || match transfer.operation.as_str() {
                "Pull" => {
                    let (repository, tag) = split_repo_tag(&transfer.reference);
                    let _ = command_tx.try_send(Command::PullImage {
                        repository: repository.into(),
                        tag: tag.into(),
                        registry_id: transfer.registry_id.clone(),
                    });
                }
                "Push" => {
                    let _ = command_tx.try_send(Command::PushImage {
                        reference: transfer.reference.clone(),
                        registry_id: transfer.registry_id.clone(),
                    });
                }
                _ => {}
            },
        );
    }

    ui.add_space(8.0);

    // Search + Filter Bar
    surface(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            search_field(
                ui,
                &mut state.image_search,
                "Search repositories, tags, or ID...",
                250.0,
            );
            ui.separator();
            for filter in ImageFilter::all() {
                if filter_chip(ui, filter.label(), state.image_filter == filter) {
                    state.image_filter = filter;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.checkbox(&mut state.force_remove_image, "Force delete");
            });
        });
    });

    ui.add_space(8.0);

    if state.images_loading {
        loading_state(ui, "Loading local images...");
        ui.add_space(8.0);
    }

    let q = state.image_search.to_lowercase();
    let filtered: Vec<_> = state
        .images
        .iter()
        .filter(|img| match state.image_filter {
            ImageFilter::All => true,
            ImageFilter::Tagged => !is_dangling(img),
            ImageFilter::Dangling => is_dangling(img),
        })
        .filter(|img| {
            if q.is_empty() {
                true
            } else {
                img.repo_tags.iter().any(|t| t.to_lowercase().contains(&q))
                    || img.id.to_lowercase().contains(&q)
            }
        })
        .cloned()
        .collect();

    if filtered.is_empty() {
        let mut clicked = false;
        empty_state(
            ui,
            "No images to display",
            if state.engine_status.is_connected() {
                "Pull an image above or adjust your search/filter criteria."
            } else {
                "Connect Docker Engine to inspect local images."
            },
            Some("Refresh"),
            &mut clicked,
        );
        if clicked {
            state.images_loading = true;
            let _ = command_tx.try_send(Command::ListImages);
        }
    } else {
        surface(ui, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt("images-table-hscroll")
                .show(ui, |ui| {
                    egui::Grid::new("images-data-table")
                        .num_columns(6)
                        .striped(true)
                        .spacing([14.0, 6.0])
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("Repository").small().strong());
                            ui.label(egui::RichText::new("Tag(s)").small().strong());
                            ui.label(egui::RichText::new("Image ID").small().strong());
                            ui.label(egui::RichText::new("Size").small().strong());
                            ui.label(egui::RichText::new("Usage").small().strong());
                            ui.label(egui::RichText::new("Actions").small().strong());
                            ui.end_row();

                            for img in &filtered {
                                let primary_ref = img
                                    .repo_tags
                                    .first()
                                    .filter(|t| *t != "<none>:<none>")
                                    .cloned()
                                    .unwrap_or_else(|| img.id.clone());
                                let (repo, tag) = if is_dangling(img) {
                                    ("<untagged>", "<none>")
                                } else {
                                    split_repo_tag(
                                        img.repo_tags
                                            .first()
                                            .map(|s| s.as_str())
                                            .unwrap_or("<untagged>"),
                                    )
                                };
                                let in_use_count = state
                                    .containers
                                    .iter()
                                    .filter(|c| c.image_id.as_deref() == Some(img.id.as_str()))
                                    .count();
                                let is_active =
                                    state.active_image_id.as_deref() == Some(img.id.as_str());

                                if ui
                                    .selectable_label(
                                        is_active,
                                        egui::RichText::new(repo).small().strong(),
                                    )
                                    .clicked()
                                {
                                    state.active_image_id = Some(img.id.clone());
                                    state.active_image_reference = Some(primary_ref.clone());
                                    state.inspected_image = None;
                                    state.image_inspect_error = None;
                                    state.image_history.clear();
                                    state.image_history_error = None;
                                    let _ = command_tx
                                        .try_send(Command::InspectImage(primary_ref.clone()));
                                    let _ = command_tx
                                        .try_send(Command::FetchImageHistory(primary_ref.clone()));
                                }

                                let tags_label = if img.repo_tags.len() > 1 {
                                    format!("{tag} (+{})", img.repo_tags.len() - 1)
                                } else {
                                    tag.to_string()
                                };
                                status_badge(
                                    ui,
                                    &tags_label,
                                    if is_dangling(img) {
                                        theme::warn_color()
                                    } else {
                                        theme::info_color()
                                    },
                                );

                                ui.label(
                                    egui::RichText::new(short_image_id(&img.id))
                                        .small()
                                        .monospace()
                                        .color(theme::muted_fg()),
                                );
                                ui.label(
                                    egui::RichText::new(format_bytes(img.size.max(0) as u64))
                                        .small()
                                        .monospace(),
                                );
                                ui.label(
                                    egui::RichText::new(if in_use_count > 0 {
                                        format!("{in_use_count} container(s)")
                                    } else {
                                        "Unused".into()
                                    })
                                    .small()
                                    .color(
                                        if in_use_count > 0 {
                                            theme::ok_color()
                                        } else {
                                            theme::muted_fg()
                                        },
                                    ),
                                );
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    if ui.small_button("Inspect").clicked() {
                                        state.active_image_id = Some(img.id.clone());
                                        state.active_image_reference = Some(primary_ref.clone());
                                        state.inspected_image = None;
                                        state.image_inspect_error = None;
                                        state.image_history.clear();
                                        state.image_history_error = None;
                                        let _ = command_tx
                                            .try_send(Command::InspectImage(primary_ref.clone()));
                                        let _ = command_tx.try_send(Command::FetchImageHistory(
                                            primary_ref.clone(),
                                        ));
                                    }
                                    if ui.small_button("Tag").clicked() {
                                        state.tag_dialog = Some((
                                            primary_ref.clone(),
                                            if repo == "<untagged>" {
                                                String::new()
                                            } else {
                                                repo.to_string()
                                            },
                                            "latest".into(),
                                        ));
                                    }
                                    if !is_dangling(img) && ui.small_button("Push").clicked() {
                                        state.push_dialog = Some((
                                            primary_ref.clone(),
                                            state.pull_registry_id.clone(),
                                        ));
                                    }
                                    if ui.small_button("Del").clicked() {
                                        state.confirm_action = Some(ConfirmAction::RemoveImage {
                                            reference: primary_ref.clone(),
                                            force: state.force_remove_image,
                                        });
                                    }
                                });
                                ui.end_row();
                            }
                        });
                });
        });
    }

    if let Some(active_id) = state.active_image_id.clone() {
        ui.add_space(10.0);
        render_image_details(ui, state, &active_id, command_tx);
    }

    render_tag_modal(ui.ctx(), state, command_tx);
    render_push_modal(ui.ctx(), state, command_tx);
}

fn render_image_details(
    ui: &mut egui::Ui,
    state: &mut AppState,
    active_id: &str,
    command_tx: &Sender<Command>,
) {
    surface(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("Image Details: {}", short_image_id(active_id)))
                    .strong()
                    .size(14.5),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Close").clicked() {
                    state.active_image_id = None;
                    state.active_image_reference = None;
                }
            });
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for tab in ImageDetailTab::all() {
                if filter_chip(ui, tab.label(), state.image_detail_tab == tab) {
                    state.image_detail_tab = tab;
                }
            }
        });
        ui.separator();
        ui.add_space(4.0);

        let Some(insp) = &state.inspected_image else {
            if let Some(error) = &state.image_inspect_error {
                ui.label(
                    egui::RichText::new("Image inspection failed")
                        .strong()
                        .color(theme::error_color()),
                );
                ui.label(egui::RichText::new(error).small().color(theme::muted_fg()));
                if ui.small_button("Retry inspection").clicked()
                    && let Some(reference) = state.active_image_reference.clone()
                {
                    state.image_inspect_error = None;
                    let _ = command_tx.try_send(Command::InspectImage(reference));
                }
            } else {
                loading_state(ui, "Loading image inspection...");
            }
            return;
        };

        match state.image_detail_tab {
            ImageDetailTab::Overview => {
                egui::Grid::new("image-overview-kv")
                    .num_columns(2)
                    .spacing([18.0, 4.0])
                    .show(ui, |ui| {
                        kv_row(ui, "ID", insp.id.as_deref().unwrap_or("-"));
                        kv_row(
                            ui,
                            "Architecture",
                            insp.architecture.as_deref().unwrap_or("-"),
                        );
                        kv_row(ui, "OS", insp.os.as_deref().unwrap_or("-"));
                        kv_row(
                            ui,
                            "Size",
                            &format_bytes(insp.size.unwrap_or(0).max(0) as u64),
                        );
                        kv_row(
                            ui,
                            "Created",
                            insp.created
                                .as_ref()
                                .map(|c| c.to_string())
                                .as_deref()
                                .unwrap_or("-"),
                        );
                        kv_row(ui, "Author", insp.author.as_deref().unwrap_or("-"));
                    });
            }
            ImageDetailTab::Tags => {
                if let Some(tags) = &insp.repo_tags {
                    for t in tags {
                        ui.label(egui::RichText::new(t).small().monospace());
                    }
                } else {
                    ui.label(
                        egui::RichText::new("No repo tags.")
                            .small()
                            .color(theme::muted_fg()),
                    );
                }
                if let Some(digests) = &insp.repo_digests
                    && !digests.is_empty()
                {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Digests").small().strong());
                    for d in digests {
                        ui.label(
                            egui::RichText::new(d)
                                .small()
                                .monospace()
                                .color(theme::muted_fg()),
                        );
                    }
                }
            }
            ImageDetailTab::Layers => {
                if state.image_history.is_empty() {
                    if let Some(error) = &state.image_history_error {
                        ui.label(
                            egui::RichText::new(error)
                                .small()
                                .color(theme::error_color()),
                        );
                        if ui.small_button("Retry layer history").clicked()
                            && let Some(reference) = state.active_image_reference.clone()
                        {
                            state.image_history_error = None;
                            let _ = command_tx.try_send(Command::FetchImageHistory(reference));
                        }
                    } else {
                        ui.label(
                            egui::RichText::new("No layer history available.")
                                .small()
                                .color(theme::muted_fg()),
                        );
                    }
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("image-layers-scroll")
                        .max_height(240.0)
                        .show(ui, |ui| {
                            egui::Grid::new("image-layers-grid")
                                .num_columns(3)
                                .striped(true)
                                .spacing([12.0, 4.0])
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new("Layer").small().strong());
                                    ui.label(egui::RichText::new("Size").small().strong());
                                    ui.label(egui::RichText::new("Created By").small().strong());
                                    ui.end_row();
                                    for item in &state.image_history {
                                        ui.label(
                                            egui::RichText::new(short_image_id(&item.id))
                                                .small()
                                                .monospace()
                                                .color(theme::muted_fg()),
                                        );
                                        ui.label(
                                            egui::RichText::new(format_bytes(
                                                item.size.max(0) as u64
                                            ))
                                            .small()
                                            .monospace(),
                                        );
                                        let by: String = item.created_by.chars().take(90).collect();
                                        ui.label(egui::RichText::new(by).small().monospace());
                                        ui.end_row();
                                    }
                                });
                        });
                }
            }
            ImageDetailTab::Config => {
                if let Some(cfg) = &insp.config {
                    egui::Grid::new("image-config-kv")
                        .num_columns(2)
                        .spacing([18.0, 4.0])
                        .show(ui, |ui| {
                            kv_row(
                                ui,
                                "Entrypoint",
                                &cfg.entrypoint
                                    .as_ref()
                                    .map(|e| e.join(" "))
                                    .unwrap_or_else(|| "-".into()),
                            );
                            kv_row(
                                ui,
                                "Cmd",
                                &cfg.cmd
                                    .as_ref()
                                    .map(|c| c.join(" "))
                                    .unwrap_or_else(|| "-".into()),
                            );
                            kv_row(ui, "WorkingDir", cfg.working_dir.as_deref().unwrap_or("-"));
                            kv_row(ui, "User", cfg.user.as_deref().unwrap_or("-"));
                        });
                    if let Some(envs) = &cfg.env
                        && !envs.is_empty()
                    {
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("Environment").small().strong());
                        for e in envs {
                            ui.label(egui::RichText::new(e).small().monospace());
                        }
                    }
                }
            }
            ImageDetailTab::Containers => {
                let matching: Vec<_> = state
                    .containers
                    .iter()
                    .filter(|c| c.image_id.as_deref() == Some(active_id))
                    .collect();
                if matching.is_empty() {
                    ui.label(
                        egui::RichText::new("No containers currently reference this image.")
                            .small()
                            .color(theme::muted_fg()),
                    );
                } else {
                    for c in matching {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} ({})",
                                crate::docker::containers::container_display_name(c),
                                c.status.as_deref().unwrap_or("-")
                            ))
                            .small(),
                        );
                    }
                }
            }
        }
    });
}

fn render_tag_modal(ctx: &egui::Context, state: &mut AppState, command_tx: &Sender<Command>) {
    let Some((source, mut repo, mut tag)) = state.tag_dialog.clone() else {
        return;
    };
    let mut keep_open = true;
    egui::Window::new("Tag Image")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .fixed_size(egui::vec2(380.0, 140.0))
        .show(ctx, |ui| {
            ui.label(
                egui::RichText::new(format!("Source: {source}"))
                    .small()
                    .color(theme::muted_fg()),
            );
            ui.add_space(6.0);
            ui.label("Repository:");
            ui.add(egui::TextEdit::singleline(&mut repo).desired_width(340.0));
            ui.label("Tag:");
            ui.add(egui::TextEdit::singleline(&mut tag).desired_width(340.0));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Apply Tag").clicked() && !repo.trim().is_empty() {
                        let _ = command_tx.try_send(Command::TagImage {
                            source: source.clone(),
                            repo: repo.trim().into(),
                            tag: tag.trim().into(),
                        });
                        keep_open = false;
                    }
                    if ui.button("Cancel").clicked() {
                        keep_open = false;
                    }
                });
            });
        });
    if keep_open {
        state.tag_dialog = Some((source, repo, tag));
    } else {
        state.tag_dialog = None;
    }
}

fn render_push_modal(ctx: &egui::Context, state: &mut AppState, command_tx: &Sender<Command>) {
    let Some((reference, mut reg_id)) = state.push_dialog.clone() else {
        return;
    };
    let mut keep_open = true;
    egui::Window::new("Push Image")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .fixed_size(egui::vec2(380.0, 130.0))
        .show(ctx, |ui| {
            ui.label(egui::RichText::new(format!("Image: {reference}")).small());
            ui.add_space(6.0);
            ui.label("Registry profile:");
            let label = state
                .registry_profiles
                .iter()
                .find(|p| p.id == reg_id)
                .map(|p| p.label.as_str())
                .unwrap_or("Default / Engine config");
            egui::ComboBox::from_id_salt("push-registry-combo")
                .selected_text(label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut reg_id, String::new(), "Default / Engine config");
                    for p in &state.registry_profiles {
                        ui.selectable_value(&mut reg_id, p.id.clone(), &p.label);
                    }
                });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Push").clicked() {
                        let _ = command_tx.try_send(Command::PushImage {
                            reference: reference.clone(),
                            registry_id: (!reg_id.is_empty()).then(|| reg_id.clone()),
                        });
                        keep_open = false;
                    }
                    if ui.button("Cancel").clicked() {
                        keep_open = false;
                    }
                });
            });
        });
    if keep_open {
        state.push_dialog = Some((reference, reg_id));
    } else {
        state.push_dialog = None;
    }
}
