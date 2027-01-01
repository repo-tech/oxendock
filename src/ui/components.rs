// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Reusable native egui component kit for OxenDock.

use crate::docker::connection::StructuredError;
use crate::docker::images::ImageTransferState;
use crate::state::app_state::{ConfirmAction, NotificationLevel};
use crate::system::disk::format_bytes;
use crate::ui::theme;
use std::collections::VecDeque;

/// Consistent page header with title, concise subtitle, and optional right-aligned actions.
pub fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    page_header_with_actions(ui, title, subtitle, |_| {});
}

pub fn page_header_with_actions(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    actions: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                egui::RichText::new(title)
                    .strong()
                    .size(20.0)
                    .color(theme::text_color()),
            );
            ui.label(
                egui::RichText::new(subtitle)
                    .small()
                    .color(theme::muted_fg()),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions);
    });
    ui.add_space(10.0);
}

/// Compact pill badge with a colored status dot.
pub fn status_badge(ui: &mut egui::Ui, label: &str, color: egui::Color32) {
    egui::Frame::none()
        .fill(color.gamma_multiply(0.14))
        .inner_margin(egui::Margin::symmetric(8.0, 3.0))
        .rounding(egui::Rounding::same(theme::RADIUS_SM))
        .stroke(egui::Stroke::new(1.0_f32, color.gamma_multiply(0.35)))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let (dot_rect, _) =
                    ui.allocate_exact_size(egui::vec2(6.0, 6.0), egui::Sense::hover());
                ui.painter().circle_filled(dot_rect.center(), 3.0, color);
                ui.label(egui::RichText::new(label).size(10.5).strong().color(color));
            });
        });
}

/// Clean bordered card surface.
pub fn surface(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(theme::surface_color())
        .stroke(egui::Stroke::new(1.0_f32, theme::border_color()))
        .rounding(egui::Rounding::same(theme::RADIUS_MD))
        .inner_margin(egui::Margin::same(12.0))
        .show(ui, add_contents);
}

/// Compact, uniform-height KPI metric card with subtle top/left accent hairline.
pub fn metric_card(
    ui: &mut egui::Ui,
    title: &str,
    value: &str,
    detail: &str,
    accent: egui::Color32,
) {
    let response = egui::Frame::none()
        .fill(theme::surface_color())
        .stroke(egui::Stroke::new(1.0_f32, theme::border_color()))
        .rounding(egui::Rounding::same(theme::RADIUS_MD))
        .inner_margin(egui::Margin::symmetric(12.0, 10.0))
        .show(ui, |ui| {
            ui.set_min_height(56.0);
            ui.set_width(ui.available_width());
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(
                    egui::RichText::new(title.to_uppercase())
                        .size(10.0)
                        .strong()
                        .color(theme::muted_fg()),
                );
                ui.label(
                    egui::RichText::new(value)
                        .strong()
                        .size(22.0)
                        .color(theme::text_color()),
                );
                ui.label(
                    egui::RichText::new(detail)
                        .size(11.0)
                        .color(accent.gamma_multiply(0.95)),
                );
            });
        });
    let bar = egui::Rect::from_min_size(
        response.response.rect.min + egui::vec2(0.0, 10.0),
        egui::vec2(3.0, (response.response.rect.height() - 20.0).max(8.0)),
    );
    ui.painter().rect_filled(bar, 1.5, accent);
}

/// Search box with an inline clear button.
pub fn search_field(ui: &mut egui::Ui, query: &mut String, hint: &str, width: f32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.add(
            egui::TextEdit::singleline(query)
                .desired_width(width)
                .hint_text(hint),
        );
        if !query.is_empty() && ui.small_button("×").on_hover_text("Clear search").clicked() {
            query.clear();
        }
    });
}

/// Toggleable filter chip.
pub fn filter_chip(ui: &mut egui::Ui, label: &str, active: bool) -> bool {
    let fill = if active {
        theme::accent_color().gamma_multiply(0.20)
    } else {
        egui::Color32::TRANSPARENT
    };
    let stroke = if active {
        egui::Stroke::new(1.0_f32, theme::accent_color().gamma_multiply(0.55))
    } else {
        egui::Stroke::new(1.0_f32, theme::border_color())
    };
    let text_col = if active {
        theme::text_color()
    } else {
        theme::muted_fg()
    };
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(11.5).color(text_col))
            .fill(fill)
            .stroke(stroke)
            .rounding(egui::Rounding::same(theme::RADIUS_SM)),
    )
    .clicked()
}

