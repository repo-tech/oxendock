// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Complete Docker container management page with 9-tab details panel.

use crate::docker::containers::{
    ContainerSortKey, ContainerStateFilter, container_display_name, filter_and_sort_containers,
    format_ports,
};
use crate::docker::logs::LogStream;
use crate::runtime::events::Command;
use crate::state::app_state::{AppState, ConfirmAction, ContainerDetailTab};
use crate::system::disk::format_bytes;
use crate::ui::components::{
    empty_state, filter_chip, kv_row, loading_state, page_header_with_actions, search_field,
    sparkline_chart, status_badge, surface,
};
use crate::ui::theme;
use bollard::models::{ContainerSummary, ContainerSummaryStateEnum};
use tokio::sync::mpsc::Sender;

pub fn render_containers(ui: &mut egui::Ui, state: &mut AppState, command_tx: &Sender<Command>) {
    let running_count = state
        .containers
        .iter()
        .filter(|c| c.state == Some(ContainerSummaryStateEnum::RUNNING))
        .count();

    page_header_with_actions(
        ui,
        "Containers",
        &format!(
            "{} total · {} running — lifecycle, live logs, terminal, and metrics",
            state.containers.len(),
            running_count
        ),
        |ui| {
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new("+ Create Container")
                            .color(egui::Color32::WHITE)
                            .strong(),
                    )
                    .fill(theme::accent_color()),
                )
                .clicked()
            {
                state.create_container_open = true;
            }
            if ui.button("Prune Stopped").clicked() {
                state.confirm_action = Some(ConfirmAction::PruneContainers);
            }
            if ui.button("Refresh").clicked() {
                state.containers_loading = true;
                let _ = command_tx.try_send(Command::ListContainers);
            }
        },
    );

    // Filter / Search / Sort / Bulk Action Bar
    surface(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            search_field(
                ui,
                &mut state.container_search,
                "Search name, image, or ID...",
                230.0,
            );
            ui.separator();
            for filter in ContainerStateFilter::all() {
                if filter_chip(ui, filter.label(), state.container_state_filter == filter) {
                    state.container_state_filter = filter;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button(if state.container_sort_asc {
                        "↑"
                    } else {
                        "↓"
                    })
                    .on_hover_text("Toggle sort direction")
                    .clicked()
                {
                    state.container_sort_asc = !state.container_sort_asc;
                }
                egui::ComboBox::from_id_salt("container-sort-key")
                    .selected_text(format!("Sort: {}", state.container_sort_key.label()))
                    .show_ui(ui, |ui| {
                        for key in ContainerSortKey::all() {
                            ui.selectable_value(&mut state.container_sort_key, key, key.label());
                        }
                    });
            });
        });

        // Bulk actions bar when rows are selected
        if !state.selected_containers.is_empty() {
            ui.add_space(6.0);
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(format!("{} selected", state.selected_containers.len()))
                        .small()
                        .strong()
                        .color(theme::accent_color()),
                );
                let ids: Vec<String> = state.selected_containers.iter().cloned().collect();
                if ui.small_button("Start").clicked() {
                    for id in &ids {
                        let _ = command_tx.try_send(Command::StartContainer(id.clone()));
                    }
                }
                if ui.small_button("Stop").clicked() {
                    for id in &ids {
                        let _ = command_tx.try_send(Command::StopContainer(id.clone(), 10));
                    }
                }
                if ui.small_button("Restart").clicked() {
                    for id in &ids {
                        let _ = command_tx.try_send(Command::RestartContainer(id.clone(), 10));
                    }
                }
                if ui.small_button("Remove").clicked() {
                    state.confirm_action = Some(ConfirmAction::RemoveSelectedContainers {
                        ids,
                        force: state.force_remove_container,
                    });
                }
                ui.checkbox(&mut state.force_remove_container, "Force");
                if ui.small_button("Clear selection").clicked() {
                    state.selected_containers.clear();
                }
            });
        }
    });

    ui.add_space(8.0);

    if state.containers_loading {
        loading_state(ui, "Loading containers from Docker Engine...");
        ui.add_space(8.0);
    }

    let filtered: Vec<ContainerSummary> = filter_and_sort_containers(
        &state.containers,
        &state.container_search,
        state.container_state_filter,
        state.container_sort_key,
        state.container_sort_asc,
    )
    .into_iter()
    .cloned()
    .collect();

    if filtered.is_empty() {
        let mut clicked = false;
        let desc = if !state.engine_status.is_connected() {
            "Docker Engine is offline. Connect or start Docker Desktop to manage containers."
        } else if !state.container_search.is_empty()
            || state.container_state_filter != ContainerStateFilter::All
        {
            "No containers match the active search or state filter."
        } else {
            "No containers exist yet. Click '+ Create Container' to run one."
        };
        empty_state(
            ui,
            "No containers to display",
            desc,
            Some("Refresh"),
            &mut clicked,
        );
        if clicked {
            state.containers_loading = true;
            let _ = command_tx.try_send(Command::ListContainers);
        }
    } else {
        surface(ui, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt("containers-table-hscroll")
                .show(ui, |ui| {
                    egui::Grid::new("containers-data-table")
                        .num_columns(8)
                        .spacing([12.0, 6.0])
                        .striped(true)
                        .show(ui, |ui| {
                            ui.label("");
                            ui.label(egui::RichText::new("Name / ID").small().strong());
                            ui.label(egui::RichText::new("Image").small().strong());
                            ui.label(egui::RichText::new("State").small().strong());
                            ui.label(egui::RichText::new("Ports").small().strong());
                            ui.label(egui::RichText::new("CPU").small().strong());
                            ui.label(egui::RichText::new("Memory").small().strong());
                            ui.label(egui::RichText::new("Actions").small().strong());
                            ui.end_row();

                            for c in &filtered {
                                let id = c.id.clone().unwrap_or_default();
                                let name = container_display_name(c).to_string();
                                let is_selected = state.selected_containers.contains(&id);
                                let is_active =
                                    state.active_container_id.as_deref() == Some(id.as_str());
                                let is_running =
                                    c.state == Some(ContainerSummaryStateEnum::RUNNING);
                                let is_paused = c.state == Some(ContainerSummaryStateEnum::PAUSED);

                                let mut checked = is_selected;
                                if ui.checkbox(&mut checked, "").changed() {
                                    if checked {
                                        state.selected_containers.insert(id.clone());
                                    } else {
                                        state.selected_containers.remove(&id);
                                    }
                                }

                                // Name + ID (clickable + context menu)
                                let name_resp = ui
                                    .vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 0.0;
                                        let link = ui.selectable_label(
                                            is_active,
                                            egui::RichText::new(&name).strong().small(),
                                        );
                                        ui.label(
                                            egui::RichText::new(short_id(&id))
                                                .size(10.5)
                                                .monospace()
                                                .color(theme::muted_fg()),
                                        );
                                        link
                                    })
                                    .inner;

                                if name_resp.clicked() {
                                    select_container(state, &id, command_tx);
                                }
                                name_resp.context_menu(|ui| {
                                    if ui.button("Inspect").clicked() {
                                        select_container_tab(
                                            state,
                                            &id,
                                            ContainerDetailTab::Inspect,
                                            command_tx,
                                        );
                                        ui.close_menu();
                                    }
                                    if ui.button("View Logs").clicked() {
                                        select_container_tab(
                                            state,
                                            &id,
                                            ContainerDetailTab::Logs,
                                            command_tx,
                                        );
                                        ui.close_menu();
                                    }
                                    if is_running && ui.button("Open Terminal").clicked() {
                                        select_container_tab(
                                            state,
                                            &id,
                                            ContainerDetailTab::Terminal,
                                            command_tx,
                                        );
                                        ui.close_menu();
                                    }
                                    ui.separator();
                                    if !is_running && ui.button("Start").clicked() {
                                        let _ = command_tx
                                            .try_send(Command::StartContainer(id.clone()));
                                        ui.close_menu();
                                    }
                                    if is_running && ui.button("Stop").clicked() {
                                        let _ = command_tx
                                            .try_send(Command::StopContainer(id.clone(), 10));
                                        ui.close_menu();
                                    }
                                    if ui.button("Restart").clicked() {
                                        let _ = command_tx
                                            .try_send(Command::RestartContainer(id.clone(), 10));
                                        ui.close_menu();
                                    }
                                    if is_running && !is_paused && ui.button("Pause").clicked() {
                                        let _ = command_tx
                                            .try_send(Command::PauseContainer(id.clone()));
                                        ui.close_menu();
                                    }
                                    if is_paused && ui.button("Unpause").clicked() {
                                        let _ = command_tx
                                            .try_send(Command::UnpauseContainer(id.clone()));
                                        ui.close_menu();
                                    }
                                    if is_running && ui.button("Kill (SIGKILL)").clicked() {
                                        state.confirm_action = Some(ConfirmAction::KillContainer {
                                            id: id.clone(),
                                            name: name.clone(),
                                        });
                                        ui.close_menu();
                                    }
                                    if ui.button("Rename...").clicked() {
                                        state.rename_dialog_target =
                                            Some((id.clone(), name.clone()));
                                        ui.close_menu();
                                    }
                                    ui.separator();
                                    if ui.button("Remove...").clicked() {
                                        state.confirm_action =
                                            Some(ConfirmAction::RemoveContainer {
                                                id: id.clone(),
                                                name: name.clone(),
                                                force: false,
                                                remove_volumes: false,
                                            });
                                        ui.close_menu();
                                    }
                                });

                                ui.label(
                                    egui::RichText::new(c.image.as_deref().unwrap_or("-"))
                                        .small()
                                        .color(theme::text_color()),
                                );

                                // State + health indicator
                                let (st_color, st_label) = match c.state {
                                    Some(ContainerSummaryStateEnum::RUNNING) => {
                                        (theme::ok_color(), "RUNNING")
                                    }
                                    Some(ContainerSummaryStateEnum::PAUSED) => {
                                        (theme::warn_color(), "PAUSED")
                                    }
                                    Some(ContainerSummaryStateEnum::RESTARTING) => {
                                        (theme::warn_color(), "RESTARTING")
                                    }
                                    Some(ContainerSummaryStateEnum::DEAD) => {
                                        (theme::error_color(), "DEAD")
                                    }
                                    Some(ContainerSummaryStateEnum::EXITED) => {
                                        (theme::muted_fg(), "EXITED")
                                    }
                                    Some(ContainerSummaryStateEnum::CREATED) => {
                                        (theme::info_color(), "CREATED")
                                    }
                                    _ => (theme::muted_fg(), "UNKNOWN"),
                                };
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    status_badge(ui, st_label, st_color);
                                    if let Some(health) = &c.health
                                        && let Some(hstatus) = &health.status
                                    {
                                        ui.label(
                                            egui::RichText::new(hstatus.as_ref())
                                                .size(10.0)
                                                .color(theme::muted_fg()),
                                        );
                                    }
                                });

                                ui.label(
                                    egui::RichText::new(format_ports(c))
                                        .small()
                                        .monospace()
                                        .color(theme::muted_fg()),
                                );

                                let stats = state.container_stats.get(&id);
                                ui.label(
                                    egui::RichText::new(
                                        stats
                                            .and_then(|s| s.cpu_percent)
                                            .map(|v| format!("{v:.1}%"))
                                            .unwrap_or_else(|| "-".into()),
                                    )
                                    .small()
                                    .monospace()
                                    .color(theme::text_color()),
                                );
                                ui.label(
                                    egui::RichText::new(
                                        stats
                                            .and_then(|s| s.memory_usage_bytes)
                                            .map(format_bytes)
                                            .unwrap_or_else(|| "-".into()),
                                    )
                                    .small()
                                    .monospace()
                                    .color(theme::text_color()),
                                );

                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    if is_paused {
                                        if ui.small_button("Resume").clicked() {
                                            let _ = command_tx
                                                .try_send(Command::UnpauseContainer(id.clone()));
                                        }
                                    } else if is_running {
                                        if ui.small_button("Stop").clicked() {
                                            let _ = command_tx
                                                .try_send(Command::StopContainer(id.clone(), 10));
                                        }
                                    } else if ui.small_button("Start").clicked() {
                                        let _ = command_tx
                                            .try_send(Command::StartContainer(id.clone()));
                                    }
                                    if ui.small_button("Restart").clicked() {
                                        let _ = command_tx
                                            .try_send(Command::RestartContainer(id.clone(), 10));
                                    }
                                    if ui.small_button("Logs").clicked() {
                                        select_container_tab(
                                            state,
                                            &id,
                                            ContainerDetailTab::Logs,
                                            command_tx,
                                        );
                                    }
                                    if is_running && ui.small_button("Shell").clicked() {
                                        select_container_tab(
                                            state,
                                            &id,
                                            ContainerDetailTab::Terminal,
                                            command_tx,
                                        );
                                    }
                                    if ui.small_button("Details").clicked() {
                                        select_container(state, &id, command_tx);
                                    }
                                    if ui
                                        .small_button("Del")
                                        .on_hover_text("Remove container")
                                        .clicked()
                                    {
                                        state.confirm_action =
                                            Some(ConfirmAction::RemoveContainer {
                                                id: id.clone(),
                                                name: name.clone(),
                                                force: false,
                                                remove_volumes: false,
                                            });
                                    }
                                });
                                ui.end_row();
                            }
                        });
                });
        });
    }

    // Active Container Details Panel (9 Tabs)
    if let Some(active_id) = state.active_container_id.clone() {
        ui.add_space(10.0);
        render_container_details(ui, state, &active_id, command_tx);
    }

    // Modals
    render_create_container_modal(ui.ctx(), state, command_tx);
    render_rename_modal(ui.ctx(), state, command_tx);
}

