//! Volumes page.
//!
//! Phase 1 shell: clear empty state and future storage management information.
//! No volume data is invented.

pub fn render_volumes(ui: &mut egui::Ui) {
    ui.heading("Volumes");
    ui.add_space(8.0);

    ui.label(
        egui::RichText::new(
            "Volume management will arrive in Phase 3.\n\n\
             Once connected to an engine, this view will list volumes, show their \
             mount points and sizes, and offer safe deletion with confirmation.",
        )
        .color(theme::muted_fg()),
    );

    ui.add_space(16.0);
    separator(ui);
    ui.add_space(16.0);

    // Clear empty state.
    egui::Frame::none()
        .fill(egui::Color32::from_rgb(33, 36, 42))
        .inner_margin(24.0)
        .rounding(10.0)
        .stroke(egui::Stroke::new(
            1.0_f32,
            egui::Color32::from_rgb(55, 60, 68),
        ))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new("No volumes")
                        .strong()
                        .size(20.0)
                        .color(theme::muted_fg()),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(
                        "Volume listing and safe deletion will be available once an \
                         engine is connected (Phase 3).",
                    )
                    .color(theme::muted_fg()),
                );
                ui.add_space(12.0);
            });
        });

    ui.add_space(16.0);
    separator(ui);
    ui.add_space(8.0);

    ui.label(
        egui::RichText::new("Storage management")
            .small()
            .color(theme::muted_fg()),
    );
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new("Volume create/inspect/delete controls are disabled until Phase 3.")
            .color(theme::muted_fg()),
    );
    ui.add_space(8.0);
    ui.add_enabled(false, egui::Button::new("Create volume"));
    ui.add_space(8.0);
    ui.add_enabled(false, egui::Button::new("Inspect volume"));
    ui.add_space(8.0);
    ui.add_enabled(false, egui::Button::new("Delete volume (confirm)"));
}

use crate::ui::theme;

fn separator(ui: &mut egui::Ui) {
    ui.separator();
}
