//! Local Docker image management.

use crate::runtime::Command;
use crate::state::app_state::AppState;
use crate::ui::components::{empty_state, page_header, status_badge, surface};
use crate::ui::theme;
use tokio::sync::mpsc;

pub fn render_images(
    ui: &mut egui::Ui,
    state: &mut AppState,
    command_tx: &mpsc::UnboundedSender<Command>,
) {
    page_header(
        ui,
        "Local Images",
        "Inventory, pull, and inspect Docker images",
    );

    surface(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.image_search)
                    .desired_width(260.0)
                    .hint_text("Search repositories or tags"),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Refresh").clicked() {
                    state.images_loading = true;
                    let _ = command_tx.send(Command::ListImages);
                }
                status_badge(
                    ui,
                    &format!("{} IMAGES", state.images.len()),
                    theme::accent_color(),
                );
            });
        });
    });

    ui.add_space(10.0);

    surface(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Pull image").strong());
            ui.add(
                egui::TextEdit::singleline(&mut state.pull_repository)
                    .desired_width(220.0)
                    .hint_text("Repository"),
            );
            ui.add(
                egui::TextEdit::singleline(&mut state.pull_tag)
                    .desired_width(100.0)
                    .hint_text("Tag"),
            );
            if ui.button("Pull").clicked() && !state.pull_repository.trim().is_empty() {
                state.pull_progress.clear();
                let _ = command_tx.send(Command::PullImage(
                    state.pull_repository.trim().to_string(),
                    state.pull_tag.trim().to_string(),
                ));
            }
        });
    });

    if let Some(error) = &state.operation_error {
        ui.add_space(10.0);
        surface(ui, |ui| {
            ui.label(
                egui::RichText::new(error)
                    .small()
                    .color(theme::error_color()),
            );
        });
    }

    if state.images_loading {
        ui.add_space(10.0);
        surface(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Loading local images...");
            });
        });
    }

    ui.add_space(10.0);

    let query = state.image_search.to_lowercase();
    let filtered: Vec<_> = state
        .images
        .iter()
        .filter(|image| {
            if query.is_empty() {
                true
            } else {
                image
                    .repo_tags
                    .iter()
                    .any(|tag| tag.to_lowercase().contains(&query))
                    || image.id.to_lowercase().contains(&query)
            }
        })
        .collect();

    if filtered.is_empty() {
        let mut refresh_clicked = false;
        empty_state(
            ui,
            if state.image_search.is_empty() {
                "No local images"
            } else {
                "No matches"
            },
            if state.image_search.is_empty() {
                "Pull an image or refresh the Docker image inventory."
            } else {
                "No image repositories or tags match the current search."
            },
            Some("Refresh"),
            &mut refresh_clicked,
        );
        if refresh_clicked {
            state.images_loading = true;
            let _ = command_tx.send(Command::ListImages);
        }
    } else {
        surface(ui, |ui| {
            egui::Grid::new("local-image-list")
                .num_columns(5)
                .spacing([12.0, 8.0])
                .min_col_width(90.0)
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Repository").strong().small());
                    ui.label(egui::RichText::new("Tag").strong().small());
                    ui.label(egui::RichText::new("Image ID").strong().small());
                    ui.label(egui::RichText::new("Size").strong().small());
                    ui.label(egui::RichText::new("Created").strong().small());
                    ui.end_row();

                    for image in filtered {
                        let repo_tag = image
                            .repo_tags
                            .first()
                            .map(|value| value.as_str())
                            .unwrap_or("(untagged)");
                        let (repository, tag) =
                            repo_tag.rsplit_once(':').unwrap_or((repo_tag, "latest"));
                        ui.label(repository);
                        ui.label(tag);
                        ui.label(short_id(&image.id));
                        ui.label(format_bytes(image.size));
                        ui.label(image.created.to_string());
                        ui.end_row();
                        ui.separator();
                        ui.end_row();
                    }
                });
        });
    }

    if !state.pull_progress.is_empty() {
        ui.add_space(10.0);
        surface(ui, |ui| {
            ui.collapsing("Pull activity", |ui| {
                egui::ScrollArea::vertical()
                    .max_height(180.0)
                    .show(ui, |ui| {
                        for line in &state.pull_progress {
                            ui.label(egui::RichText::new(line).monospace().small());
                        }
                    });
            });
        });
    }
}

fn short_id(id: &str) -> String {
    let id = id.trim_start_matches("sha256:");
    if id.len() > 12 {
        id[..12].to_string()
    } else {
        id.to_string()
    }
}

fn format_bytes(bytes: i64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes.max(0) as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes.max(0), UNITS[unit])
    } else {
        format!("{value:.2} {}", UNITS[unit])
    }
}