fn select_container(state: &mut AppState, id: &str, command_tx: &Sender<Command>) {
    if state.active_container_id.as_deref() != Some(id) {
        state.active_container_id = Some(id.to_string());
        state.inspected_container = None;
        state.active_cpu_history.clear();
        state.active_mem_history.clear();
        let _ = command_tx.try_send(Command::InspectContainer(id.to_string()));
        let _ = command_tx.try_send(Command::FetchContainerStats(id.to_string()));
        if state.container_detail_tab == ContainerDetailTab::Logs {
            state.container_logs.clear();
            let _ = command_tx.try_send(Command::StreamLogs(id.to_string()));
        }
    }
}

fn select_container_tab(
    state: &mut AppState,
    id: &str,
    tab: ContainerDetailTab,
    command_tx: &Sender<Command>,
) {
    let changed_container = state.active_container_id.as_deref() != Some(id);
    state.active_container_id = Some(id.to_string());
    state.container_detail_tab = tab;
    if changed_container {
        state.inspected_container = None;
        state.active_cpu_history.clear();
        state.active_mem_history.clear();
        let _ = command_tx.try_send(Command::InspectContainer(id.to_string()));
    }
    match tab {
        ContainerDetailTab::Logs => {
            state.container_logs.clear();
            let _ = command_tx.try_send(Command::StreamLogs(id.to_string()));
        }
        ContainerDetailTab::Stats => {
            let _ = command_tx.try_send(Command::FetchContainerStats(id.to_string()));
        }
        ContainerDetailTab::Terminal
            if !state.terminal.active || state.terminal.container_id != id =>
        {
            state.terminal.output.clear();
            state.terminal.error = None;
            state.terminal.exit_code = None;
            let shell = (!state.settings.default_shell.trim().is_empty())
                .then(|| state.settings.default_shell.clone());
            let _ = command_tx.try_send(Command::StartExecSession {
                container_id: id.to_string(),
                shell,
                cols: state.terminal.cols,
                rows: state.terminal.rows,
            });
        }
        _ => {}
    }
}

