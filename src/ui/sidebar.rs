// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Compact, collapsible grouped navigation sidebar with native vector icons.

use crate::daemon::DaemonStatus;
use crate::state::app_state::{AppState, EngineStatus, NavGroup, Page};
use crate::ui::icons::{self, Icon};
use crate::ui::theme;

pub fn render_sidebar(ui: &mut egui::Ui, state: &mut AppState) -> Option<Page> {
    let mut selected = None;
    let collapsed = state.sidebar_collapsed;

    egui::Frame::none()
        .fill(theme::panel_color())
        .stroke(egui::Stroke::new(1.0_f32, theme::border_color()))
        .inner_margin(egui::Margin::symmetric(
            if collapsed { 6.0 } else { 10.0 },
            10.0,
        ))
        .show(ui, |ui| {
            // Header: brand mark + collapse toggle
            ui.horizontal(|ui| {
                if collapsed {
                    ui.vertical_centered(|ui| {
                        draw_brand_mark(ui, 26.0);
                        ui.add_space(4.0);
                        if ui
                            .small_button("»")
                            .on_hover_text("Expand sidebar")
                            .clicked()
                        {
                            state.sidebar_collapsed = false;
                            state.settings.sidebar_collapsed = false;
                            let _ = state.settings.save();
                        }
                    });
                } else {
                    draw_brand_mark(ui, 26.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(
                            egui::RichText::new("OXENDOCK")
                                .strong()
                                .size(13.0)
                                .color(theme::text_color()),
                        );
                        ui.label(
                            egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .size(10.0)
                                .color(theme::muted_fg()),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button("«")
                            .on_hover_text("Collapse sidebar")
                            .clicked()
                        {
                            state.sidebar_collapsed = true;
                            state.settings.sidebar_collapsed = true;
                            let _ = state.settings.save();
                        }
                    });
                }
            });

            ui.add_space(10.0);

            egui::ScrollArea::vertical()
                .id_salt("sidebar-nav-scroll")
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let mut last_group: Option<NavGroup> = None;
                    for page in Page::all() {
                        let group = page.group();
                        if last_group != Some(group) {
                            if last_group.is_some() {
                                ui.add_space(8.0);
                            }
                            if !collapsed {
                                ui.label(
                                    egui::RichText::new(group.label())
                                        .size(9.5)
                                        .strong()
                                        .color(theme::muted_fg()),
                                );
                                ui.add_space(2.0);
                            } else if last_group.is_some() {
                                ui.separator();
                            }
                            last_group = Some(group);
                        }

                        let active = state.page == page;
                        let icon = page_icon(page);
                        let tooltip = if page.shortcut_hint().is_empty() {
                            page.title().to_string()
                        } else {
                            format!("{} ({})", page.title(), page.shortcut_hint())
                        };

                        let row_w = ui.available_width();
                        let row_h = 28.0;
                        let (rect, resp) =
                            ui.allocate_exact_size(egui::vec2(row_w, row_h), egui::Sense::click());
                        let hovered = resp.hovered();
                        let resp = resp.on_hover_text(tooltip);

                        if active {
                            ui.painter().rect_filled(
                                rect,
                                egui::Rounding::same(theme::RADIUS_SM),
                                theme::accent_color().gamma_multiply(0.18),
                            );
                            ui.painter().rect_stroke(
                                rect,
                                egui::Rounding::same(theme::RADIUS_SM),
                                egui::Stroke::new(
                                    1.0_f32,
                                    theme::accent_color().gamma_multiply(0.40),
                                ),
                            );
                            let indicator = egui::Rect::from_min_size(
                                rect.min + egui::vec2(0.0, 5.0),
                                egui::vec2(2.5, rect.height() - 10.0),
                            );
                            ui.painter()
                                .rect_filled(indicator, 1.5, theme::accent_color());
                        } else if hovered {
                            ui.painter().rect_filled(
                                rect,
                                egui::Rounding::same(theme::RADIUS_SM),
                                theme::surface_hover_color(),
                            );
                        }

                        let fg = if active || hovered {
                            theme::text_color()
                        } else {
                            theme::muted_fg()
                        };

                        if collapsed {
                            let icon_rect =
                                egui::Rect::from_center_size(rect.center(), egui::vec2(15.0, 15.0));
                            icons::paint(ui.painter(), icon_rect, icon, fg);
                        } else {
                            let icon_rect = egui::Rect::from_center_size(
                                egui::pos2(rect.left() + 16.0, rect.center().y),
                                egui::vec2(14.0, 14.0),
                            );
                            icons::paint(
                                ui.painter(),
                                icon_rect,
                                icon,
                                if active { theme::accent_color() } else { fg },
                            );
                            ui.painter().text(
                                egui::pos2(rect.left() + 31.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                page.title(),
                                egui::FontId::proportional(12.5),
                                fg,
                            );
                        }

                        if resp.clicked() {
                            selected = Some(page);
                        }
                    }
                });

            // Footer: independent Engine & Daemon indicators
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                let (e_color, e_label) = match &state.engine_status {
                    EngineStatus::Connected => (theme::ok_color(), "Engine: Connected"),
                    EngineStatus::Connecting => (theme::warn_color(), "Engine: Connecting"),
                    EngineStatus::Recovering => (theme::warn_color(), "Engine: Recovering"),
                    EngineStatus::Degraded => (theme::warn_color(), "Engine: Degraded"),
                    EngineStatus::Unavailable => (theme::error_color(), "Engine: Unavailable"),
                    EngineStatus::Disconnected(_) => (theme::error_color(), "Engine: Offline"),
                    EngineStatus::NotConfigured => (theme::muted_fg(), "Engine: Idle"),
                };
                let (d_color, d_label) = match &state.daemon_status {
                    DaemonStatus::Connected => (theme::ok_color(), "Daemon: Running"),
                    DaemonStatus::Connecting => (theme::warn_color(), "Daemon: Starting"),
                    DaemonStatus::Disconnected => (theme::muted_fg(), "Daemon: Stopped"),
                    DaemonStatus::Error(_) => (theme::error_color(), "Daemon: Error"),
                };

                if collapsed {
                    ui.vertical_centered(|ui| {
                        let (d_rect, _) =
                            ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                        ui.painter().circle_filled(d_rect.center(), 4.0, d_color);
                        ui.allocate_space(egui::vec2(1.0, 2.0));
                        let (e_rect, _) =
                            ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                        ui.painter().circle_filled(e_rect.center(), 4.0, e_color);
                    });
                } else {
                    egui::Frame::none()
                        .fill(theme::surface_color())
                        .stroke(egui::Stroke::new(1.0_f32, theme::border_color()))
                        .rounding(egui::Rounding::same(theme::RADIUS_SM))
                        .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            status_dot_line(ui, e_color, e_label);
                            status_dot_line(ui, d_color, d_label);
                        });
                }
            });
        });

    selected
}

