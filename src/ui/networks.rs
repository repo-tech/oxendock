// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Full Docker network management page with IPAM inspection and container attach/detach.

use crate::docker::containers::container_display_name;
use crate::docker::networks::{ipam_summary, ipam_summary_inspect};
use crate::runtime::events::Command;
use crate::state::app_state::{AppState, ConfirmAction};
use crate::ui::components::{
    empty_state, kv_row, loading_state, page_header_with_actions, search_field, status_badge,
    surface,
};
use crate::ui::theme;
use tokio::sync::mpsc::Sender;

pub fn render_networks(ui: &mut egui::Ui, state: &mut AppState, command_tx: &Sender<Command>) {
    page_header_with_actions(
        ui,
        "Networks",
        &format!(
            "{} Docker networks — bridges, IPAM subnets, and container attachments",
            state.networks.len()
        ),
        |ui| {
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new("+ Create Network")
                            .color(egui::Color32::WHITE)
                            .strong(),
                    )
                    .fill(theme::accent_color()),
                )
                .clicked()
            {
                state.create_network_open = true;
            }
            if ui.button("Prune Unused").clicked() {
                state.confirm_action = Some(ConfirmAction::PruneNetworks);
            }
            if ui.button("Refresh").clicked() {
                state.networks_loading = true;
                let _ = command_tx.try_send(Command::ListNetworks);
            }
        },
    );

    surface(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            search_field(
                ui,
                &mut state.network_search,
                "Search network name or driver...",
                240.0,
            );
            ui.separator();
            ui.label(egui::RichText::new("Attach container:").small());
            let selected_label = state
                .containers
                .iter()
                .find(|c| {
                    c.id.as_deref() == Some(state.network_container.as_str())
                        || container_display_name(c) == state.network_container.as_str()
                })
                .map(|c| container_display_name(c).to_string())
                .unwrap_or_else(|| {
                    if state.network_container.is_empty() {
                        "Select container...".into()
                    } else {
                        state.network_container.clone()
                    }
                });
            egui::ComboBox::from_id_salt("network-container-picker")
                .selected_text(selected_label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut state.network_container, String::new(), "(none)");
                    for c in &state.containers {
                        let cid = c.id.clone().unwrap_or_default();
                        let cname = container_display_name(c).to_string();
                        ui.selectable_value(&mut state.network_container, cid, cname);
                    }
                });
        });
    });

    ui.add_space(8.0);

    if state.networks_loading {
        loading_state(ui, "Loading Docker networks...");
        ui.add_space(8.0);
    }

    let q = state.network_search.to_lowercase();
    let filtered: Vec<_> = state
        .networks
        .iter()
        .filter(|n| {
            if q.is_empty() {
                true
            } else {
                let name = n.name.as_deref().unwrap_or("").to_lowercase();
                let driver = n.driver.as_deref().unwrap_or("").to_lowercase();
                name.contains(&q) || driver.contains(&q)
            }
        })
        .cloned()
        .collect();

    if filtered.is_empty() {
        let mut clicked = false;
        empty_state(
            ui,
            "No networks to display",
            if state.engine_status.is_connected() {
                "Create a network or adjust your search filter."
            } else {
                "Connect Docker Engine to manage networks."
            },
            Some("Refresh"),
            &mut clicked,
        );
        if clicked {
            state.networks_loading = true;
            let _ = command_tx.try_send(Command::ListNetworks);
        }
    } else {
        surface(ui, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt("networks-table-hscroll")
                .show(ui, |ui| {
                    egui::Grid::new("networks-data-table")
                        .num_columns(7)
                        .striped(true)
                        .spacing([12.0, 6.0])
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("Name").small().strong());
                            ui.label(egui::RichText::new("Driver").small().strong());
                            ui.label(egui::RichText::new("Scope").small().strong());
                            ui.label(egui::RichText::new("Subnet").small().strong());
                            ui.label(egui::RichText::new("Gateway").small().strong());
                            ui.label(egui::RichText::new("Flags").small().strong());
                            ui.label(egui::RichText::new("Actions").small().strong());
                            ui.end_row();

                            for net in &filtered {
                                let id = net.id.clone().unwrap_or_default();
                                let name = net.name.clone().unwrap_or_else(|| "(unnamed)".into());
                                let (subnet, gateway) = ipam_summary(net);
                                let is_builtin =
                                    matches!(name.as_str(), "bridge" | "host" | "none");
                                let is_active =
                                    state.active_network_id.as_deref() == Some(id.as_str());

                                if ui
                                    .selectable_label(
                                        is_active,
                                        egui::RichText::new(&name).small().strong(),
                                    )
                                    .clicked()
                                {
                                    state.active_network_id = Some(id.clone());
                                    let _ =
                                        command_tx.try_send(Command::InspectNetwork(id.clone()));
                                }
                                ui.label(
                                    egui::RichText::new(net.driver.as_deref().unwrap_or("-"))
                                        .small()
                                        .monospace(),
                                );
                                ui.label(
                                    egui::RichText::new(net.scope.as_deref().unwrap_or("-"))
                                        .small(),
                                );
                                ui.label(egui::RichText::new(&subnet).small().monospace());
                                ui.label(egui::RichText::new(&gateway).small().monospace());

                                ui.horizontal(|ui| {
                                    if net.internal.unwrap_or(false) {
                                        status_badge(ui, "INTERNAL", theme::warn_color());
                                    }
                                    if net.attachable.unwrap_or(false) {
                                        status_badge(ui, "ATTACHABLE", theme::info_color());
                                    }
                                    if is_builtin {
                                        status_badge(ui, "SYSTEM", theme::muted_fg());
                                    }
                                });

                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    if ui.small_button("Inspect").clicked() {
                                        state.active_network_id = Some(id.clone());
                                        let _ = command_tx
                                            .try_send(Command::InspectNetwork(id.clone()));
                                    }
                                    if !state.network_container.is_empty() {
                                        if ui.small_button("Connect").clicked() {
                                            let _ = command_tx.try_send(Command::ConnectNetwork(
                                                id.clone(),
                                                state.network_container.clone(),
                                            ));
                                        }
                                        if ui.small_button("Disconnect").clicked() {
                                            let _ =
                                                command_tx.try_send(Command::DisconnectNetwork(
                                                    id.clone(),
                                                    state.network_container.clone(),
                                                ));
                                        }
                                    }
                                    if !is_builtin && ui.small_button("Remove").clicked() {
                                        state.confirm_action =
                                            Some(ConfirmAction::RemoveNetwork { id, name });
                                    }
                                });
                                ui.end_row();
                            }
                        });
                });
        });
    }

    if let Some(net) = state.inspected_network.clone() {
        ui.add_space(10.0);
        surface(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "Network Details: {}",
                        net.name.as_deref().unwrap_or("-")
                    ))
                    .strong()
                    .size(14.5),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        state.inspected_network = None;
                        state.active_network_id = None;
                    }
                });
            });
            ui.separator();
            let (subnet, gateway) = ipam_summary_inspect(&net);
            egui::Grid::new("network-inspect-kv")
                .num_columns(2)
                .spacing([18.0, 4.0])
                .show(ui, |ui| {
                    kv_row(ui, "ID", net.id.as_deref().unwrap_or("-"));
                    kv_row(ui, "Driver", net.driver.as_deref().unwrap_or("-"));
                    kv_row(ui, "Scope", net.scope.as_deref().unwrap_or("-"));
                    kv_row(ui, "Subnet", &subnet);
                    kv_row(ui, "Gateway", &gateway);
                    kv_row(
                        ui,
                        "Internal",
                        if net.internal.unwrap_or(false) {
                            "Yes"
                        } else {
                            "No"
                        },
                    );
                    kv_row(
                        ui,
                        "Attachable",
                        if net.attachable.unwrap_or(false) {
                            "Yes"
                        } else {
                            "No"
                        },
                    );
                });
            if let Some(containers) = &net.containers
                && !containers.is_empty()
            {
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Attached Containers").small().strong());
                for (cid, ep) in containers {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} — {}",
                                ep.name.as_deref().unwrap_or(cid),
                                ep.ipv4_address.as_deref().unwrap_or("-")
                            ))
                            .small()
                            .monospace(),
                        );
                        if ui.small_button("Disconnect").clicked()
                            && let Some(nid) = &net.id
                        {
                            let _ = command_tx
                                .try_send(Command::DisconnectNetwork(nid.clone(), cid.clone()));
                        }
                    });
                }
            }
        });
    }

    render_create_network_modal(ui.ctx(), state, command_tx);
}