fn render_container_details(
    ui: &mut egui::Ui,
    state: &mut AppState,
    active_id: &str,
    command_tx: &Sender<Command>,
) {
    let summary = state
        .containers
        .iter()
        .find(|c| c.id.as_deref() == Some(active_id))
        .cloned();
    let display_name = summary
        .as_ref()
        .map(|c| container_display_name(c).to_string())
        .unwrap_or_else(|| short_id(active_id));

    surface(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("Container: {display_name}"))
                    .strong()
                    .size(14.5),
            );
            ui.label(
                egui::RichText::new(short_id(active_id))
                    .small()
                    .monospace()
                    .color(theme::muted_fg()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Close").clicked() {
                    let _ = command_tx.try_send(Command::StopLogStream);
                    let _ = command_tx.try_send(Command::StopExecSession);
                    state.active_container_id = None;
                    state.terminal.active = false;
                }
                if ui.small_button("Refresh").clicked() {
                    let _ = command_tx.try_send(Command::InspectContainer(active_id.to_string()));
                    let _ =
                        command_tx.try_send(Command::FetchContainerStats(active_id.to_string()));
                }
            });
        });

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for tab in ContainerDetailTab::all() {
                if filter_chip(ui, tab.label(), state.container_detail_tab == tab) {
                    select_container_tab(state, active_id, tab, command_tx);
                }
            }
        });
        ui.separator();
        ui.add_space(4.0);

        match state.container_detail_tab {
            ContainerDetailTab::Overview => render_tab_overview(ui, state, summary.as_ref()),
            ContainerDetailTab::Logs => render_tab_logs(ui, state, active_id, command_tx),
            ContainerDetailTab::Inspect => render_tab_inspect(ui, state),
            ContainerDetailTab::Terminal => render_tab_terminal(ui, state, active_id, command_tx),
            ContainerDetailTab::Stats => render_tab_stats(ui, state, active_id, command_tx),
            ContainerDetailTab::Environment => render_tab_env(ui, state),
            ContainerDetailTab::Ports => render_tab_ports(ui, state, summary.as_ref()),
            ContainerDetailTab::Mounts => render_tab_mounts(ui, state),
            ContainerDetailTab::Networks => render_tab_networks(ui, state, active_id, command_tx),
        }
    });
}

