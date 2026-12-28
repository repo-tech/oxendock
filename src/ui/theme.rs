//! Design tokens and visual theme helpers for OxenDock.
//!
//! Provides cohesive, restrained Dark and Light palettes for a native
//! developer-grade desktop interface.

use crate::state::settings::Theme;
use std::sync::atomic::{AtomicU8, Ordering};

static ACTIVE_THEME: AtomicU8 = AtomicU8::new(0); // 0 = dark, 1 = light

/// Design tokens for spacing and corner radii.
pub const RADIUS_SM: f32 = 4.0;
pub const RADIUS_MD: f32 = 6.0;
pub const RADIUS_LG: f32 = 8.0;
pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_LG: f32 = 16.0;

fn is_light() -> bool {
    ACTIVE_THEME.load(Ordering::Relaxed) == 1
}

/// Apply the selected theme to the egui context.
pub fn apply_theme(ctx: &egui::Context, theme: Theme) {
    let light = matches!(theme, Theme::Light);
    ACTIVE_THEME.store(u8::from(light), Ordering::Relaxed);

    let mut visuals = if light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };

    if light {
        visuals.window_fill = egui::Color32::from_rgb(245, 247, 250);
        visuals.panel_fill = egui::Color32::from_rgb(240, 243, 247);
        visuals.faint_bg_color = egui::Color32::from_rgb(233, 237, 243);
        visuals.extreme_bg_color = egui::Color32::from_rgb(255, 255, 255);
        visuals.code_bg_color = egui::Color32::from_rgb(238, 241, 246);
        visuals.window_stroke = egui::Stroke::new(1.0_f32, border_color());
        visuals.widgets.noninteractive.bg_fill = surface_color();
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(232, 236, 242);
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(220, 226, 235);
        visuals.widgets.active.bg_fill = egui::Color32::from_rgb(206, 214, 227);
        visuals.widgets.open.bg_fill = egui::Color32::from_rgb(224, 230, 239);
        visuals.widgets.inactive.fg_stroke.color = text_color();
        visuals.widgets.hovered.fg_stroke.color = text_color();
        visuals.widgets.active.fg_stroke.color = text_color();
        visuals.selection.bg_fill = accent_color().gamma_multiply(0.22);
        visuals.selection.stroke = egui::Stroke::new(1.0_f32, accent_color());
    } else {
        visuals.window_fill = egui::Color32::from_rgb(13, 17, 23);
        visuals.panel_fill = egui::Color32::from_rgb(17, 22, 30);
        visuals.faint_bg_color = egui::Color32::from_rgb(26, 32, 43);
        visuals.extreme_bg_color = egui::Color32::from_rgb(10, 13, 18);
        visuals.code_bg_color = egui::Color32::from_rgb(18, 23, 31);
        visuals.window_stroke = egui::Stroke::new(1.0_f32, border_color());
        visuals.widgets.noninteractive.bg_fill = surface_color();
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(33, 40, 52);
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(44, 53, 68);
        visuals.widgets.active.bg_fill = egui::Color32::from_rgb(54, 65, 84);
        visuals.widgets.open.bg_fill = egui::Color32::from_rgb(39, 47, 61);
        visuals.widgets.inactive.fg_stroke.color = text_color();
        visuals.widgets.hovered.fg_stroke.color = egui::Color32::WHITE;
        visuals.widgets.active.fg_stroke.color = egui::Color32::WHITE;
        visuals.selection.bg_fill = accent_color().gamma_multiply(0.32);
        visuals.selection.stroke = egui::Stroke::new(1.0_f32, accent_color());
    }

    visuals.warn_fg_color = warn_color();
    visuals.error_fg_color = error_color();

    let r = egui::epaint::Rounding::same(RADIUS_SM);
    visuals.widgets.noninteractive.rounding = r;
    visuals.widgets.inactive.rounding = r;
    visuals.widgets.active.rounding = r;
    visuals.widgets.hovered.rounding = r;
    visuals.widgets.open.rounding = r;

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.window_margin = egui::epaint::Margin::same(12.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.interact_size = egui::vec2(32.0, 24.0);
    style
        .text_styles
        .get_mut(&egui::TextStyle::Body)
        .expect("body text style")
        .size = 13.0;
    style
        .text_styles
        .get_mut(&egui::TextStyle::Button)
        .expect("button text style")
        .size = 12.5;
    style
        .text_styles
        .get_mut(&egui::TextStyle::Heading)
        .expect("heading text style")
        .size = 20.0;
    style
        .text_styles
        .get_mut(&egui::TextStyle::Small)
        .expect("small text style")
        .size = 11.5;
    style
        .text_styles
        .get_mut(&egui::TextStyle::Monospace)
        .expect("monospace text style")
        .size = 11.5;
    ctx.set_style(style);
}