fn render_create_network_modal(
    ctx: &egui::Context,
    state: &mut AppState,
    command_tx: &Sender<Command>,
) {
    if !state.create_network_open {
        return;
    }
    let mut open = state.create_network_open;
    egui::Window::new("Create Network")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .default_width(420.0)
        .show(ctx, |ui| {
            egui::Grid::new("create-network-form")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Name *");
                    ui.add(
                        egui::TextEdit::singleline(&mut state.create_network_spec.name)
                            .desired_width(250.0)
                            .hint_text("e.g. app-net"),
                    );
                    ui.end_row();
                    ui.label("Driver");
                    egui::ComboBox::from_id_salt("create-network-driver")
                        .selected_text(&state.create_network_spec.driver)
                        .show_ui(ui, |ui| {
                            for d in ["bridge", "overlay", "macvlan", "ipvlan", "none"] {
                                ui.selectable_value(
                                    &mut state.create_network_spec.driver,
                                    d.into(),
                                    d,
                                );
                            }
                        });
                    ui.end_row();
                    ui.label("Subnet");
                    ui.add(
                        egui::TextEdit::singleline(&mut state.create_network_spec.subnet)
                            .desired_width(250.0)
                            .hint_text("optional, e.g. 172.28.0.0/16"),
                    );
                    ui.end_row();
                    ui.label("Gateway");
                    ui.add(
                        egui::TextEdit::singleline(&mut state.create_network_spec.gateway)
                            .desired_width(250.0)
                            .hint_text("optional, e.g. 172.28.0.1"),
                    );
                    ui.end_row();
                });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.checkbox(&mut state.create_network_spec.internal, "Internal");
                ui.checkbox(&mut state.create_network_spec.attachable, "Attachable");
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Create").clicked()
                        && !state.create_network_spec.name.trim().is_empty()
                    {
                        let spec = state.create_network_spec.clone();
                        let _ = command_tx.try_send(Command::CreateNetwork(spec));
                        state.create_network_spec.name.clear();
                        state.create_network_spec.subnet.clear();
                        state.create_network_spec.gateway.clear();
                        state.create_network_open = false;
                    }
                    if ui.button("Cancel").clicked() {
                        state.create_network_open = false;
                    }
                });
            });
        });
    if !open {
        state.create_network_open = false;
    }
}