fn render_tab_overview(ui: &mut egui::Ui, state: &AppState, summary: Option<&ContainerSummary>) {
    let insp = state.inspected_container.as_ref();
    egui::Grid::new("container-overview-grid")
        .num_columns(2)
        .spacing([18.0, 4.0])
        .show(ui, |ui| {
            kv_row(ui, "ID", insp.and_then(|i| i.id.as_deref()).unwrap_or("-"));
            kv_row(
                ui,
                "Image",
                insp.and_then(|i| i.config.as_ref()?.image.as_deref())
                    .or_else(|| summary.and_then(|s| s.image.as_deref()))
                    .unwrap_or("-"),
            );
            kv_row(
                ui,
                "Status",
                summary.and_then(|s| s.status.as_deref()).unwrap_or("-"),
            );
            kv_row(
                ui,
                "Platform",
                insp.and_then(|i| i.platform.as_deref()).unwrap_or("-"),
            );
            kv_row(
                ui,
                "Restart Policy",
                insp.and_then(|i| {
                    i.host_config
                        .as_ref()?
                        .restart_policy
                        .as_ref()?
                        .name
                        .as_ref()
                })
                .map(|n| n.as_ref())
                .unwrap_or("-"),
            );
            kv_row(
                ui,
                "Working Dir",
                insp.and_then(|i| i.config.as_ref()?.working_dir.as_deref())
                    .unwrap_or("-"),
            );
            kv_row(
                ui,
                "Command",
                insp.and_then(|i| i.config.as_ref()?.cmd.as_ref())
                    .map(|c| c.join(" "))
                    .as_deref()
                    .or_else(|| summary.and_then(|s| s.command.as_deref()))
                    .unwrap_or("-"),
            );
            kv_row(
                ui,
                "Created",
                insp.and_then(|i| i.created.as_deref())
                    .map(|d| d.to_string())
                    .as_deref()
                    .unwrap_or("-"),
            );
        });
}

fn render_tab_logs(
    ui: &mut egui::Ui,
    state: &mut AppState,
    active_id: &str,
    command_tx: &Sender<Command>,
) {
    ui.horizontal_wrapped(|ui| {
        search_field(ui, &mut state.log_search, "Filter logs...", 200.0);
        ui.checkbox(&mut state.log_show_timestamps, "Timestamps");
        ui.checkbox(&mut state.log_auto_scroll, "Auto-scroll");
        ui.checkbox(&mut state.log_show_stdout, "stdout");
        ui.checkbox(&mut state.log_show_stderr, "stderr");
        if ui
            .small_button(if state.log_paused { "Resume" } else { "Pause" })
            .clicked()
        {
            state.log_paused = !state.log_paused;
        }
        if ui.small_button("Reconnect").clicked() {
            state.container_logs.clear();
            state.log_manual_refresh_required = false;
            let _ = command_tx.try_send(Command::StreamLogs(active_id.to_string()));
        }
        if ui.small_button("Clear").clicked() {
            state.container_logs.clear();
        }
        if ui.small_button("Copy").clicked() {
            let text = state
                .container_logs
                .as_text(state.log_show_timestamps, &state.log_search);
            ui.output_mut(|o| o.copied_text = text);
        }
        if state.log_streaming {
            status_badge(
                ui,
                if state.log_reconnecting {
                    "Reconnecting log stream..."
                } else {
                    "LIVE"
                },
                if state.log_reconnecting {
                    theme::muted_fg()
                } else {
                    theme::ok_color()
                },
            );
        } else if state.log_manual_refresh_required {
            status_badge(ui, "Stream stopped — click Reconnect", theme::error_color());
        }
    });
    ui.add_space(6.0);

    let query = state.log_search.to_lowercase();
    egui::Frame::none()
        .fill(theme::console_bg_color())
        .stroke(egui::Stroke::new(1.0_f32, theme::border_color()))
        .rounding(egui::Rounding::same(theme::RADIUS_SM))
        .inner_margin(egui::Margin::same(8.0))
        .show(ui, |ui| {
            if state.container_logs.is_truncated() {
                ui.colored_label(
                    theme::muted_fg(),
                    crate::docker::logs::LOG_TRUNCATION_BANNER,
                );
            }
            egui::ScrollArea::vertical()
                .id_salt("container-logs-scroll")
                .max_height(280.0)
                .stick_to_bottom(state.log_auto_scroll)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let mut count = 0;
                    for entry in state.container_logs.iter() {
                        match entry.stream {
                            LogStream::StdOut if !state.log_show_stdout => continue,
                            LogStream::StdErr if !state.log_show_stderr => continue,
                            _ => {}
                        }
                        if !query.is_empty() && !entry.message.to_lowercase().contains(&query) {
                            continue;
                        }
                        count += 1;
                        let color = match entry.stream {
                            LogStream::StdErr => egui::Color32::from_rgb(248, 129, 122),
                            _ => egui::Color32::from_rgb(214, 222, 235),
                        };
                        ui.label(
                            egui::RichText::new(entry.format_line(state.log_show_timestamps))
                                .monospace()
                                .size(11.5)
                                .color(color),
                        );
                    }
                    if count == 0 {
                        ui.label(
                            egui::RichText::new("No log lines available for the active filter.")
                                .monospace()
                                .small()
                                .color(theme::muted_fg()),
                        );
                    }
                });
        });
}

fn render_tab_inspect(ui: &mut egui::Ui, state: &mut AppState) {
    let Some(insp) = &state.inspected_container else {
        loading_state(ui, "Fetching container inspect payload...");
        return;
    };
    let json = serde_json::to_string_pretty(insp).unwrap_or_else(|_| format!("{insp:#?}"));
    ui.horizontal(|ui| {
        search_field(ui, &mut state.inspect_search, "Filter JSON lines...", 220.0);
        if ui.small_button("Copy JSON").clicked() {
            ui.output_mut(|o| o.copied_text = json.clone());
        }
    });
    ui.add_space(6.0);
    let q = state.inspect_search.to_lowercase();
    egui::Frame::none()
        .fill(theme::console_bg_color())
        .stroke(egui::Stroke::new(1.0_f32, theme::border_color()))
        .rounding(egui::Rounding::same(theme::RADIUS_SM))
        .inner_margin(egui::Margin::same(8.0))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("container-inspect-scroll")
                .max_height(300.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let display = if q.is_empty() {
                        json
                    } else {
                        json.lines()
                            .filter(|l| l.to_lowercase().contains(&q))
                            .collect::<Vec<_>>()
                            .join("\n")
                    };
                    ui.label(
                        egui::RichText::new(display)
                            .monospace()
                            .size(11.0)
                            .color(egui::Color32::from_rgb(205, 218, 232)),
                    );
                });
        });
}