/// Key-value row for inspect/details views.
pub fn kv_row(ui: &mut egui::Ui, key: &str, value: &str) {
    ui.label(egui::RichText::new(key).small().color(theme::muted_fg()));
    ui.label(
        egui::RichText::new(if value.is_empty() { "-" } else { value })
            .small()
            .monospace()
            .color(theme::text_color()),
    );
    ui.end_row();
}

/// Loading indicator panel (avoids 60 FPS repaint spin under software rendering).
pub fn loading_state(ui: &mut egui::Ui, label: &str) {
    surface(ui, |ui| {
        ui.horizontal(|ui| {
            status_badge(ui, "LOADING", theme::info_color());
            ui.label(egui::RichText::new(label).small().color(theme::muted_fg()));
        });
    });
}

/// Honest empty state with optional call-to-action button.
pub fn empty_state(
    ui: &mut egui::Ui,
    title: &str,
    description: &str,
    action_label: Option<&str>,
    action_clicked: &mut bool,
) {
    surface(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(14.0);
            ui.label(
                egui::RichText::new(title)
                    .strong()
                    .size(15.0)
                    .color(theme::text_color()),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(description)
                    .small()
                    .color(theme::muted_fg()),
            );
            if let Some(action_label) = action_label {
                ui.add_space(10.0);
                if ui.button(action_label).clicked() {
                    *action_clicked = true;
                }
            }
            ui.add_space(14.0);
        });
    });
}

/// Structured error panel showing what happened, why, suggested action, and retry.
pub fn error_state(ui: &mut egui::Ui, error: &StructuredError, on_retry: impl FnOnce()) {
    egui::Frame::none()
        .fill(theme::error_color().gamma_multiply(0.08))
        .stroke(egui::Stroke::new(
            1.0_f32,
            theme::error_color().gamma_multiply(0.35),
        ))
        .rounding(egui::Rounding::same(theme::RADIUS_MD))
        .inner_margin(egui::Margin::same(12.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(&error.title)
                            .strong()
                            .color(theme::error_color()),
                    );
                    ui.label(
                        egui::RichText::new(&error.what_happened)
                            .small()
                            .color(theme::text_color()),
                    );
                    ui.label(
                        egui::RichText::new(format!("Why: {}", error.likely_cause))
                            .small()
                            .color(theme::muted_fg()),
                    );
                    ui.label(
                        egui::RichText::new(format!("Next step: {}", error.suggested_action))
                            .small()
                            .color(theme::text_color()),
                    );
                });
                if error.retryable {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Retry").clicked() {
                            on_retry();
                        }
                    });
                }
            });
        });
}

/// Compact dismissible notification toast banner.
pub fn toast_banner(
    ui: &mut egui::Ui,
    level: NotificationLevel,
    message: &str,
    dismissed: &mut bool,
) {
    let color = match level {
        NotificationLevel::Info => theme::info_color(),
        NotificationLevel::Success => theme::ok_color(),
        NotificationLevel::Warning => theme::warn_color(),
        NotificationLevel::Error => theme::error_color(),
    };
    egui::Frame::none()
        .fill(color.gamma_multiply(0.11))
        .stroke(egui::Stroke::new(1.0_f32, color.gamma_multiply(0.38)))
        .rounding(egui::Rounding::same(theme::RADIUS_SM))
        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(message)
                        .small()
                        .color(theme::text_color()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Dismiss").clicked() {
                        *dismissed = true;
                    }
                });
            });
        });
}