/// Primary restrained accent (slate-indigo).
pub fn accent_color() -> egui::Color32 {
    if is_light() {
        egui::Color32::from_rgb(59, 91, 219)
    } else {
        egui::Color32::from_rgb(91, 124, 250)
    }
}

/// Semantic success / connected / running color.
pub fn ok_color() -> egui::Color32 {
    if is_light() {
        egui::Color32::from_rgb(26, 127, 55)
    } else {
        egui::Color32::from_rgb(63, 185, 80)
    }
}

/// Semantic warning / connecting / paused color.
pub fn warn_color() -> egui::Color32 {
    if is_light() {
        egui::Color32::from_rgb(154, 103, 0)
    } else {
        egui::Color32::from_rgb(210, 153, 34)
    }
}

/// Semantic error / offline / failed color.
pub fn error_color() -> egui::Color32 {
    if is_light() {
        egui::Color32::from_rgb(207, 34, 46)
    } else {
        egui::Color32::from_rgb(248, 81, 73)
    }
}

/// Semantic informational / neutral highlight color.
pub fn info_color() -> egui::Color32 {
    if is_light() {
        egui::Color32::from_rgb(9, 105, 218)
    } else {
        egui::Color32::from_rgb(88, 166, 255)
    }
}

/// Secondary / muted foreground text.
pub fn muted_fg() -> egui::Color32 {
    if is_light() {
        egui::Color32::from_rgb(95, 107, 122)
    } else {
        egui::Color32::from_rgb(139, 148, 158)
    }
}

/// Primary foreground text.
pub fn text_color() -> egui::Color32 {
    if is_light() {
        egui::Color32::from_rgb(24, 30, 38)
    } else {
        egui::Color32::from_rgb(230, 237, 243)
    }
}

/// Elevated card / table surface background.
pub fn surface_color() -> egui::Color32 {
    if is_light() {
        egui::Color32::from_rgb(255, 255, 255)
    } else {
        egui::Color32::from_rgb(21, 27, 36)
    }
}

/// Subtle hovered surface tint.
pub fn surface_hover_color() -> egui::Color32 {
    if is_light() {
        egui::Color32::from_rgb(243, 246, 250)
    } else {
        egui::Color32::from_rgb(28, 35, 47)
    }
}

/// Sidebar / recessed panel background.
pub fn panel_color() -> egui::Color32 {
    if is_light() {
        egui::Color32::from_rgb(240, 243, 247)
    } else {
        egui::Color32::from_rgb(16, 21, 28)
    }
}

/// Terminal / log recessed viewport background.
pub fn console_bg_color() -> egui::Color32 {
    if is_light() {
        egui::Color32::from_rgb(20, 24, 31)
    } else {
        egui::Color32::from_rgb(10, 13, 18)
    }
}

/// Hairline border color.
pub fn border_color() -> egui::Color32 {
    if is_light() {
        egui::Color32::from_rgb(212, 219, 228)
    } else {
        egui::Color32::from_rgb(38, 47, 63)
    }
}