fn render_tab_terminal(
    ui: &mut egui::Ui,
    state: &mut AppState,
    active_id: &str,
    command_tx: &Sender<Command>,
) {
    ui.horizontal_wrapped(|ui| {
        if state.terminal.active {
            status_badge(
                ui,
                &format!("SHELL: {}", state.terminal.shell),
                theme::ok_color(),
            );
            if ui.small_button("Disconnect").clicked() {
                let _ = command_tx.try_send(Command::StopExecSession);
                state.terminal.active = false;
            }
            if ui.small_button("Ctrl+C").clicked() {
                let _ = command_tx.try_send(Command::SendExecInput(vec![0x03]));
            }
        } else {
            status_badge(ui, "DISCONNECTED", theme::muted_fg());
            if ui.small_button("Connect Shell").clicked() {
                state.terminal.output.clear();
                state.terminal.error = None;
                state.terminal.exit_code = None;
                let shell = (!state.settings.default_shell.trim().is_empty())
                    .then(|| state.settings.default_shell.clone());
                let _ = command_tx.try_send(Command::StartExecSession {
                    container_id: active_id.to_string(),
                    shell,
                    cols: state.terminal.cols,
                    rows: state.terminal.rows,
                });
            }
        }
        if ui.small_button("Clear").clicked() {
            state.terminal.output.clear();
        }
        if let Some(code) = state.terminal.exit_code {
            ui.label(
                egui::RichText::new(format!("Exit code: {code}"))
                    .small()
                    .color(theme::muted_fg()),
            );
        }
    });

    if let Some(err) = &state.terminal.error {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(err).small().color(theme::error_color()));
    }

    ui.add_space(6.0);
    egui::Frame::none()
        .fill(theme::console_bg_color())
        .stroke(egui::Stroke::new(1.0_f32, theme::border_color()))
        .rounding(egui::Rounding::same(theme::RADIUS_SM))
        .inner_margin(egui::Margin::same(8.0))
        .show(ui, |ui| {
            let available = ui.available_size();
            let font = egui::FontId::monospace(11.5);
            let char_width = ui.fonts(|fonts| fonts.glyph_width(&font, 'W')).max(1.0);
            let line_height = ui.fonts(|fonts| fonts.row_height(&font)).max(1.0);
            let cols = ((available.x / char_width).floor() as u16).clamp(20, 500);
            let rows = ((available.y / line_height).floor() as u16).clamp(10, 200);
            if (cols, rows) != (state.terminal.cols, state.terminal.rows) {
                state.terminal.cols = cols;
                state.terminal.rows = rows;
                if state.terminal.active {
                    let _ = command_tx.try_send(Command::ResizeExec { cols, rows });
                }
            }
            egui::ScrollArea::vertical()
                .id_salt("container-terminal-scroll")
                .max_height(available.y)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let text = if state.terminal.output.is_empty() {
                        "Interactive Docker Exec terminal ready. Click 'Connect Shell' if not attached."
                    } else {
                        &state.terminal.output
                    };
                    ui.label(
                        egui::RichText::new(text)
                            .monospace()
                            .size(11.5)
                            .color(egui::Color32::from_rgb(220, 232, 240)),
                    );
                });
        });

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let resp = ui.add_enabled(
            state.terminal.active,
            egui::TextEdit::singleline(&mut state.terminal.input)
                .desired_width(ui.available_width() - 80.0)
                .font(egui::TextStyle::Monospace)
                .hint_text("Type shell command and press Enter..."),
        );
        let send_clicked = ui
            .add_enabled(state.terminal.active, egui::Button::new("Send"))
            .clicked();
        let enter_pressed = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (send_clicked || enter_pressed) && state.terminal.active {
            let cmd = std::mem::take(&mut state.terminal.input);
            if !cmd.is_empty() {
                state.terminal.history.push(cmd.clone());
            }
            let mut bytes = cmd.into_bytes();
            bytes.push(b'\n');
            let _ = command_tx.try_send(Command::SendExecInput(bytes));
            resp.request_focus();
        }
    });
}

fn render_tab_stats(
    ui: &mut egui::Ui,
    state: &AppState,
    active_id: &str,
    command_tx: &Sender<Command>,
) {
    let Some(stats) = state.container_stats.get(active_id) else {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(
                    "Stats are unavailable until the container is running and sampled.",
                )
                .small()
                .color(theme::muted_fg()),
            );
            if ui.small_button("Sample now").clicked() {
                let _ = command_tx.try_send(Command::FetchContainerStats(active_id.to_string()));
            }
        });
        return;
    };

    ui.columns(2, |cols| {
        sparkline_chart(
            &mut cols[0],
            &state.active_cpu_history,
            100.0,
            64.0,
            theme::accent_color(),
            &format!(
                "CPU {}",
                stats
                    .cpu_percent
                    .map(|v| format!("{v:.2}%"))
                    .unwrap_or_else(|| "n/a".into())
            ),
        );
        sparkline_chart(
            &mut cols[1],
            &state.active_mem_history,
            100.0,
            64.0,
            theme::info_color(),
            &format!(
                "Memory {}",
                stats
                    .memory_percent()
                    .map(|v| format!("{v:.1}%"))
                    .unwrap_or_else(|| "n/a".into())
            ),
        );
    });
    ui.add_space(8.0);
    egui::Grid::new("container-stats-kv")
        .num_columns(2)
        .spacing([18.0, 4.0])
        .show(ui, |ui| {
            kv_row(
                ui,
                "Memory Usage",
                &match (stats.memory_usage_bytes, stats.memory_limit_bytes) {
                    (Some(u), Some(l)) => format!("{} / {}", format_bytes(u), format_bytes(l)),
                    (Some(u), None) => format_bytes(u),
                    _ => "n/a".into(),
                },
            );
            kv_row(
                ui,
                "Network RX / TX",
                &format!(
                    "{} / {}",
                    format_bytes(stats.network_rx_bytes),
                    format_bytes(stats.network_tx_bytes)
                ),
            );
            kv_row(
                ui,
                "Block Read / Write",
                &format!(
                    "{} / {}",
                    format_bytes(stats.block_read_bytes),
                    format_bytes(stats.block_write_bytes)
                ),
            );
            kv_row(
                ui,
                "PIDs",
                &stats
                    .pids
                    .map(|p| p.to_string())
                    .or_else(|| stats.num_procs.map(|p| p.to_string()))
                    .unwrap_or_else(|| "n/a".into()),
            );
        });
}

