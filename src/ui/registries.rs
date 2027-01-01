// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Container registry profiles and secure OS credential management page.

use crate::cloud::authentication::{
    RegistryProfile, credential_store_status, delete_secret, profiles_path, save_profiles,
    store_secret,
};
use crate::state::app_state::{AppState, ConfirmAction, NotificationLevel};
use crate::ui::components::{kv_row, page_header, status_badge, surface};
use crate::ui::theme;

pub fn render_registries(ui: &mut egui::Ui, state: &mut AppState) {
    page_header(
        ui,
        "Registries",
        "Manage Docker Hub and custom registry accounts using secure OS credential storage",
    );

    surface(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Credential Store:").small().strong());
            let (store_name, available) = credential_store_status();
            status_badge(
                ui,
                store_name,
                if available {
                    theme::ok_color()
                } else {
                    theme::warn_color()
                },
            );
        });
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(format!(
                "Profile metadata (label, URL, username) is stored in {}. Passwords and access tokens are never written to disk in plaintext and never logged.",
                profiles_path().display()
            ))
            .small()
            .color(theme::muted_fg()),
        );
    });

    ui.add_space(10.0);

    // Add / Update registry profile form
    surface(ui, |ui| {
        ui.label(
            egui::RichText::new("Add Registry Profile")
                .strong()
                .size(14.5),
        );
        ui.add_space(6.0);
        egui::Grid::new("registry-add-form")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label(egui::RichText::new("Provider Preset").small());
                egui::ComboBox::from_id_salt("registry-provider-preset")
                    .selected_text("Select provider...")
                    .show_ui(ui, |ui| {
                        for (name, url) in [
                            ("Docker Hub", "https://index.docker.io/v1/"),
                            ("GitHub Container Registry (ghcr.io)", "ghcr.io"),
                            ("Quay.io", "quay.io"),
                            ("GitLab Registry", "registry.gitlab.com"),
                        ] {
                            if ui.selectable_label(false, name).clicked() {
                                state.reg_new_label = name.into();
                                state.reg_new_server = url.into();
                            }
                        }
                    });
                ui.end_row();
                ui.label(egui::RichText::new("Label").small());
                ui.add(
                    egui::TextEdit::singleline(&mut state.reg_new_label)
                        .desired_width(280.0)
                        .hint_text("e.g. Docker Hub (Personal)"),
                );
                ui.end_row();
                ui.label(egui::RichText::new("Registry URL").small());
                ui.add(
                    egui::TextEdit::singleline(&mut state.reg_new_server)
                        .desired_width(280.0)
                        .hint_text("https://index.docker.io/v1/ or ghcr.io"),
                );
                ui.end_row();
                ui.label(egui::RichText::new("Username").small());
                ui.add(
                    egui::TextEdit::singleline(&mut state.reg_new_username)
                        .desired_width(280.0)
                        .hint_text("username"),
                );
                ui.end_row();
                ui.label(egui::RichText::new("Password / Token").small());
                ui.add(
                    egui::TextEdit::singleline(&mut state.reg_new_secret)
                        .password(true)
                        .desired_width(280.0)
                        .hint_text("stored in OS credential store"),
                );
                ui.end_row();
            });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Save Profile & Credentials").clicked() {
                let label = if state.reg_new_label.trim().is_empty() {
                    state.reg_new_server.trim().to_string()
                } else {
                    state.reg_new_label.trim().to_string()
                };
                let server = state.reg_new_server.trim().to_string();
                let username = state.reg_new_username.trim().to_string();
                let secret = std::mem::take(&mut state.reg_new_secret);

                if server.is_empty() || username.is_empty() {
                    state.reg_status_message =
                        Some("Registry URL and username are required.".into());
                } else {
                    let profile = RegistryProfile {
                        id: uuid::Uuid::new_v4().to_string(),
                        label: label.clone(),
                        server_address: server,
                        username: username.clone(),
                        has_saved_credential: false,
                    };
                    let mut cred_saved = false;
                    if !secret.is_empty() {
                        match store_secret(&profile.credential_target(), &username, &secret) {
                            Ok(()) => {
                                cred_saved = true;
                            }
                            Err(e) => {
                                state.reg_status_message = Some(e);
                            }
                        }
                    }
                    let mut saved = profile;
                    saved.has_saved_credential = cred_saved;
                    state.registry_profiles.push(saved);
                    match save_profiles(&state.registry_profiles) {
                        Ok(()) => {
                            state.reg_new_label.clear();
                            state.reg_new_username.clear();
                            state.push_notification(
                                NotificationLevel::Success,
                                "Registry saved",
                                if cred_saved {
                                    format!("'{label}' saved with OS credential.")
                                } else {
                                    format!("'{label}' saved (metadata only).")
                                },
                            );
                        }
                        Err(e) => {
                            state.reg_status_message =
                                Some(format!("Failed to save profile metadata: {e}"));
                        }
                    }
                }
            }
            if let Some(msg) = &state.reg_status_message {
                ui.label(egui::RichText::new(msg).small().color(theme::warn_color()));
            }
        });
    });

    ui.add_space(10.0);

    // Configured Profiles List
    surface(ui, |ui| {
        ui.label(
            egui::RichText::new("Configured Profiles")
                .strong()
                .size(14.5),
        );
        ui.add_space(6.0);
        if state.registry_profiles.is_empty() {
            ui.label(
                egui::RichText::new(
                    "No registry profiles configured. Anonymous Docker Hub pulls work without sign-in.",
                )
                .small()
                .color(theme::muted_fg()),
            );
        } else {
            let mut logout_idx: Option<usize> = None;
            for (idx, p) in state.registry_profiles.iter().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(&p.label).strong().small());
                        egui::Grid::new(format!("reg-kv-{}", p.id))
                            .num_columns(2)
                            .spacing([12.0, 2.0])
                            .show(ui, |ui| {
                                kv_row(ui, "Server", &p.server_address);
                                kv_row(ui, "User", &p.username);
                            });
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Delete").clicked() {
                            state.confirm_action = Some(ConfirmAction::DeleteRegistry {
                                id: p.id.clone(),
                                label: p.label.clone(),
                            });
                        }
                        if p.has_saved_credential
                            && ui.small_button("Logout / Clear Secret").clicked()
                        {
                            logout_idx = Some(idx);
                        }
                        status_badge(
                            ui,
                            if p.has_saved_credential {
                                "SIGNED IN"
                            } else {
                                "NO SECRET"
                            },
                            if p.has_saved_credential {
                                theme::ok_color()
                            } else {
                                theme::muted_fg()
                            },
                        );
                    });
                });
                ui.separator();
            }
            if let Some(idx) = logout_idx {
                let target = state.registry_profiles[idx].credential_target();
                match delete_secret(&target) {
                    Ok(()) => {
                        state.registry_profiles[idx].has_saved_credential = false;
                        state.push_notification(
                            NotificationLevel::Info,
                            "Logged out",
                            "Removed saved secret from OS credential store.",
                        );
                    }
                    Err(e) => {
                        state.reg_status_message = Some(e);
                    }
                }
            }
        }
    });
}
