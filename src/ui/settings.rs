//! Application settings and product information.

use crate::constants;
use crate::runtime::events::Command;
use crate::state::app_state::AppState;
use crate::state::settings::Theme;
use crate::ui::components::{page_header, surface};
use crate::ui::theme;
use tokio::sync::mpsc;

pub fn render_settings(
    ui: &mut egui::Ui,
    state: &mut AppState,
    command_tx: &mpsc::UnboundedSender<Command>,
) {
    page_header(
        ui,
        "Settings",
        "Application preferences and runtime configuration",
    );

    ui.columns(2, |columns| {
        columns[0].vertical(|ui| {
            surface(ui, |ui| {
                ui.label(egui::RichText::new("Appearance").strong().size(16.0));
                ui.add_space(8.0);
                egui::ComboBox::from_id_salt("appearance-theme")
                    .selected_text(state.settings.theme.as_str())
                    .show_ui(ui, |ui| {
                        for theme in [Theme::Dark, Theme::Light, Theme::System] {
                            ui.selectable_value(&mut state.settings.theme, theme, theme.as_str());
                        }
                    });
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Dark is optimized for dense infrastructure work.")
                        .small()
                        .color(theme::muted_fg()),
                );
            });
        });

        columns[1].vertical(|ui| {
            surface(ui, |ui| {
                ui.label(egui::RichText::new("Refresh interval").strong().size(16.0));
                ui.add_space(8.0);
                let mut interval = state.settings.system_refresh_ms;
                ui.add(
                    egui::DragValue::new(&mut interval)
                        .speed(500.0)
                        .range(1000..=60_000)
                        .suffix(" ms"),
                );
                if interval != state.settings.system_refresh_ms {
                    state.settings.system_refresh_ms = interval;
                    let _ = state.settings.save();
                    let _ = command_tx.send(Command::RefreshSystemInformation);
                }
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Controls host metrics and controlled runtime polling.")
                        .small()
                        .color(theme::muted_fg()),
                );
            });
        });
    });

    ui.add_space(12.0);

    surface(ui, |ui| {
        ui.label(egui::RichText::new("About OxenDock").strong().size(16.0));
        ui.add_space(10.0);
        egui::Grid::new("about-oxendock")
            .num_columns(2)
            .spacing([16.0, 7.0])
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Application")
                        .small()
                        .color(theme::muted_fg()),
                );
                ui.label(constants::APP_NAME);
                ui.end_row();
                ui.label(
                    egui::RichText::new("Version")
                        .small()
                        .color(theme::muted_fg()),
                );
                ui.label(constants::APP_VERSION);
                ui.end_row();
                ui.label(
                    egui::RichText::new("License")
                        .small()
                        .color(theme::muted_fg()),
                );
                ui.label("MIT");
                ui.end_row();
                ui.label(
                    egui::RichText::new("Platform")
                        .small()
                        .color(theme::muted_fg()),
                );
                ui.label("Windows native desktop");
                ui.end_row();
            });
    });

    ui.add_space(12.0);

    surface(ui, |ui| {
        ui.label(egui::RichText::new("Storage").strong().size(16.0));
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(
                crate::state::settings::Settings::path()
                    .display()
                    .to_string(),
            )
            .small()
            .monospace()
            .color(theme::muted_fg()),
        );
    });
}