fn render_tab_env(ui: &mut egui::Ui, state: &mut AppState) {
    let Some(envs) = state
        .inspected_container
        .as_ref()
        .and_then(|i| i.config.as_ref()?.env.as_ref())
    else {
        ui.label(
            egui::RichText::new("No environment variables reported.")
                .small()
                .color(theme::muted_fg()),
        );
        return;
    };
    ui.checkbox(&mut state.show_env_secrets, "Reveal sensitive values");
    ui.add_space(4.0);
    egui::ScrollArea::vertical()
        .id_salt("container-env-scroll")
        .max_height(260.0)
        .show(ui, |ui| {
            egui::Grid::new("container-env-grid")
                .num_columns(2)
                .striped(true)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    for entry in envs {
                        let (k, v) = entry.split_once('=').unwrap_or((entry, ""));
                        let sensitive = {
                            let kl = k.to_ascii_lowercase();
                            kl.contains("secret")
                                || kl.contains("password")
                                || kl.contains("token")
                                || kl.contains("key")
                        };
                        let shown = if sensitive && !state.show_env_secrets {
                            "••••••••"
                        } else {
                            v
                        };
                        kv_row(ui, k, shown);
                    }
                });
        });
}

fn render_tab_ports(ui: &mut egui::Ui, _state: &AppState, summary: Option<&ContainerSummary>) {
    let Some(ports) = summary
        .and_then(|s| s.ports.as_ref())
        .filter(|p| !p.is_empty())
    else {
        ui.label(
            egui::RichText::new("No exposed or published ports.")
                .small()
                .color(theme::muted_fg()),
        );
        return;
    };
    egui::Grid::new("container-ports-grid")
        .num_columns(3)
        .striped(true)
        .spacing([16.0, 4.0])
        .show(ui, |ui| {
            ui.label(egui::RichText::new("Container Port").small().strong());
            ui.label(egui::RichText::new("Host Binding").small().strong());
            ui.label(egui::RichText::new("Protocol").small().strong());
            ui.end_row();
            for p in ports {
                ui.label(
                    egui::RichText::new(p.private_port.to_string())
                        .small()
                        .monospace(),
                );
                let host = match (&p.ip, p.public_port) {
                    (Some(ip), Some(pub_p)) => format!("{ip}:{pub_p}"),
                    (None, Some(pub_p)) => pub_p.to_string(),
                    _ => "(not published)".into(),
                };
                ui.label(egui::RichText::new(host).small().monospace());
                ui.label(
                    egui::RichText::new(p.typ.as_ref().map(|t| t.as_ref()).unwrap_or("tcp"))
                        .small(),
                );
                ui.end_row();
            }
        });
}

fn render_tab_mounts(ui: &mut egui::Ui, state: &AppState) {
    let Some(mounts) = state
        .inspected_container
        .as_ref()
        .and_then(|i| i.mounts.as_ref())
        .filter(|m| !m.is_empty())
    else {
        ui.label(
            egui::RichText::new("No mounts attached to this container.")
                .small()
                .color(theme::muted_fg()),
        );
        return;
    };
    egui::Grid::new("container-mounts-grid")
        .num_columns(4)
        .striped(true)
        .spacing([14.0, 4.0])
        .show(ui, |ui| {
            ui.label(egui::RichText::new("Type").small().strong());
            ui.label(egui::RichText::new("Source / Name").small().strong());
            ui.label(egui::RichText::new("Destination").small().strong());
            ui.label(egui::RichText::new("Mode").small().strong());
            ui.end_row();
            for m in mounts {
                ui.label(
                    egui::RichText::new(m.typ.as_ref().map(|t| t.as_ref()).unwrap_or("-")).small(),
                );
                ui.label(
                    egui::RichText::new(m.name.as_deref().or(m.source.as_deref()).unwrap_or("-"))
                        .small()
                        .monospace(),
                );
                ui.label(
                    egui::RichText::new(m.destination.as_deref().unwrap_or("-"))
                        .small()
                        .monospace(),
                );
                ui.label(
                    egui::RichText::new(if m.rw.unwrap_or(true) { "rw" } else { "ro" }).small(),
                );
                ui.end_row();
            }
        });
}

fn render_tab_networks(
    ui: &mut egui::Ui,
    state: &AppState,
    active_id: &str,
    command_tx: &Sender<Command>,
) {
    let nets = state
        .inspected_container
        .as_ref()
        .and_then(|i| i.network_settings.as_ref()?.networks.as_ref());

    if let Some(map) = nets
        && !map.is_empty()
    {
        egui::Grid::new("container-attached-nets")
            .num_columns(4)
            .striped(true)
            .spacing([14.0, 4.0])
            .show(ui, |ui| {
                ui.label(egui::RichText::new("Network").small().strong());
                ui.label(egui::RichText::new("IP Address").small().strong());
                ui.label(egui::RichText::new("Gateway").small().strong());
                ui.label("");
                ui.end_row();
                for (net_name, ep) in map {
                    ui.label(egui::RichText::new(net_name).small().strong());
                    ui.label(
                        egui::RichText::new(ep.ip_address.as_deref().unwrap_or("-"))
                            .small()
                            .monospace(),
                    );
                    ui.label(
                        egui::RichText::new(ep.gateway.as_deref().unwrap_or("-"))
                            .small()
                            .monospace(),
                    );
                    if ui.small_button("Disconnect").clicked() {
                        let _ = command_tx.try_send(Command::DisconnectNetwork(
                            net_name.clone(),
                            active_id.to_string(),
                        ));
                    }
                    ui.end_row();
                }
            });
    } else {
        ui.label(
            egui::RichText::new("Not attached to any networks.")
                .small()
                .color(theme::muted_fg()),
        );
    }
}

