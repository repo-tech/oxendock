//! Persistent left sidebar navigation.

use crate::state::app_state::{AppState, Page};
use crate::ui::theme;
use tokio::sync::mpsc;

use crate::runtime::events::Command;

/// Render the sidebar and return the page the user selected (if any).
pub fn render_sidebar(
    ui: &mut egui::Ui,
    state: &AppState,
    _command_tx: &mpsc::UnboundedSender<Command>,
) -> Option<Page> {
    let mut selected = None;

    ui.vertical(|ui| {
        ui.add_space(8.0);

        // Brand header.
        egui::Frame::none()
            .inner_margin(egui::Margin::same(12.0))
            .fill(egui::Color32::from_rgb(22, 24, 28))
            .show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                    ui.add_space(4.0);
                    draw_brand_mark(ui, 48.0);
                    ui.label(
                        egui::RichText::new("OXENDOCK")
                            .strong()
                            .small()
                            .color(theme::accent_color()),
                    );
                    ui.label(
                        egui::RichText::new("Native Power. Minimal Footprint.")
                            .small()
                            .color(theme::muted_fg()),
                    );
                    ui.add_space(8.0);
                });
            });

        ui.add_space(6.0);

        egui::ScrollArea::vertical()
            .id_salt("sidebar-scroll")
            .show(ui, |ui| {
                for page in Page::all() {
                    let is_selected = state.page == page;
                    let icon = page_icon(page);

                    let response = ui
                        .selectable_label(
                            is_selected,
                            egui::RichText::new(format!("{}  {}", icon, page.title())).size(14.0),
                        )
                        .on_hover_text(page.title());

                    if is_selected {
                        // Paint an accent strip so the active page is obvious.
                        let rect = response.rect;
                        ui.painter().rect_filled(
                            rect.shrink(0.0),
                            0.0,
                            theme::accent_color().linear_multiply(0.10),
                        );
                        ui.painter().line_segment(
                            [rect.left_top(), rect.right_top()],
                            egui::Stroke::new(2.0_f32, theme::accent_color()),
                        );
                    }

                    if response.clicked() {
                        selected = Some(page);
                    }
                }
            });
    });

    selected
}

/// Small monochrome icon prefix for each navigation entry (drawn as text so no
/// image dependency is needed).
fn page_icon(page: Page) -> &'static str {
    match page {
        Page::Dashboard => "\u{1f4ca}",   // 📊
        Page::Containers => "\u{1f9f9}",  // 🧿 (shipping container-ish)
        Page::LocalImages => "\u{1f4c2}", // 💂 no... use picture
        Page::CloudHub => "\u{1f310}",    // 🌐
        Page::Volumes => "\u{1f4bd}",     // 💾
        Page::Settings => "\u{2699}",     // ⚙
    }
}

fn draw_brand_mark(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        egui::Rounding::same(size * 0.22),
        egui::Color32::from_rgb(21, 25, 35),
    );
    let accent = egui::Color32::from_rgb(108, 123, 255);
    let light = egui::Color32::from_rgb(157, 167, 255);
    let green = egui::Color32::from_rgb(97, 208, 149);
    let s = size / 128.0;
    painter.rect_filled(
        egui::Rect::from_min_size(
            rect.min + egui::vec2(28.0 * s, 34.0 * s),
            egui::vec2(72.0 * s, 14.0 * s),
        ),
        0.0,
        accent,
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            rect.min + egui::vec2(28.0 * s, 34.0 * s),
            egui::vec2(14.0 * s, 66.0 * s),
        ),
        0.0,
        accent,
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            rect.min + egui::vec2(52.0 * s, 48.0 * s),
            egui::vec2(48.0 * s, 46.0 * s),
        ),
        0.0,
        light,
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
        green,
    );
}
