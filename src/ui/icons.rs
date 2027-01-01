// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Native vector icon system rendered via `egui::Painter`.
//!
//! Provides crisp, uniform-stroke geometric icons at any DPI without external
//! icon fonts or random Unicode symbols.

use egui::{Color32, Pos2, Rect, Rounding, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Dashboard,
    Containers,
    Images,
    Volumes,
    Networks,
    Compose,
    Registries,
    CloudHub,
    OxenAi,
    CommandCenter,
    Resources,
    Diagnostics,
    Settings,
    Search,
    Bell,
    Terminal,
    Logs,
    Play,
    Stop,
    Restart,
    Pause,
    Trash,
    Copy,
    Pull,
    Push,
    Connect,
    Disconnect,
    Folder,
    File,
    Plus,
    Close,
    ChevronLeft,
    ChevronRight,
    Refresh,
}

/// Paint an icon into `rect` with the given `color`.
pub fn paint(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let stroke = Stroke::new(1.4_f32, color);
    let c = rect.center();
    let r = (rect.width().min(rect.height()) * 0.42).max(3.0);

    match icon {
        Icon::Dashboard => {
            let g = r * 0.88;
            let q = g * 0.42;
            let boxes = [
                Rect::from_min_max(
                    Pos2::new(c.x - g, c.y - g),
                    Pos2::new(c.x - g + q * 2.0, c.y - g + q * 2.0),
                ),
                Rect::from_min_max(
                    Pos2::new(c.x + g - q * 2.0, c.y - g),
                    Pos2::new(c.x + g, c.y - g + q * 2.0),
                ),
                Rect::from_min_max(
                    Pos2::new(c.x - g, c.y + g - q * 2.0),
                    Pos2::new(c.x - g + q * 2.0, c.y + g),
                ),
                Rect::from_min_max(
                    Pos2::new(c.x + g - q * 2.0, c.y + g - q * 2.0),
                    Pos2::new(c.x + g, c.y + g),
                ),
            ];
            for b in boxes {
                painter.rect_stroke(b, Rounding::same(1.5), stroke);
            }
        }
        Icon::Containers => {
            let box_r = Rect::from_center_size(c, Vec2::splat(r * 1.7));
            painter.rect_stroke(box_r, Rounding::same(2.0), stroke);
            painter.line_segment(
                [Pos2::new(box_r.left(), c.y), Pos2::new(box_r.right(), c.y)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x, box_r.top()), Pos2::new(c.x, box_r.bottom())],
                stroke,
            );
        }
        Icon::Images => {
            let w = r * 1.65;
            let h = r * 0.52;
            for dy in [-r * 0.55, 0.0, r * 0.55] {
                let b = Rect::from_center_size(Pos2::new(c.x, c.y + dy), Vec2::new(w, h));
                painter.rect_stroke(b, Rounding::same(1.5), stroke);
            }
        }
        Icon::Volumes => {
            let w = r * 1.45;
            let top = c.y - r * 0.55;
            let bot = c.y + r * 0.55;
            painter.rect_stroke(
                Rect::from_min_max(Pos2::new(c.x - w * 0.5, top), Pos2::new(c.x + w * 0.5, bot)),
                Rounding::same(3.0),
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - w * 0.5, c.y - r * 0.12),
                    Pos2::new(c.x + w * 0.5, c.y - r * 0.12),
                ],
                stroke,
            );
        }
        Icon::Networks => {
            let top = Pos2::new(c.x, c.y - r * 0.65);
            let bl = Pos2::new(c.x - r * 0.65, c.y + r * 0.55);
            let br = Pos2::new(c.x + r * 0.65, c.y + r * 0.55);
            painter.line_segment([top, bl], stroke);
            painter.line_segment([top, br], stroke);
            painter.line_segment([bl, br], stroke);
            for p in [top, bl, br] {
                painter.circle_filled(p, 2.2, color);
            }
        }
        Icon::Compose => {
            let pts = (0..6)
                .map(|i| {
                    let a = (i as f32) * std::f32::consts::FRAC_PI_3 - std::f32::consts::FRAC_PI_6;
                    Pos2::new(c.x + r * 0.9 * a.cos(), c.y + r * 0.9 * a.sin())
                })
                .collect::<Vec<_>>();
            painter.add(egui::Shape::closed_line(pts, stroke));
            painter.circle_stroke(c, r * 0.3, stroke);
        }
        Icon::Registries => {
            painter.circle_stroke(Pos2::new(c.x - r * 0.35, c.y), r * 0.42, stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.08, c.y),
                    Pos2::new(c.x + r * 0.85, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.58, c.y),
                    Pos2::new(c.x + r * 0.58, c.y + r * 0.35),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.85, c.y),
                    Pos2::new(c.x + r * 0.85, c.y + r * 0.35),
                ],
                stroke,
            );
        }
        Icon::CloudHub => {
            painter.circle_stroke(c, r * 0.85, stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.85, c.y),
                    Pos2::new(c.x + r * 0.85, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - r * 0.85),
                    Pos2::new(c.x, c.y + r * 0.85),
                ],
                stroke,
            );
        }
        Icon::OxenAi => {
            // 4-point AI star
            let d = r * 0.95;
            let m = r * 0.28;
            let pts = vec![
                Pos2::new(c.x, c.y - d),
                Pos2::new(c.x + m, c.y - m),
                Pos2::new(c.x + d, c.y),
                Pos2::new(c.x + m, c.y + m),
                Pos2::new(c.x, c.y + d),
                Pos2::new(c.x - m, c.y + m),
                Pos2::new(c.x - d, c.y),
                Pos2::new(c.x - m, c.y - m),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
        Icon::CommandCenter => {
            let box_r = Rect::from_center_size(c, Vec2::new(r * 1.8, r * 1.45));
            painter.rect_stroke(box_r, Rounding::same(2.0), stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.5, c.y - r * 0.25),
                    Pos2::new(c.x - r * 0.15, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.5, c.y + r * 0.25),
                    Pos2::new(c.x - r * 0.15, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.05, c.y + r * 0.25),
                    Pos2::new(c.x + r * 0.55, c.y + r * 0.25),
                ],
                stroke,
            );
        }
        Icon::Resources => {
            let pts = vec![
                Pos2::new(c.x - r * 0.9, c.y + r * 0.1),
                Pos2::new(c.x - r * 0.45, c.y + r * 0.1),
                Pos2::new(c.x - r * 0.2, c.y - r * 0.65),
                Pos2::new(c.x + r * 0.15, c.y + r * 0.65),
                Pos2::new(c.x + r * 0.45, c.y - r * 0.1),
                Pos2::new(c.x + r * 0.9, c.y - r * 0.1),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Diagnostics => {
            let pts = vec![
                Pos2::new(c.x, c.y - r * 0.85),
                Pos2::new(c.x + r * 0.72, c.y - r * 0.5),
                Pos2::new(c.x + r * 0.65, c.y + r * 0.3),
                Pos2::new(c.x, c.y + r * 0.85),
                Pos2::new(c.x - r * 0.65, c.y + r * 0.3),
                Pos2::new(c.x - r * 0.72, c.y - r * 0.5),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - r * 0.32),
                    Pos2::new(c.x, c.y + r * 0.32),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.32, c.y),
                    Pos2::new(c.x + r * 0.32, c.y),
                ],
                stroke,
            );
        }
        Icon::Settings => {
            painter.circle_stroke(c, r * 0.48, stroke);
            for i in 0..6 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_3;
                let p1 = Pos2::new(c.x + r * 0.55 * a.cos(), c.y + r * 0.55 * a.sin());
                let p2 = Pos2::new(c.x + r * 0.92 * a.cos(), c.y + r * 0.92 * a.sin());
                painter.line_segment([p1, p2], stroke);
            }
        }
        Icon::Search => {
            let sc = Pos2::new(c.x - r * 0.15, c.y - r * 0.15);
            painter.circle_stroke(sc, r * 0.55, stroke);
            painter.line_segment(
                [
                    Pos2::new(sc.x + r * 0.4, sc.y + r * 0.4),
                    Pos2::new(c.x + r * 0.8, c.y + r * 0.8),
                ],
                stroke,
            );
        }
        Icon::Bell => {
            painter.circle_stroke(Pos2::new(c.x, c.y - r * 0.1), r * 0.52, stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.7, c.y + r * 0.45),
                    Pos2::new(c.x + r * 0.7, c.y + r * 0.45),
                ],
                stroke,
            );
            painter.circle_filled(Pos2::new(c.x, c.y + r * 0.75), 1.5, color);
        }
        Icon::Terminal => paint(painter, rect, Icon::CommandCenter, color),
        Icon::Logs => {
            for dy in [-r * 0.45, 0.0, r * 0.45] {
                painter.line_segment(
                    [
                        Pos2::new(c.x - r * 0.7, c.y + dy),
                        Pos2::new(c.x + r * 0.7, c.y + dy),
                    ],
                    stroke,
                );
            }
        }
        Icon::Play => {
            let pts = vec![
                Pos2::new(c.x - r * 0.45, c.y - r * 0.65),
                Pos2::new(c.x + r * 0.65, c.y),
                Pos2::new(c.x - r * 0.45, c.y + r * 0.65),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Stop => {
            painter.rect_filled(
                Rect::from_center_size(c, Vec2::splat(r * 1.15)),
                Rounding::same(1.5),
                color,
            );
        }
        Icon::Restart | Icon::Refresh => {
            painter.circle_stroke(c, r * 0.65, stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.35, c.y - r * 0.65),
                    Pos2::new(c.x + r * 0.75, c.y - r * 0.3),
                ],
                stroke,
            );
        }
        Icon::Pause => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.3, c.y - r * 0.55),
                    Pos2::new(c.x - r * 0.3, c.y + r * 0.55),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.3, c.y - r * 0.55),
                    Pos2::new(c.x + r * 0.3, c.y + r * 0.55),
                ],
                stroke,
            );
        }
        Icon::Trash => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.65, c.y - r * 0.45),
                    Pos2::new(c.x + r * 0.65, c.y - r * 0.45),
                ],
                stroke,
            );
            painter.rect_stroke(
                Rect::from_min_max(
                    Pos2::new(c.x - r * 0.48, c.y - r * 0.45),
                    Pos2::new(c.x + r * 0.48, c.y + r * 0.7),
                ),
                Rounding::same(1.5),
                stroke,
            );
        }
        Icon::Copy => {
            let r1 = Rect::from_center_size(
                Pos2::new(c.x - r * 0.15, c.y - r * 0.15),
                Vec2::splat(r * 1.0),
            );
            let r2 = Rect::from_center_size(
                Pos2::new(c.x + r * 0.2, c.y + r * 0.2),
                Vec2::splat(r * 1.0),
            );
            painter.rect_stroke(r1, Rounding::same(1.5), stroke);
            painter.rect_stroke(r2, Rounding::same(1.5), stroke);
        }
        Icon::Pull => {
            painter.line_segment(
                [Pos2::new(c.x, c.y - r * 0.7), Pos2::new(c.x, c.y + r * 0.4)],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.4, c.y + r * 0.05),
                    Pos2::new(c.x, c.y + r * 0.45),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.4, c.y + r * 0.05),
                    Pos2::new(c.x, c.y + r * 0.45),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.65, c.y + r * 0.75),
                    Pos2::new(c.x + r * 0.65, c.y + r * 0.75),
                ],
                stroke,
            );
        }
        Icon::Push => {
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y + r * 0.45),
                    Pos2::new(c.x, c.y - r * 0.65),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.4, c.y - r * 0.25),
                    Pos2::new(c.x, c.y - r * 0.65),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.4, c.y - r * 0.25),
                    Pos2::new(c.x, c.y - r * 0.65),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.65, c.y + r * 0.75),
                    Pos2::new(c.x + r * 0.65, c.y + r * 0.75),
                ],
                stroke,
            );
        }
        Icon::Connect => {
            painter.circle_stroke(Pos2::new(c.x - r * 0.35, c.y), r * 0.38, stroke);
            painter.circle_stroke(Pos2::new(c.x + r * 0.35, c.y), r * 0.38, stroke);
        }
        Icon::Disconnect => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.65, c.y - r * 0.65),
                    Pos2::new(c.x + r * 0.65, c.y + r * 0.65),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.65, c.y + r * 0.65),
                    Pos2::new(c.x + r * 0.65, c.y - r * 0.65),
                ],
                stroke,
            );
        }
        Icon::Folder => {
            let f = Rect::from_min_max(
                Pos2::new(c.x - r * 0.85, c.y - r * 0.4),
                Pos2::new(c.x + r * 0.85, c.y + r * 0.65),
            );
            painter.rect_stroke(f, Rounding::same(2.0), stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.85, c.y - r * 0.4),
                    Pos2::new(c.x - r * 0.2, c.y - r * 0.7),
                ],
                stroke,
            );
        }
        Icon::File => {
            let f = Rect::from_center_size(c, Vec2::new(r * 1.3, r * 1.65));
            painter.rect_stroke(f, Rounding::same(2.0), stroke);
        }
        Icon::Plus => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.65, c.y),
                    Pos2::new(c.x + r * 0.65, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - r * 0.65),
                    Pos2::new(c.x, c.y + r * 0.65),
                ],
                stroke,
            );
        }
        Icon::Close => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.55, c.y - r * 0.55),
                    Pos2::new(c.x + r * 0.55, c.y + r * 0.55),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.55, c.y + r * 0.55),
                    Pos2::new(c.x + r * 0.55, c.y - r * 0.55),
                ],
                stroke,
            );
        }
        Icon::ChevronLeft => {
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.25, c.y - r * 0.55),
                    Pos2::new(c.x - r * 0.35, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.35, c.y),
                    Pos2::new(c.x + r * 0.25, c.y + r * 0.55),
                ],
                stroke,
            );
        }
        Icon::ChevronRight => {
            painter.line_segment(
                [
                    Pos2::new(c.x - r * 0.25, c.y - r * 0.55),
                    Pos2::new(c.x + r * 0.35, c.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.35, c.y),
                    Pos2::new(c.x - r * 0.25, c.y + r * 0.55),
                ],
                stroke,
            );
        }
    }
}

/// Allocate a square icon widget and paint it.
pub fn draw(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    paint(ui.painter(), rect, icon, color);
    resp
}