fn render_create_container_modal(
    ctx: &egui::Context,
    state: &mut AppState,
    command_tx: &Sender<Command>,
) {
    if !state.create_container_open {
        return;
    }
    let mut open = state.create_container_open;
    egui::Window::new("Create Container")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .default_width(580.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("create-container-scroll")
                .max_height(520.0)
                .show(ui, |ui| {
                    // 1. Image & Basic Info (selector + suggestions)
                    ui.label(egui::RichText::new("1. Image & Identity").small().strong());
                    egui::Grid::new("create-container-basic")
                        .num_columns(2)
                        .spacing([12.0, 6.0])
                        .show(ui, |ui| {
                            ui.label("Image *");
                            ui.horizontal_wrapped(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(
                                        &mut state.create_container_spec.image,
                                    )
                                    .desired_width(210.0)
                                    .hint_text("select or enter image"),
                                );
                                egui::ComboBox::from_id_salt("create-local-image-picker")
                                    .selected_text("Local / Suggested")
                                    .show_ui(ui, |ui| {
                                        for img in &state.images {
                                            for t in &img.repo_tags {
                                                if t != "<none>:<none>" {
                                                    ui.selectable_value(
                                                        &mut state.create_container_spec.image,
                                                        t.clone(),
                                                        t,
                                                    );
                                                }
                                            }
                                        }
                                        ui.separator();
                                        for suggested in [
                                            "nginx:alpine",
                                            "redis:7-alpine",
                                            "postgres:16-alpine",
                                            "alpine:latest",
                                        ] {
                                            ui.selectable_value(
                                                &mut state.create_container_spec.image,
                                                suggested.into(),
                                                format!("{suggested} (suggested)"),
                                            );
                                        }
                                    });
                            });
                            ui.end_row();

                            ui.label("Container Name");
                            ui.add(
                                egui::TextEdit::singleline(&mut state.create_container_spec.name)
                                    .desired_width(280.0)
                                    .hint_text("optional"),
                            );
                            ui.end_row();
                        });

                    ui.add_space(8.0);
                    ui.separator();

                    // 2. Port Mapping Builder
                    ui.label(egui::RichText::new("2. Ports").small().strong());
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.create_port_host)
                                .desired_width(70.0)
                                .hint_text("Host"),
                        );
                        ui.label("->");
                        ui.add(
                            egui::TextEdit::singleline(&mut state.create_port_container)
                                .desired_width(70.0)
                                .hint_text("Container"),
                        );
                        egui::ComboBox::from_id_salt("create-port-proto")
                            .selected_text(&state.create_port_proto)
                            .width(60.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut state.create_port_proto,
                                    "tcp".into(),
                                    "tcp",
                                );
                                ui.selectable_value(
                                    &mut state.create_port_proto,
                                    "udp".into(),
                                    "udp",
                                );
                            });
                        if ui.small_button("+ Add Port").clicked()
                            && !state.create_port_host.trim().is_empty()
                            && !state.create_port_container.trim().is_empty()
                        {
                            let mapping = format!(
                                "{}:{}/{}",
                                state.create_port_host.trim(),
                                state.create_port_container.trim(),
                                state.create_port_proto
                            );
                            state.create_container_spec.ports.push(mapping);
                        }
                    });
                    let mut remove_port: Option<usize> = None;
                    for (idx, p) in state.create_container_spec.ports.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(p).small().monospace());
                            if ui.small_button("Remove").clicked() {
                                remove_port = Some(idx);
                            }
                        });
                    }
                    if let Some(i) = remove_port {
                        state.create_container_spec.ports.remove(i);
                    }

                    ui.add_space(8.0);
                    ui.separator();

                    // 3. Volumes & Bind Mounts (Folder Picker + Volume Selector)
                    ui.label(
                        egui::RichText::new("3. Storage & Bind Mounts")
                            .small()
                            .strong(),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new("Container path:").small());
                        ui.add(
                            egui::TextEdit::singleline(&mut state.create_mount_dest)
                                .desired_width(120.0)
                                .hint_text("/app"),
                        );
                        if ui.small_button("Browse Host Folder...").clicked() {
                            let _ = command_tx.try_send(Command::PickMountFolder);
                        }
                        if !state.volumes.is_empty() {
                            egui::ComboBox::from_id_salt("create-volume-picker")
                                .selected_text("+ Attach Volume")
                                .show_ui(ui, |ui| {
                                    for v in &state.volumes {
                                        if ui.selectable_label(false, &v.name).clicked() {
                                            let dest = if state.create_mount_dest.trim().is_empty()
                                            {
                                                "/data"
                                            } else {
                                                state.create_mount_dest.trim()
                                            };
                                            state
                                                .create_container_spec
                                                .mounts
                                                .push(format!("{}:{dest}", v.name));
                                        }
                                    }
                                });
                        }
                    });
                    let mut remove_mount: Option<usize> = None;
                    for (idx, m) in state.create_container_spec.mounts.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(m).small().monospace());
                            if ui.small_button("Remove").clicked() {
                                remove_mount = Some(idx);
                            }
                        });
                    }
                    if let Some(i) = remove_mount {
                        state.create_container_spec.mounts.remove(i);
                    }

                    ui.add_space(8.0);
                    ui.separator();

                    // 4. Environment Variables (+ Import .env + Duplicate check)
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("4. Environment").small().strong());
                        if ui.small_button("Import .env...").clicked() {
                            let _ = command_tx.try_send(Command::PickEnvFile);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.create_env_key)
                                .desired_width(130.0)
                                .hint_text("KEY"),
                        );
                        ui.label("=");
                        ui.add(
                            egui::TextEdit::singleline(&mut state.create_env_val)
                                .desired_width(160.0)
                                .hint_text("VALUE"),
                        );
                        if ui.small_button("+ Add Env").clicked()
                            && !state.create_env_key.trim().is_empty()
                        {
                            let key = state.create_env_key.trim().to_string();
                            state.create_container_spec.env.retain(|e| {
                                e.split_once('=').map(|(k, _)| k != key).unwrap_or(true)
                            });
                            state
                                .create_container_spec
                                .env
                                .push(format!("{key}={}", state.create_env_val.trim()));
                            state.create_env_key.clear();
                            state.create_env_val.clear();
                        }
                    });
                    let mut remove_env: Option<usize> = None;
                    for (idx, e) in state.create_container_spec.env.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let (k, _) = e.split_once('=').unwrap_or((e, ""));
                            let shown = crate::ai::context::redact_sensitive_line(e);
                            ui.label(egui::RichText::new(shown).small().monospace());
                            if ui.small_button("Remove").on_hover_text(k).clicked() {
                                remove_env = Some(idx);
                            }
                        });
                    }
                    if let Some(i) = remove_env {
                        state.create_container_spec.env.remove(i);
                    }

                    ui.add_space(8.0);
                    ui.separator();

                    // 5. Network & Progressive Advanced Options
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("5. Network & Policy").small().strong());
                        egui::ComboBox::from_id_salt("create-network-picker")
                            .selected_text(if state.create_container_spec.network.is_empty() {
                                "Default (bridge)".into()
                            } else {
                                state.create_container_spec.network.clone()
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut state.create_container_spec.network,
                                    String::new(),
                                    "Default (bridge)",
                                );
                                for n in &state.networks {
                                    if let Some(name) = &n.name {
                                        ui.selectable_value(
                                            &mut state.create_container_spec.network,
                                            name.clone(),
                                            name,
                                        );
                                    }
                                }
                            });

                        egui::ComboBox::from_id_salt("create-restart-policy")
                            .selected_text(
                                if state.create_container_spec.restart_policy.is_empty() {
                                    "Restart: no"
                                } else {
                                    &state.create_container_spec.restart_policy
                                },
                            )
                            .show_ui(ui, |ui| {
                                for p in ["no", "always", "unless-stopped", "on-failure"] {
                                    ui.selectable_value(
                                        &mut state.create_container_spec.restart_policy,
                                        p.into(),
                                        p,
                                    );
                                }
                            });
                    });

                    ui.label(egui::RichText::new("6. Command Override").small().strong());
                    ui.label(
                        egui::RichText::new(
                            "Leave both fields empty to use the image's Entrypoint and Cmd.",
                        )
                        .small()
                        .color(theme::muted_fg()),
                    );
                    ui.horizontal(|ui| {
                        ui.label("Command");
                        ui.add(
                            egui::TextEdit::singleline(&mut state.create_container_spec.command)
                                .desired_width(220.0)
                                .hint_text("optional Cmd override"),
                        );
                        ui.label("Arguments");
                        ui.add(
                            egui::TextEdit::singleline(&mut state.create_container_spec.arguments)
                                .desired_width(220.0)
                                .hint_text("optional arguments"),
                        );
                    });

                    if let Some(error) = &state.create_container_error {
                        ui.add_space(5.0);
                        ui.label(
                            egui::RichText::new(error)
                                .small()
                                .color(theme::error_color()),
                        );
                    }

                    ui.add_space(6.0);
                    ui.checkbox(
                        &mut state.create_container_spec.auto_start,
                        "Start container immediately after creation",
                    );
                });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            !state.create_container_busy,
                            egui::Button::new(
                                egui::RichText::new(if state.create_container_busy {
                                    "Inspecting image..."
                                } else {
                                    "Create Container"
                                })
                                .color(egui::Color32::WHITE)
                                .strong(),
                            )
                            .fill(theme::accent_color()),
                        )
                        .clicked()
                    {
                        let spec = state.create_container_spec.clone();
                        match spec.validate() {
                            Ok(()) => match command_tx.try_send(Command::CreateContainer(spec)) {
                                Ok(()) => {
                                    state.create_container_busy = true;
                                    state.create_container_error = None;
                                }
                                Err(error) => state.push_notification(
                                    crate::state::app_state::NotificationLevel::Error,
                                    "Container not created",
                                    format!("The runtime could not queue the request: {error}"),
                                ),
                            },
                            Err(error) => state.push_notification(
                                crate::state::app_state::NotificationLevel::Error,
                                "Container settings need attention",
                                error,
                            ),
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        state.create_container_open = false;
                    }
                });
            });
        });
    if !open {
        state.create_container_open = false;
        state.create_container_error = None;
    }
}

fn render_rename_modal(ctx: &egui::Context, state: &mut AppState, command_tx: &Sender<Command>) {
    let Some((id, mut new_name)) = state.rename_dialog_target.clone() else {
        return;
    };
    let mut keep_open = true;
    egui::Window::new("Rename Container")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .fixed_size(egui::vec2(360.0, 100.0))
        .show(ctx, |ui| {
            ui.label("New container name:");
            ui.add(egui::TextEdit::singleline(&mut new_name).desired_width(320.0));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Rename").clicked() && !new_name.trim().is_empty() {
                        let _ = command_tx
                            .try_send(Command::RenameContainer(id.clone(), new_name.trim().into()));
                        keep_open = false;
                    }
                    if ui.button("Cancel").clicked() {
                        keep_open = false;
                    }
                });
            });
        });
    if keep_open {
        state.rename_dialog_target = Some((id, new_name));
    } else {
        state.rename_dialog_target = None;
    }
}

fn short_id(id: &str) -> String {
    let s = id.trim_start_matches("sha256:");
    if s.len() > 12 {
        s[..12].to_string()
    } else {
        s.to_string()
    }
}
