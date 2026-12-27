//! Cloud Hub page.
//!
//! Phase 1 shell: registry search input and action, clear empty state, and
//! Docker Hub integration status. No search results are simulated.
//! Actual Docker Hub integration is Phase 4.

use crate::state::app_state::AppState;
use crate::ui::theme;

pub fn render_cloud_hub(ui: &mut egui::Ui, _state: &AppState) {
    ui.heading("Cloud Hub");
    ui.add_space(8.0);

    ui.label(
        egui::RichText::new("Search Docker Hub")
            .small()
            .color(theme::muted_fg()),
    );
    ui.add_space(2.0);
    let mut _shell_query = String::new();
    let search_edit =
        egui::TextEdit::singleline(&mut _shell_query).hint_text("Search repositories… (Phase 4)");
    let search_response = ui.add_enabled(false, search_edit);

    ui.add_space(4.0);
    let search_clicked = ui.add_enabled(false, egui::Button::new("Search")).clicked();

    if search_clicked {
        // No-op in Phase 1; search is disabled until Phase 4.
    }

    ui.label(
        egui::RichText::new(
            "Docker Hub repository and tag search is not available in Phase 1.\n\n\
             Phase 4 will add real Docker Hub REST API search, image pull/push, \
             and private registry login with Windows Credential Manager storage.",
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
                    egui::RichText::new("No search results")
                        .strong()
                        .size(20.0)
                        .color(theme::muted_fg()),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(
                        "Results are not simulated in Phase 1. Enter a repository name \
                         and run a search once Docker Hub integration is enabled.",
                    )
                    .color(theme::muted_fg()),
                );
                ui.add_space(12.0);
            });
        });

    let _ = search_response;

    ui.add_space(16.0);
    separator(ui);
    ui.add_space(8.0);

    // Docker Hub integration status.
    ui.label(
        egui::RichText::new("Registry integration")
            .small()
            .color(theme::muted_fg()),
    );
    ui.add_space(4.0);
    ui.label(egui::RichText::new("Docker Hub: not connected (Phase 4)").color(theme::muted_fg()));
    ui.label(egui::RichText::new("Credentials: not stored (Phase 4)").color(theme::muted_fg()));
}

fn separator(ui: &mut egui::Ui) {
    ui.separator();
}