/// Lightweight Painter sparkline chart for CPU/memory history (no plot dependency).
pub fn sparkline_chart(
    ui: &mut egui::Ui,
    samples: &VecDeque<f32>,
    max_value: f32,
    height: f32,
    color: egui::Color32,
    label: &str,
) {
    let desired = egui::vec2(ui.available_width().max(80.0), height);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, theme::RADIUS_SM, theme::panel_color());
    painter.rect_stroke(
        rect,
        theme::RADIUS_SM,
        egui::Stroke::new(1.0_f32, theme::border_color()),
    );

    // Subtle mid gridline.
    let mid_y = rect.center().y;
    painter.line_segment(
        [
            egui::pos2(rect.left() + 4.0, mid_y),
            egui::pos2(rect.right() - 4.0, mid_y),
        ],
        egui::Stroke::new(0.5_f32, theme::border_color()),
    );

    if samples.len() >= 2 && max_value > 0.0 {
        let pad_x = 4.0;
        let pad_y = 6.0;
        let w = (rect.width() - pad_x * 2.0).max(1.0);
        let h = (rect.height() - pad_y * 2.0).max(1.0);
        let step = w / (samples.len() - 1).max(1) as f32;

        let points: Vec<egui::Pos2> = samples
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let norm = (*v / max_value).clamp(0.0, 1.0);
                egui::pos2(
                    rect.left() + pad_x + i as f32 * step,
                    rect.bottom() - pad_y - norm * h,
                )
            })
            .collect();

        // Area fill under the line.
        let mut mesh_pts = points.clone();
        if let (Some(first), Some(last)) = (points.first().copied(), points.last().copied()) {
            mesh_pts.push(egui::pos2(last.x, rect.bottom() - 2.0));
            mesh_pts.push(egui::pos2(first.x, rect.bottom() - 2.0));
            painter.add(egui::Shape::convex_polygon(
                mesh_pts,
                color.gamma_multiply(0.12),
                egui::Stroke::NONE,
            ));
        }

        painter.add(egui::Shape::line(points, egui::Stroke::new(1.5_f32, color)));
    }

    if !label.is_empty() {
        painter.text(
            rect.left_top() + egui::vec2(7.0, 4.0),
            egui::Align2::LEFT_TOP,
            label,
            egui::FontId::proportional(10.0),
            theme::muted_fg(),
        );
    }
}

/// Real image pull/push progress panel displaying only engine-reported layer bytes.
pub fn progress_panel(
    ui: &mut egui::Ui,
    transfer: &ImageTransferState,
    on_cancel: impl FnOnce(),
    on_retry: impl FnOnce(),
) {
    surface(ui, |ui| {
        ui.horizontal(|ui| {
            if transfer.active {
                status_badge(ui, "ACTIVE", theme::info_color());
            }
            ui.label(
                egui::RichText::new(format!("{} {}", transfer.operation, transfer.reference))
                    .strong(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if transfer.active && ui.small_button("Cancel").clicked() {
                    on_cancel();
                }
                if !transfer.active
                    && transfer.error.is_some()
                    && ui.small_button("Retry").clicked()
                {
                    on_retry();
                }
                if let Some((cur, tot)) = transfer.aggregate_real_bytes() {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} / {}",
                            format_bytes(cur),
                            format_bytes(tot)
                        ))
                        .small()
                        .monospace()
                        .color(theme::muted_fg()),
                    );
                }
            });
        });

        ui.add_space(4.0);
        if let Some((cur, tot)) = transfer.aggregate_real_bytes() {
            let ratio = (cur as f64 / tot as f64).clamp(0.0, 1.0) as f32;
            ui.add(
                egui::ProgressBar::new(ratio)
                    .show_percentage()
                    .fill(theme::accent_color()),
            );
        } else {
            ui.label(
                egui::RichText::new(&transfer.last_status)
                    .small()
                    .monospace()
                    .color(theme::muted_fg()),
            );
        }

        if let Some(err) = &transfer.error {
            ui.label(egui::RichText::new(err).small().color(theme::error_color()));
        }

        if !transfer.layer_order.is_empty() {
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .id_salt("transfer-layers-scroll")
                .max_height(130.0)
                .show(ui, |ui| {
                    for layer_id in &transfer.layer_order {
                        if let Some(layer) = transfer.layers.get(layer_id) {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(&layer.id)
                                        .small()
                                        .monospace()
                                        .color(theme::muted_fg()),
                                );
                                if let Some(frac) = layer.real_fraction() {
                                    ui.add(
                                        egui::ProgressBar::new(frac)
                                            .desired_width(120.0)
                                            .desired_height(10.0)
                                            .fill(theme::info_color()),
                                    );
                                }
                                ui.label(
                                    egui::RichText::new(&layer.status)
                                        .small()
                                        .color(theme::text_color()),
                                );
                            });
                        }
                    }
                });
        }
    });
}

/// Modal confirmation dialog for destructive operations.
pub fn render_confirm_dialog(ctx: &egui::Context, action: &ConfirmAction) -> Option<bool> {
    let mut decision = None;
    egui::Window::new(action.title())
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .fixed_size(egui::vec2(420.0, 120.0))
        .show(ctx, |ui| {
            ui.label(egui::RichText::new(action.description()).color(theme::text_color()));
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(action.confirm_label())
                                    .color(egui::Color32::WHITE)
                                    .strong(),
                            )
                            .fill(theme::error_color()),
                        )
                        .clicked()
                    {
                        decision = Some(true);
                    }
                    if ui.button("Cancel").clicked() {
                        decision = Some(false);
                    }
                });
            });
        });
    decision
}
