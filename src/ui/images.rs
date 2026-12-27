//! Live Docker image management.

use crate::runtime::Command;
use crate::state::app_state::AppState;
use crate::ui::theme;
use tokio::sync::mpsc;

pub fn render_images(
    ui: &mut egui::Ui,
    state: &mut AppState,
    command_tx: &mpsc::UnboundedSender<Command>,
) {
    ui.heading("Local Images");
    ui.add_space(8.0);

    ui.horizontal(|ui| {
        if ui.button("Refresh").clicked() {
            state.images_loading = true;
            let _ = command_tx.send(Command::ListImages);
        }
        ui.label(egui::RichText::new("Images returned by Docker").color(theme::muted_fg()));
    });

    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Repository");
        ui.text_edit_singleline(&mut state.pull_repository);
        ui.label("Tag");
        ui.text_edit_singleline(&mut state.pull_tag);
        if ui.button("Pull").clicked() {
            state.pull_progress.clear();
            let _ = command_tx.send(Command::PullImage(
                state.pull_repository.clone(),
                state.pull_tag.clone(),
            ));
        }
    });

    if let Some(error) = &state.operation_error {
        ui.colored_label(theme::error_color(), error);
    }

    if state.images_loading {
        ui.spinner();
    }

    egui::Grid::new("image-table")
        .num_columns(4)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label(egui::RichText::new("Repository").strong());
            ui.label(egui::RichText::new("Image ID").strong());
            ui.label(egui::RichText::new("Size").strong());
            ui.label(egui::RichText::new("Created").strong());
            ui.end_row();

            for image in &state.images {
                let repositories = image
                    .repo_tags
                    .first()
                    .map(|tag| tag.as_str())
                    .unwrap_or("(untagged)");
                ui.label(repositories);
                ui.label(image.id.as_str());
                ui.label(format_bytes(image.size));
                ui.label(image.created.to_string());
                ui.end_row();
            }
        });

    if !state.pull_progress.is_empty() {
        ui.add_space(12.0);
        ui.collapsing("Pull progress", |ui| {
            for line in &state.pull_progress {
                ui.label(line);
            }
        });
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
