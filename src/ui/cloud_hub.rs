// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Docker Hub discovery and one-click pull via Docker Engine `/images/search`.

use crate::runtime::events::Command;
use crate::state::app_state::{AppState, Page};
use crate::ui::components::{empty_state, loading_state, page_header, status_badge, surface};
use crate::ui::theme;
use tokio::sync::mpsc::Sender;

pub fn render_cloud_hub(ui: &mut egui::Ui, state: &mut AppState, command_tx: &Sender<Command>) {
    page_header(
        ui,
        "Cloud Hub",
        "Search Docker Hub through the connected Docker Engine and pull images with one click",
    );

    surface(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut state.cloud_search)
                    .desired_width(320.0)
                    .hint_text("Search Docker Hub (e.g. nginx, postgres, alpine, redis)"),
            );
            let submitted = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let clicked = ui
                .add_enabled(
                    state.engine_status.is_connected() && !state.cloud_search.trim().is_empty(),
                    egui::Button::new("Search"),
                )
                .clicked();
            if (submitted || clicked)
                && state.engine_status.is_connected()
                && !state.cloud_search.trim().is_empty()
            {
                state.cloud_loading = true;
                let _ = command_tx.try_send(Command::SearchDockerHub(
                    state.cloud_search.trim().to_string(),
                ));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if state.engine_status.is_connected() {
                    status_badge(ui, "ENGINE API", theme::ok_color());
                } else {
                    status_badge(ui, "ENGINE OFFLINE", theme::error_color());
                }
            });
        });
    });

    ui.add_space(8.0);

    if state.cloud_loading {
        loading_state(ui, "Searching Docker Hub...");
        return;
    }

    if state.cloud_results.is_empty() {
        let mut _ignored = false;
        empty_state(
            ui,
            "Discover container images",
            if state.engine_status.is_connected() {
                "Enter a keyword above (e.g. alpine, nginx, redis) to search Docker Hub."
            } else {
                "Connect Docker Engine to search Docker Hub images."
            },
            None,
            &mut _ignored,
        );
        return;
    }

    surface(ui, |ui| {
        egui::Grid::new("cloud-hub-results")
            .num_columns(4)
            .striped(true)
            .spacing([14.0, 8.0])
            .show(ui, |ui| {
                ui.label(egui::RichText::new("Repository").small().strong());
                ui.label(egui::RichText::new("Description").small().strong());
                ui.label(egui::RichText::new("Stars").small().strong());
                ui.label(egui::RichText::new("Action").small().strong());
                ui.end_row();

                for item in state.cloud_results.clone() {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&item.name).small().strong());
                        if item.is_official {
                            status_badge(ui, "OFFICIAL", theme::info_color());
                        }
                    });
                    let desc: String = item.description.chars().take(90).collect();
                    ui.label(
                        egui::RichText::new(if desc.is_empty() { "-" } else { &desc })
                            .small()
                            .color(theme::muted_fg()),
                    );
                    ui.label(
                        egui::RichText::new(item.star_count.to_string())
                            .small()
                            .monospace(),
                    );
                    if ui.small_button("Pull :latest").clicked() {
                        state.pull_repository = item.name.clone();
                        state.pull_tag = "latest".into();
                        state.set_page(Page::LocalImages);
                        let _ = command_tx.try_send(Command::PullImage {
                            repository: item.name,
                            tag: "latest".into(),
                            registry_id: (!state.pull_registry_id.is_empty())
                                .then(|| state.pull_registry_id.clone()),
                        });
                    }
                    ui.end_row();
                }
            });
    });
}
