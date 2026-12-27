use crate::ui::theme;

pub fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(title)
                    .strong()
                    .size(24.0)
                    .color(theme::text_color()),
            );
            ui.label(
                egui::RichText::new(subtitle)
                    .small()
                    .color(theme::muted_fg()),
            );
        });
    });
    ui.add_space(12.0);
}

pub fn status_badge(ui: &mut egui::Ui, label: &str, color: egui::Color32) {
    egui::Frame::none()
        .fill(color.gamma_multiply(0.16))
        .inner_margin(egui::Margin::symmetric(9.0, 5.0))
        .rounding(egui::Rounding::same(999.0))
        .stroke(egui::Stroke::new(1.0_f32, color.gamma_multiply(0.35)))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(label).small().strong().color(color));
        });
}

pub fn surface(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(theme::surface_color())
        .stroke(egui::Stroke::new(1.0_f32, theme::border_color()))
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, add_contents);
}

pub fn metric_card(
    ui: &mut egui::Ui,
    title: &str,
    value: &str,
    detail: &str,
    accent: egui::Color32,
) {
    egui::Frame::none()
        .fill(theme::surface_color())
        .stroke(egui::Stroke::new(1.0_f32, theme::border_color()))
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(14.0, 12.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(title).small().color(theme::muted_fg()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::Frame::none()
                        .fill(accent.gamma_multiply(0.18))
                        .rounding(egui::Rounding::same(999.0))
                        .inner_margin(egui::Margin::symmetric(7.0, 3.0))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("LIVE").small().strong().color(accent));
                        });
                });
            });
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(value)
                    .strong()
                    .size(21.0)
                    .color(theme::text_color()),
            );
            ui.add_space(3.0);
            ui.label(egui::RichText::new(detail).small().color(theme::muted_fg()));
        });
}

pub fn empty_state(
    ui: &mut egui::Ui,
    title: &str,
    description: &str,
    action_label: Option<&str>,
    action_clicked: &mut bool,
) {
    egui::Frame::none()
        .fill(theme::surface_color())
        .stroke(egui::Stroke::new(1.0_f32, theme::border_color()))
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::same(28.0))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(title)
                        .strong()
                        .size(18.0)
                        .color(theme::text_color()),
                );
                ui.add_space(5.0);
                ui.label(
                    egui::RichText::new(description)
                        .small()
                        .color(theme::muted_fg()),
                );
                if let Some(action_label) = action_label {
                    ui.add_space(12.0);
                    if ui.button(action_label).clicked() {
                        *action_clicked = true;
                    }
                }
                ui.add_space(10.0);
            });
        });
}
