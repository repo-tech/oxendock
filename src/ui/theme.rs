// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Design tokens and premium multi-theme palettes for OxenDock.
//!
//! Includes:
//! - Midnight Slate (`Dark`, default)
//! - Slack Aubergine (`Aubergine`, deep plum sidebar + warm accents)
//! - Pacific Ocean (`Ocean`, deep navy-teal + crisp cyan accents)
//! - Daylight Paper (`Light`, crisp neutral light mode)

use crate::state::settings::Theme;
use egui::Color32;
use std::sync::atomic::{AtomicU8, Ordering};

// 0 = Dark (Midnight Slate), 1 = Light (Daylight Paper), 2 = Aubergine (Slack), 3 = Ocean
static ACTIVE_THEME: AtomicU8 = AtomicU8::new(0);

/// Design tokens for spacing and corner radii.
pub const RADIUS_SM: f32 = 5.0;
pub const RADIUS_MD: f32 = 8.0;
pub const RADIUS_LG: f32 = 12.0;
pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_LG: f32 = 16.0;

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub is_light: bool,
    pub window_fill: Color32,
    pub panel_fill: Color32,
    pub surface: Color32,
    pub surface_hover: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub error: Color32,
    pub info: Color32,
    pub console_bg: Color32,
}

pub fn palette_for(theme: Theme) -> ThemePalette {
    match theme {
        Theme::Light => ThemePalette {
            is_light: true,
            window_fill: Color32::from_rgb(245, 247, 250),
            panel_fill: Color32::from_rgb(238, 242, 247),
            surface: Color32::from_rgb(255, 255, 255),
            surface_hover: Color32::from_rgb(242, 245, 250),
            border: Color32::from_rgb(212, 219, 228),
            text: Color32::from_rgb(24, 30, 38),
            muted: Color32::from_rgb(95, 107, 122),
            accent: Color32::from_rgb(59, 91, 219),
            ok: Color32::from_rgb(26, 127, 55),
            warn: Color32::from_rgb(154, 103, 0),
            error: Color32::from_rgb(207, 34, 46),
            info: Color32::from_rgb(9, 105, 218),
            console_bg: Color32::from_rgb(20, 24, 31),
        },
        Theme::Aubergine => ThemePalette {
            is_light: false,
            window_fill: Color32::from_rgb(26, 19, 28),
            panel_fill: Color32::from_rgb(63, 14, 64), // Iconic Slack Aubergine sidebar
            surface: Color32::from_rgb(36, 26, 39),
            surface_hover: Color32::from_rgb(48, 34, 52),
            border: Color32::from_rgb(76, 52, 82),
            text: Color32::from_rgb(242, 236, 244),
            muted: Color32::from_rgb(179, 158, 184),
            accent: Color32::from_rgb(224, 30, 90), // Warm Slack rose-magenta
            ok: Color32::from_rgb(46, 182, 125),    // Slack emerald
            warn: Color32::from_rgb(236, 178, 46),  // Slack amber
            error: Color32::from_rgb(235, 87, 103),
            info: Color32::from_rgb(54, 197, 240), // Slack cyan
            console_bg: Color32::from_rgb(16, 11, 18),
        },
        Theme::Ocean => ThemePalette {
            is_light: false,
            window_fill: Color32::from_rgb(11, 19, 30),
            panel_fill: Color32::from_rgb(14, 26, 41),
            surface: Color32::from_rgb(18, 32, 49),
            surface_hover: Color32::from_rgb(24, 42, 64),
            border: Color32::from_rgb(35, 58, 86),
            text: Color32::from_rgb(228, 240, 248),
            muted: Color32::from_rgb(132, 158, 182),
            accent: Color32::from_rgb(56, 189, 248), // Crisp sky cyan
            ok: Color32::from_rgb(52, 211, 153),
            warn: Color32::from_rgb(251, 191, 36),
            error: Color32::from_rgb(248, 113, 113),
            info: Color32::from_rgb(96, 165, 250),
            console_bg: Color32::from_rgb(8, 14, 22),
        },
        Theme::Dark | Theme::System => ThemePalette {
            is_light: false,
            window_fill: Color32::from_rgb(13, 17, 23),
            panel_fill: Color32::from_rgb(16, 21, 28),
            surface: Color32::from_rgb(21, 27, 36),
            surface_hover: Color32::from_rgb(28, 35, 47),
            border: Color32::from_rgb(38, 47, 63),
            text: Color32::from_rgb(230, 237, 243),
            muted: Color32::from_rgb(139, 148, 158),
            accent: Color32::from_rgb(91, 124, 250),
            ok: Color32::from_rgb(63, 185, 80),
            warn: Color32::from_rgb(210, 153, 34),
            error: Color32::from_rgb(248, 81, 73),
            info: Color32::from_rgb(88, 166, 255),
            console_bg: Color32::from_rgb(10, 13, 18),
        },
    }
}

fn active_palette() -> ThemePalette {
    let id = ACTIVE_THEME.load(Ordering::Relaxed);
    let theme = match id {
        1 => Theme::Light,
        2 => Theme::Aubergine,
        3 => Theme::Ocean,
        _ => Theme::Dark,
    };
    palette_for(theme)
}

/// Apply the selected theme to the egui context.
pub fn apply_theme(ctx: &egui::Context, theme: Theme) {
    let id = match theme {
        Theme::Light => 1,
        Theme::Aubergine => 2,
        Theme::Ocean => 3,
        Theme::Dark | Theme::System => 0,
    };
    ACTIVE_THEME.store(id, Ordering::Relaxed);
    let p = palette_for(theme);

    let mut visuals = if p.is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };

    visuals.window_fill = p.window_fill;
    visuals.panel_fill = p.panel_fill;
    visuals.faint_bg_color = p.surface_hover;
    visuals.extreme_bg_color = p.console_bg;
    visuals.code_bg_color = p.console_bg;
    visuals.window_stroke = egui::Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.bg_fill = p.surface;
    visuals.widgets.inactive.bg_fill = if p.is_light {
        Color32::from_rgb(232, 236, 242)
    } else {
        p.surface_hover
    };
    visuals.widgets.hovered.bg_fill = p.border;
    visuals.widgets.active.bg_fill = p.accent.gamma_multiply(0.45);
    visuals.widgets.open.bg_fill = p.surface_hover;
    visuals.widgets.inactive.fg_stroke.color = p.text;
    visuals.widgets.hovered.fg_stroke.color = if p.is_light { p.text } else { Color32::WHITE };
    visuals.widgets.active.fg_stroke.color = if p.is_light { p.text } else { Color32::WHITE };
    visuals.selection.bg_fill = p.accent.gamma_multiply(0.28);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, p.accent);
    visuals.warn_fg_color = p.warn;
    visuals.error_fg_color = p.error;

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

pub fn accent_color() -> Color32 {
    active_palette().accent
}

pub fn ok_color() -> Color32 {
    active_palette().ok
}

pub fn warn_color() -> Color32 {
    active_palette().warn
}

pub fn error_color() -> Color32 {
    active_palette().error
}

pub fn info_color() -> Color32 {
    active_palette().info
}

pub fn muted_fg() -> Color32 {
    active_palette().muted
}

pub fn text_color() -> Color32 {
    active_palette().text
}

pub fn surface_color() -> Color32 {
    active_palette().surface
}

pub fn surface_hover_color() -> Color32 {
    active_palette().surface_hover
}

pub fn panel_color() -> Color32 {
    active_palette().panel_fill
}

pub fn console_bg_color() -> Color32 {
    active_palette().console_bg
}

pub fn border_color() -> Color32 {
    active_palette().border
}
