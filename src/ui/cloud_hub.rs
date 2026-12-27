//! Docker Hub integration status and honest planned-state panel.

use crate::state::app_state::AppState;
use crate::ui::components::{page_header, status_badge, surface};
use crate::ui::theme;

pub fn render_cloud_hub(ui: &mut egui::Ui, state: &mut AppState) {
    page_header(
        ui,
        "Cloud Hub",
        "Registry discovery and remote image workflows",
    );

    surface(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.cloud_search)
                    .desired_width(320.0)
                    .hint_text("Search Docker Hub"),
            );
            ui.add_enabled(false, egui::Button::new("Search"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                status_badge(ui, "PLANNED", theme::muted_fg());
            });
        });
    });

    ui.add_space(12.0);

    ui.columns(2, |columns| {
        columns[0].vertical(|ui| {
            surface(ui, |ui| {
                ui.label(egui::RichText::new("Registry integration").strong().size(16.0));
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Docker Hub search and private registry authentication are not implemented in this build.")
                        .small()
                        .color(theme::muted_fg()),
                );
            });
        });
        columns[1].vertical(|ui| {
            surface(ui, |ui| {
                ui.label(egui::RichText::new("Security model").strong().size(16.0));
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Credentials are not stored or transmitted until secure registry support is implemented.")
                        .small()
                        .color(theme::muted_fg()),
                );
            });
        });
    });
}
