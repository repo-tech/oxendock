// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Command Palette (Ctrl+K) and Command Center workspace.
//!
//! Action-driven quick launcher over real OxenDock pages, live containers,
//! local images, and supported application workflows.

use crate::docker::containers::container_display_name;
use crate::runtime::events::Command;
use crate::state::app_state::{AppState, ContainerDetailTab, Page};
use crate::ui::components::{page_header, search_field, status_badge, surface};
use crate::ui::theme;
use bollard::models::ContainerSummaryStateEnum;
use tokio::sync::mpsc::Sender;

/// Modal Command Palette opened with `Ctrl+K`.
pub fn render_command_palette(
    ctx: &egui::Context,
    state: &mut AppState,
    command_tx: &Sender<Command>,
) {
    if !state.command_palette_open {
        return;
    }

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.command_palette_open = false;
        return;
    }

    let mut open = state.command_palette_open;
    egui::Window::new("Command Palette")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 72.0))
        .fixed_size(egui::vec2(560.0, 380.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut state.command_palette_query)
                        .desired_width(ui.available_width() - 60.0)
                        .hint_text("Type a page, container, image, or action..."),
                );
                resp.request_focus();
                if ui.small_button("Esc").clicked() {
                    state.command_palette_open = false;
                }
            });
            ui.separator();

            let q = state.command_palette_query.trim().to_lowercase();
            egui::ScrollArea::vertical()
                .id_salt("cmd-palette-scroll")
                .max_height(320.0)
                .show(ui, |ui| {
                    render_palette_items(ui, state, &q, command_tx, true);
                });
        });
    if !open {
        state.command_palette_open = false;
    }
}

/// Full-page Command Center workspace.
pub fn render_command_center(
    ui: &mut egui::Ui,
    state: &mut AppState,
    command_tx: &Sender<Command>,
) {
    page_header(
        ui,
        "Command Center",
        "Fast keyboard-driven launcher across containers, images, Compose, Oxen AI, and workspace actions",
    );

    surface(ui, |ui| {
        ui.horizontal(|ui| {
            search_field(
                ui,
                &mut state.command_palette_query,
                "Filter actions, containers, images, or pages (Ctrl+K anywhere)...",
                420.0,
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                status_badge(ui, "CTRL+K", theme::accent_color());
            });
        });
    });

    ui.add_space(10.0);

    let q = state.command_palette_query.trim().to_lowercase();
    surface(ui, |ui| {
        render_palette_items(ui, state, &q, command_tx, false);
    });
}

fn render_palette_items(
    ui: &mut egui::Ui,
    state: &mut AppState,
    q: &str,
    command_tx: &Sender<Command>,
    close_on_select: bool,
) {
    // 1. Quick Actions
    ui.label(
        egui::RichText::new("ACTIONS")
            .size(10.0)
            .strong()
            .color(theme::muted_fg()),
    );
    let actions = [
        ("Create Container", "Open guided container creation"),
        (
            "Open Compose File...",
            "Browse for docker-compose.yml / compose.yaml",
        ),
        (
            "Refresh All Inventories",
            "Sync containers, images, volumes, networks",
        ),
        ("Ask Oxen AI", "Open built-in AI assistant"),
        (
            "Toggle Theme (Dark / Light)",
            "Switch application visual theme",
        ),
    ];
    for (idx, (title, desc)) in actions.iter().enumerate() {
        if !q.is_empty() && !title.to_lowercase().contains(q) && !desc.to_lowercase().contains(q) {
            continue;
        }
        if palette_row(ui, title, desc, "Action") {
            match idx {
                0 => {
                    state.set_page(Page::Containers);
                    state.create_container_open = true;
                }
                1 => {
                    state.set_page(Page::Compose);
                    let _ = command_tx.try_send(Command::PickComposeFile);
                }
                2 => {
                    let _ = command_tx.try_send(Command::ConnectDocker);
                    let _ = command_tx.try_send(Command::RefreshSystemInformation);
                }
                3 => state.set_page(Page::OxenAi),
                4 => {
                    // Cycle through all user-selectable themes (Dark, Aubergine,
                    // Ocean, Light). System is respected via the OS and not part of
                    // the manual cycle.
                    let themes = crate::state::settings::Theme::selectable();
                    let current_idx = themes
                        .iter()
                        .position(|t| *t == state.settings.theme)
                        .unwrap_or(0);
                    let next_idx = (current_idx + 1) % themes.len();
                    state.settings.theme = themes[next_idx];
                    let _ = state.settings.save();
                }
                _ => {}
            }
            if close_on_select {
                state.command_palette_open = false;
            }
        }
    }

    ui.add_space(6.0);

    // 2. Live Containers
    if !state.containers.is_empty() {
        ui.label(
            egui::RichText::new("CONTAINERS")
                .size(10.0)
                .strong()
                .color(theme::muted_fg()),
        );
        let containers = state.containers.clone();
        for c in containers.iter().take(15) {
            let id = c.id.clone().unwrap_or_default();
            let name = container_display_name(c).to_string();
            let img = c.image.as_deref().unwrap_or("-");
            if !q.is_empty() && !name.to_lowercase().contains(q) && !img.to_lowercase().contains(q)
            {
                continue;
            }
            let running = c.state == Some(ContainerSummaryStateEnum::RUNNING);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&name).small().strong());
                ui.label(egui::RichText::new(img).small().color(theme::muted_fg()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if running && ui.small_button("Terminal").clicked() {
                        state.active_container_id = Some(id.clone());
                        state.container_detail_tab = ContainerDetailTab::Terminal;
                        state.set_page(Page::Containers);
                        let _ = command_tx.try_send(Command::StartExecSession {
                            container_id: id.clone(),
                            shell: None,
                            cols: state.terminal.cols,
                            rows: state.terminal.rows,
                        });
                        if close_on_select {
                            state.command_palette_open = false;
                        }
                    }
                    if ui.small_button("Logs").clicked() {
                        state.active_container_id = Some(id.clone());
                        state.container_detail_tab = ContainerDetailTab::Logs;
                        state.container_logs.clear();
                        state.set_page(Page::Containers);
                        let _ = command_tx.try_send(Command::StreamLogs(id.clone()));
                        if close_on_select {
                            state.command_palette_open = false;
                        }
                    }
                    if running {
                        if ui.small_button("Stop").clicked() {
                            let _ = command_tx.try_send(Command::StopContainer(id.clone(), 10));
                        }
                    } else if ui.small_button("Start").clicked() {
                        let _ = command_tx.try_send(Command::StartContainer(id.clone()));
                    }
                });
            });
        }
        ui.add_space(6.0);
    }

    // 3. Navigation Pages
    ui.label(
        egui::RichText::new("PAGES")
            .size(10.0)
            .strong()
            .color(theme::muted_fg()),
    );
    for page in Page::all() {
        let title = page.title();
        if !q.is_empty() && !title.to_lowercase().contains(q) {
            continue;
        }
        if palette_row(ui, title, page.group().label(), page.shortcut_hint()) {
            state.set_page(page);
            if close_on_select {
                state.command_palette_open = false;
            }
        }
    }
}

fn palette_row(ui: &mut egui::Ui, title: &str, subtitle: &str, badge: &str) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        if ui
            .selectable_label(false, egui::RichText::new(title).small().strong())
            .clicked()
        {
            clicked = true;
        }
        ui.label(
            egui::RichText::new(subtitle)
                .size(11.0)
                .color(theme::muted_fg()),
        );
        if !badge.is_empty() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(badge)
                        .size(10.5)
                        .monospace()
                        .color(theme::muted_fg()),
                );
            });
        }
    });
    clicked
}
