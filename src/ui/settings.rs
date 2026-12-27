//! Settings page.
//!
//! Working settings: theme preference, system refresh interval, application
//! version, and About. Changes are persisted to settings.json reliably.

use crate::constants;
use crate::runtime::events::Command;
use crate::state::app_state::AppState;
use crate::state::settings::{Settings, Theme};
use crate::ui::theme;
use tokio::sync::mpsc;

pub fn render_settings(
    ui: &mut egui::Ui,
    state: &mut AppState,
    command_tx: &mpsc::UnboundedSender<Command>,
) {
    ui.heading("Settings");
    ui.add_space(8.0);

    // Theme preference.
    ui.label(
        egui::RichText::new("Theme")
            .small()
            .color(theme::muted_fg()),
    );
    ui.add_space(4.0);
    egui::ComboBox::from_label("Theme")
        .selected_text(state.settings.theme.as_str())
        .show_ui(ui, |ui| {
            for theme in [Theme::Dark, Theme::Light, Theme::System] {
                ui.selectable_value(&mut state.settings.theme, theme, theme.as_str());
            }
        });
    ui.add_space(8.0);

    // Refresh interval.
    ui.label(
        egui::RichText::new("System refresh interval")
            .small()
            .color(theme::muted_fg()),
    );
    ui.add_space(4.0);
    let mut interval = state.settings.system_refresh_ms;
    ui.add(
        egui::DragValue::new(&mut interval)
            .speed(100.0)
            .range(1000..=60_000)
            .suffix(" ms"),
    );
    ui.label(
        egui::RichText::new(
            "How often host disk information is refreshed in the background. \
             Minimum 1000 ms to avoid excessive polling.",
        )
        .small()
        .color(theme::muted_fg()),
    );
    if interval != state.settings.system_refresh_ms {
        state.settings.system_refresh_ms = interval;
        let _ = state.settings.save();
        let _ = command_tx.send(Command::RefreshSystemInformation);
    }
    ui.add_space(8.0);

    separator(ui);
    ui.add_space(8.0);

    // Application version.
    ui.label(
        egui::RichText::new("About OxenDock")
            .small()
            .color(theme::muted_fg()),
    );
    ui.add_space(4.0);
    ui.label(format!("Name: {}", constants::APP_NAME));
    ui.label(format!("Version: {}", constants::APP_VERSION));
    ui.label("Category: Native desktop container management platform");
    ui.label("License: MIT");
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(
            "OxenDock is an independent, lightweight Rust-native desktop alternative \
             to Docker Desktop. Initial versions manage existing Docker and Podman \
             engines; OxenDock does not ship its own container runtime.",
        )
        .small()
        .color(theme::muted_fg()),
    );

    // Persistence status.
    ui.add_space(16.0);
    separator(ui);
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new("Persistence")
            .small()
            .color(theme::muted_fg()),
    );
    ui.add_space(4.0);
    match Settings::path().to_str() {
        Some(path) => {
            ui.label(
                egui::RichText::new(format!("Settings file: {}", path))
                    .small()
                    .color(theme::muted_fg()),
            );
        }
        None => {
            ui.label(
                egui::RichText::new("Settings file: unable to determine path")
                    .small()
                    .color(theme::muted_fg()),
            );
        }
    }
}

fn separator(ui: &mut egui::Ui) {
    ui.separator();
}
