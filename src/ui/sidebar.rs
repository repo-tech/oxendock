//! Persistent workspace navigation.

use crate::runtime::events::Command;
use crate::state::app_state::{AppState, EngineStatus, Page};
use crate::ui::theme;
use tokio::sync::mpsc;

pub fn render_sidebar(
    ui: &mut egui::Ui,
    state: &AppState,
    _command_tx: &mpsc::UnboundedSender<Command>,
) -> Option<Page> {
    let mut selected = None;

    egui::Frame::none()
        .fill(theme::panel_color())
        .inner_margin(egui::Margin::symmetric(10.0, 12.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                draw_brand_mark(ui, 36.0);
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("OXENDOCK")
                            .strong()
                            .size(14.0)
                            .color(theme::text_color()),
                    );
                    ui.label(
                        egui::RichText::new("Workspace")
                            .small()
                            .color(theme::muted_fg()),
                    );
                });
            });

            ui.add_space(18.0);
            ui.label(
                egui::RichText::new("WORKSPACE")
                    .small()
                    .strong()
                    .color(theme::muted_fg()),
            );
            ui.add_space(5.0);

            egui::ScrollArea::vertical()
                .id_salt("sidebar-scroll")
                .show(ui, |ui| {
                    for page in Page::all() {
                        let active = state.page == page;
                        let response = ui
                            .add_sized(
                                [ui.available_width(), 38.0],
                                egui::Button::new(
                                    egui::RichText::new(format!(
                                        "{}  {}",
                                        page_icon(page),
                                        page.title()
                                    ))
                                    .size(14.0)
                                    .color(if active {
                                        theme::text_color()
                                    } else {
                                        theme::muted_fg()
                                    }),
                                )
                                .fill(if active {
                                    theme::accent_color().gamma_multiply(0.20)
                                } else {
                                    egui::Color32::TRANSPARENT
                                })
                                .rounding(egui::Rounding::same(8.0))
                                .stroke(if active {
                                    egui::Stroke::new(
                                        1.0_f32,
                                        theme::accent_color().gamma_multiply(0.35),
                                    )
                                } else {
                                    egui::Stroke::NONE
                                }),
                            )
                            .on_hover_text(page.title());

                        if response.clicked() {
                            selected = Some(page);
                        }
                    }
                });

            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.add_space(8.0);
                let (color, label) = match &state.engine_status {
                    EngineStatus::Connected => (theme::ok_color(), "Docker connected"),
                    EngineStatus::Connecting => (theme::warn_color(), "Connecting"),
                    EngineStatus::Disconnected(_) => (theme::error_color(), "Docker offline"),
                    EngineStatus::Degraded => (theme::warn_color(), "Engine degraded"),
                    EngineStatus::NotConfigured => (theme::muted_fg(), "Engine idle"),
                };
                egui::Frame::none()
                    .fill(theme::surface_color())
                    .stroke(egui::Stroke::new(1.0_f32, theme::border_color()))
                    .rounding(egui::Rounding::same(8.0))
                    .inner_margin(egui::Margin::symmetric(9.0, 7.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.painter().circle_filled(
                                ui.cursor().min + egui::vec2(5.0, 9.0),
                                4.0,
                                color,
                            );
                            ui.add_space(12.0);
                            ui.label(
                                egui::RichText::new(label)
                                    .small()
                                    .strong()
                                    .color(theme::text_color()),
                            );
                        });
                    });
            });
        });

    selected
}

fn page_icon(page: Page) -> &'static str {
    match page {
        Page::Dashboard => "◫",
        Page::Containers => "▣",
        Page::LocalImages => "▤",
        Page::CloudHub => "◎",
        Page::Volumes => "◉",
        Page::Settings => "⚙",
    }
}

fn draw_brand_mark(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        egui::Rounding::same(9.0),
        egui::Color32::from_rgb(21, 25, 35),
    );
    let s = size / 128.0;
    painter.rect_filled(
        egui::Rect::from_min_size(
            rect.min + egui::vec2(28.0 * s, 34.0 * s),
            egui::vec2(72.0 * s, 14.0 * s),
        ),
        0.0,
        theme::accent_color(),
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            rect.min + egui::vec2(28.0 * s, 34.0 * s),
            egui::vec2(14.0 * s, 66.0 * s),
        ),
        0.0,
        theme::accent_color(),
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            rect.min + egui::vec2(52.0 * s, 48.0 * s),
            egui::vec2(48.0 * s, 46.0 * s),
        ),
        0.0,
        egui::Color32::from_rgb(157, 167, 255),
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            rect.min + egui::vec2(66.0 * s, 62.0 * s),
            egui::vec2(20.0 * s, 18.0 * s),
        ),
        0.0,
        egui::Color32::from_rgb(21, 25, 35),
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            rect.min + egui::vec2(86.0 * s, 28.0 * s),
            egui::vec2(14.0 * s, 14.0 * s),
        ),
        0.0,
        theme::ok_color(),
    );
}
