//! Volume management planned-state view.

use crate::ui::components::{page_header, status_badge, surface};
use crate::ui::theme;

pub fn render_volumes(ui: &mut egui::Ui) {
    page_header(
        ui,
        "Volumes",
        "Persistent storage and bind-mount management",
    );

    surface(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Storage inventory").strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                status_badge(ui, "PLANNED", theme::muted_fg());
            });
        });
        ui.add_space(18.0);
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new("No volume operations available")
                    .strong()
                    .size(18.0),
            );
            ui.add_space(5.0);
            ui.label(
                egui::RichText::new(
                    "Volume listing, creation, inspection, mounts, and cleanup are planned.",
                )
                .small()
                .color(theme::muted_fg()),
            );
        });
        ui.add_space(18.0);
    });

    ui.add_space(12.0);
    ui.columns(3, |columns| {
        for (column, label) in columns.iter_mut().zip(["Create", "Inspect", "Remove"]) {
            column.vertical(|ui| {
                surface(ui, |ui| {
                    ui.label(egui::RichText::new(label).strong());
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("Unavailable in this build")
                            .small()
                            .color(theme::muted_fg()),
                    );
                    ui.add_space(8.0);
                    ui.add_enabled(false, egui::Button::new(label));
                });
            });
        }
    });
}