fn status_dot_line(ui: &mut egui::Ui, color: egui::Color32, label: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 3.5, color);
        ui.label(
            egui::RichText::new(label)
                .size(11.0)
                .color(theme::text_color()),
        );
    });
}

fn page_icon(page: Page) -> Icon {
    match page {
        Page::Dashboard => Icon::Dashboard,
        Page::Containers => Icon::Containers,
        Page::LocalImages => Icon::Images,
        Page::Volumes => Icon::Volumes,
        Page::Networks => Icon::Networks,
        Page::Compose => Icon::Compose,
        Page::Registries => Icon::Registries,
        Page::CloudHub => Icon::CloudHub,
        Page::OxenAi => Icon::OxenAi,
        Page::CommandCenter => Icon::CommandCenter,
        Page::ResourceMonitor => Icon::Resources,
        Page::Diagnostics => Icon::Diagnostics,
        Page::Settings => Icon::Settings,
    }
}

fn draw_brand_mark(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        egui::Rounding::same(6.0),
        egui::Color32::from_rgb(20, 26, 36),
    );
    let s = size / 128.0;
    painter.rect_filled(
        egui::Rect::from_min_size(
            rect.min + egui::vec2(26.0 * s, 32.0 * s),
            egui::vec2(76.0 * s, 14.0 * s),
        ),
        0.0,
        theme::accent_color(),
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            rect.min + egui::vec2(26.0 * s, 32.0 * s),
            egui::vec2(14.0 * s, 68.0 * s),
        ),
        0.0,
        theme::accent_color(),
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            rect.min + egui::vec2(50.0 * s, 48.0 * s),
            egui::vec2(50.0 * s, 48.0 * s),
        ),
        0.0,
        egui::Color32::from_rgb(154, 174, 255),
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            rect.min + egui::vec2(65.0 * s, 63.0 * s),
            egui::vec2(20.0 * s, 18.0 * s),
        ),
        0.0,
        egui::Color32::from_rgb(20, 26, 36),
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            rect.min + egui::vec2(86.0 * s, 26.0 * s),
            egui::vec2(16.0 * s, 16.0 * s),
        ),
        0.0,
        theme::ok_color(),
    );
}
