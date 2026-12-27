//! Visual theme helpers.
//!
//! Applies a professional dark theme to the egui context. Light/System
//! variants are supported for future settings-driven theming.

use crate::state::settings::Theme;

/// Apply the selected theme to the egui context as default visuals.
pub fn apply_theme(ctx: &egui::Context, theme: Theme) {
    let mut visuals = match theme {
        Theme::Dark => egui::Visuals::dark(),
        Theme::Light => egui::Visuals::light(),
        Theme::System => {
            // egui has no native OS-theme detection; fall back to dark, which
            // matches the product's primary target and keeps the footprint low.
            egui::Visuals::dark()
        }
    };

    // Refinements for a polished, consistent desktop look.
    visuals.window_fill = egui::Color32::from_rgb(13, 16, 23);
    visuals.panel_fill = egui::Color32::from_rgb(17, 21, 29);
    visuals.window_stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(42, 49, 61));
    visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(33, 36, 42);
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(43, 47, 54);
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(63, 70, 80);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(75, 85, 98);
    visuals.widgets.open.bg_fill = egui::Color32::from_rgb(55, 62, 70);
    visuals.selection.bg_fill = egui::Color32::from_rgb(71, 99, 220);
    visuals.faint_bg_color = egui::Color32::from_rgb(38, 42, 49);
    visuals.extreme_bg_color = egui::Color32::from_rgb(18, 20, 24);
    visuals.code_bg_color = egui::Color32::from_rgb(33, 36, 42);
    visuals.warn_fg_color = egui::Color32::from_rgb(230, 160, 60);
    visuals.error_fg_color = egui::Color32::from_rgb(220, 70, 70);

    visuals.widgets.noninteractive.rounding = egui::epaint::Rounding::same(6.0);
    visuals.widgets.inactive.rounding = egui::epaint::Rounding::same(6.0);
    visuals.widgets.active.rounding = egui::epaint::Rounding::same(6.0);
    visuals.widgets.hovered.rounding = egui::epaint::Rounding::same(6.0);

    ctx.set_visuals(visuals);

    // Consistent spacing and typography.
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 7.0);
    style.spacing.window_margin = egui::epaint::Margin::symmetric(12.0, 10.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style
        .text_styles
        .get_mut(&egui::TextStyle::Body)
        .expect("body text style")
        .size = 14.0;
    style
        .text_styles
        .get_mut(&egui::TextStyle::Heading)
        .expect("heading text style")
        .size = 24.0;
    style
        .text_styles
        .get_mut(&egui::TextStyle::Small)
        .expect("small text style")
        .size = 12.0;
    style
        .text_styles
        .get_mut(&egui::TextStyle::Monospace)
        .expect("monospace text style")
        .size = 12.0;
    ctx.set_style(style);
}

/// Return the accent color used for selected navigation and primary actions.
pub fn accent_color() -> egui::Color32 {
    egui::Color32::from_rgb(99, 110, 250) // indigo
}

/// Return the "success/green" color used for connected engine status.
pub fn ok_color() -> egui::Color32 {
    egui::Color32::from_rgb(90, 200, 120)
}

/// Return the "warning/amber" color used for degraded or not-configured state.
pub fn warn_color() -> egui::Color32 {
    egui::Color32::from_rgb(230, 160, 60)
}

/// Return the "error/red" color used for disconnected state.
pub fn error_color() -> egui::Color32 {
    egui::Color32::from_rgb(220, 70, 70)
}

/// Return the muted foreground color used for secondary text.
pub fn muted_fg() -> egui::Color32 {
    egui::Color32::from_rgb(150, 160, 175)
}

pub fn text_color() -> egui::Color32 {
    egui::Color32::from_rgb(232, 236, 244)
}

pub fn surface_color() -> egui::Color32 {
    egui::Color32::from_rgb(24, 29, 39)
}

pub fn surface_hover_color() -> egui::Color32 {
    egui::Color32::from_rgb(29, 35, 47)
}

pub fn panel_color() -> egui::Color32 {
    egui::Color32::from_rgb(17, 21, 29)
}

pub fn border_color() -> egui::Color32 {
    egui::Color32::from_rgb(43, 51, 65)
}
