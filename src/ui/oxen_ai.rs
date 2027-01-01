// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Oxen AI workspace — modular, Docker-aware AI assistant with OS credential
//! storage and explicit confirmation for any proposed Docker action.

use crate::ai::context::build_docker_context_summary;
use crate::ai::{AiProfile, AiProposedAction, AiProviderKind, AiRole, save_ai_profiles};
use crate::cloud::authentication::credential_store_status;
use crate::runtime::events::Command;
use crate::state::app_state::{AppState, ConfirmAction, NotificationLevel};
use crate::ui::components::{page_header_with_actions, status_badge, surface};
use crate::ui::theme;
use tokio::sync::mpsc::Sender;

pub fn render_oxen_ai(ui: &mut egui::Ui, state: &mut AppState, command_tx: &Sender<Command>) {
    page_header_with_actions(
        ui,
        "Oxen AI",
        "Optional Docker-aware assistant (Ollama, OpenAI, Anthropic, Gemini, or custom endpoints)",
        |ui| {
            if ui.button("Detect Local Ollama").clicked() {
                let _ = command_tx.try_send(Command::DetectOllama(
                    AiProviderKind::Ollama.default_endpoint().into(),
                ));
            }
            if !state.ai_messages.is_empty() {
                ui.add_enabled_ui(!state.ai_loading, |ui| {
                    if ui.button("Clear Chat").clicked()
                        && let Err(error) = state.clear_active_ai_conversation()
                    {
                        state.push_notification(
                            NotificationLevel::Error,
                            "AI history not saved",
                            error,
                        );
                    }
                });
            }
        },
    );

    let active_profile = state
        .ai_profiles
        .iter()
        .find(|p| p.id == state.settings.active_ai_profile_id)
        .or_else(|| state.ai_profiles.first())
        .cloned();

    // Offline / Setup screen when no AI provider is configured yet
    if active_profile.is_none() {
        render_ai_setup_panel(ui, state, command_tx);
        return;
    }

    let profile = active_profile.unwrap();

    // Conversation history controls. Selecting, creating, and deleting a chat
    // goes through AppState so the visible transcript and durable history stay in sync.
    surface(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            let active_id = state.active_ai_conversation_id.clone();
            let active_title = state
                .ai_conversations
                .iter()
                .find(|conversation| Some(conversation.id.as_str()) == active_id.as_deref())
                .map(|conversation| conversation.title.as_str())
                .unwrap_or("No conversation");
            let mut selected_id = active_id.clone().unwrap_or_default();
            ui.add_enabled_ui(!state.ai_loading, |ui| {
                egui::ComboBox::from_id_salt("oxen-ai-conversation-history")
                    .selected_text(active_title)
                    .show_ui(ui, |ui| {
                        for conversation in &state.ai_conversations {
                            ui.selectable_value(
                                &mut selected_id,
                                conversation.id.clone(),
                                &conversation.title,
                            );
                        }
                    });
            });
            if Some(selected_id.as_str()) != active_id.as_deref()
                && !selected_id.is_empty()
                && let Err(error) = state.select_ai_conversation(&selected_id)
            {
                state.push_notification(NotificationLevel::Error, "Conversation not opened", error);
            }
            ui.add_enabled_ui(!state.ai_loading, |ui| {
                if ui.button("New Chat").clicked()
                    && let Err(error) = state.create_ai_conversation(profile.kind, &profile.model)
                {
                    state.push_notification(
                        NotificationLevel::Error,
                        "Conversation not created",
                        error,
                    );
                }
            });
            ui.add_enabled_ui(state.active_ai_conversation_id.is_some(), |ui| {
                let rename = ui.add(
                    egui::TextEdit::singleline(&mut state.ai_conversation_rename_draft)
                        .desired_width(180.0)
                        .hint_text("Conversation title"),
                );
                if (ui.small_button("Rename").clicked()
                    || (rename.lost_focus()
                        && ui.input(|input| input.key_pressed(egui::Key::Enter))))
                    && let Err(error) = state
                        .rename_active_ai_conversation(&state.ai_conversation_rename_draft.clone())
                {
                    state.push_notification(
                        NotificationLevel::Warning,
                        "Conversation not renamed",
                        error,
                    );
                }
                ui.add_enabled_ui(!state.ai_loading, |ui| {
                    if ui.small_button("Delete Chat").clicked()
                        && let Err(error) = state.delete_active_ai_conversation()
                    {
                        state.push_notification(
                            NotificationLevel::Error,
                            "Conversation not deleted",
                            error,
                        );
                    }
                });
            });
        });
        if let Some(error) = &state.ai_conversation_storage_load_error {
            ui.label(
                egui::RichText::new(format!("Conversation history could not be loaded: {error}"))
                    .small()
                    .color(theme::error_color()),
            );
        }
    });

    ui.add_space(8.0);

    // Active Provider Bar
    surface(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Provider:").small().strong());
            let mut profile_save_error = None;
            ui.add_enabled_ui(!state.ai_loading, |ui| {
                egui::ComboBox::from_id_salt("oxen-ai-active-profile")
                    .selected_text(format!("{} ({})", profile.label, profile.model))
                    .show_ui(ui, |ui| {
                        for p in &state.ai_profiles {
                            if ui
                                .selectable_value(
                                    &mut state.settings.active_ai_profile_id,
                                    p.id.clone(),
                                    format!("{} — {}", p.label, p.model),
                                )
                                .clicked()
                                && let Err(error) = state.settings.save()
                            {
                                profile_save_error = Some(error.to_string());
                            }
                        }
                    });
            });
            if let Some(error) = profile_save_error {
                state.push_notification(
                    NotificationLevel::Error,
                    "Provider selection not saved",
                    format!(
                        "The selected provider is active for this session, but the setting could not be persisted: {error}"
                    ),
                );
            }
            if state.ai_loading {
                ui.label(
                    egui::RichText::new("Switch providers after streaming finishes.")
                        .small()
                        .color(theme::muted_fg()),
                );
            }

            if ui.small_button("Test Connection").clicked() {
                let _ = command_tx.try_send(Command::TestAiConnection(profile.clone()));
            }
            if ui.small_button("Delete Profile").clicked() {
                let id = profile.id.clone();
                if let Some(pos) = state.ai_profiles.iter().position(|p| p.id == id) {
                    let mut removed = state.ai_profiles.remove(pos);
                    let _ = removed.delete_api_key();
                    let _ = save_ai_profiles(&state.ai_profiles);
                }
            }
            ui.checkbox(
                &mut state.ai_include_docker_context,
                "Attach live Docker context (env secrets redacted)",
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                status_badge(ui, profile.kind.label(), theme::accent_color());
            });
        });

        if let Some(msg) = &state.ai_status_message {
            ui.add_space(4.0);
            ui.label(egui::RichText::new(msg).small().color(theme::info_color()));
        }
    });

    ui.add_space(8.0);

    // Quick Suggested Prompts (action-driven)
    ui.horizontal_wrapped(|ui| {
        for prompt in [
            "Why are any containers failing or stopped?",
            "Which images consume the most storage?",
            "Generate a PostgreSQL + Redis Compose configuration",
            "Summarize current Docker Engine health",
        ] {
            if ui.small_button(prompt).clicked() && !state.ai_loading {
                dispatch_ai_prompt(state, &profile, prompt.to_string(), command_tx);
            }
        }
    });

    ui.add_space(8.0);

    // Chat Transcript
    surface(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("oxen-ai-chat-scroll")
            .max_height(340.0)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if state.ai_messages.is_empty() {
                    ui.label(
                        egui::RichText::new(
                            "Ask a question below or pick a quick analysis prompt above. OxenDock never fabricates container state or executes destructive actions without your confirmation.",
                        )
                        .small()
                        .color(theme::muted_fg()),
                    );
                } else {
                    let mut action_to_execute: Option<(usize, AiProposedAction)> = None;
                    for (idx, msg) in state.ai_messages.iter().enumerate() {
                        let (who, color) = match msg.role {
                            AiRole::User => ("You", theme::info_color()),
                            AiRole::Assistant => ("Oxen AI", theme::accent_color()),
                        };
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(who).small().strong().color(color));
                            ui.label(
                                egui::RichText::new(&msg.timestamp)
                                    .size(10.0)
                                    .monospace()
                                    .color(theme::muted_fg()),
                            );
                            if let Some(tok) = &msg.token_info {
                                ui.label(
                                    egui::RichText::new(format!("· {tok}"))
                                        .size(10.0)
                                        .color(theme::muted_fg()),
                                );
                            }
                            if msg.role == AiRole::Assistant {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("Copy").clicked() {
                                            ui.output_mut(|o| {
                                                o.copied_text = msg.content.clone()
                                            });
                                        }
                                    },
                                );
                            }
                        });
                        ui.label(
                            egui::RichText::new(&msg.content)
                                .small()
                                .color(theme::text_color()),
                        );

                        if let Some(act) = &msg.proposed_action {
                            ui.add_space(4.0);
                            egui::Frame::none()
                                .fill(theme::warn_color().gamma_multiply(0.09))
                                .stroke(egui::Stroke::new(
                                    1.0_f32,
                                    theme::warn_color().gamma_multiply(0.40),
                                ))
                                .rounding(egui::Rounding::same(theme::RADIUS_SM))
                                .inner_margin(egui::Margin::same(8.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Proposed Action: {}",
                                            act.title
                                        ))
                                        .small()
                                        .strong()
                                        .color(theme::warn_color()),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!("Impact: {}", act.impact))
                                            .small(),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Docker API: {}",
                                            act.api_operation
                                        ))
                                        .size(11.0)
                                        .monospace()
                                        .color(theme::muted_fg()),
                                    );
                                    if msg.action_submitted {
                                        status_badge(ui, "SUBMITTED", theme::muted_fg());
                                    } else if ui.small_button("Confirm & Execute").clicked() {
                                        action_to_execute = Some((idx, act.clone()));
                                    }
                                });
                        }
                        ui.separator();
                    }
                    if let Some((idx, act)) = action_to_execute {
                        execute_proposed_ai_action(state, idx, &act, command_tx);
                    }
                }
                if !state.ai_streaming_buffer.is_empty() {
                    ui.label(
                        egui::RichText::new("Oxen AI (streaming...)")
                            .small()
                            .strong()
                            .color(theme::accent_color()),
                    );
                    ui.label(
                        egui::RichText::new(&state.ai_streaming_buffer)
                            .small()
                            .color(theme::text_color()),
                    );
                }
            });
    });

    ui.add_space(8.0);

    // Input Bar
    ui.horizontal(|ui| {
        let resp = ui.add_enabled(
            !state.ai_loading,
            egui::TextEdit::singleline(&mut state.ai_prompt_input)
                .desired_width(ui.available_width() - 150.0)
                .hint_text("Ask Oxen AI about containers, images, storage, or Compose..."),
        );
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if state.ai_loading {
            status_badge(ui, "STREAMING", theme::accent_color());
            if ui.button("Cancel").clicked() {
                match command_tx.try_send(Command::CancelAiPrompt) {
                    Ok(()) => {}
                    Err(tokio::sync::mpsc::error::TrySendError::Full(_)) => {
                        state.push_notification(
                            NotificationLevel::Warning,
                            "Cancellation not queued",
                            "The AI request is still running. Try cancelling again.",
                        );
                    }
                    Err(tokio::sync::mpsc::error::TrySendError::Closed(_)) => {
                        state.ai_loading = false;
                        state.ai_streaming_buffer.clear();
                        state.push_notification(
                            NotificationLevel::Error,
                            "AI request stopped",
                            "The runtime command channel is closed; the request cannot continue.",
                        );
                    }
                }
            }
        } else {
            if (ui.button("Send").clicked() || enter) && !state.ai_prompt_input.trim().is_empty() {
                let prompt = state.ai_prompt_input.clone();
                if dispatch_ai_prompt(state, &profile, prompt, command_tx) {
                    state.ai_prompt_input.clear();
                }
            }
            if let Some(last) = state.ai_last_prompt.clone()
                && ui.button("Retry").clicked()
            {
                dispatch_ai_prompt(state, &profile, last, command_tx);
            }
        }
    });

    ui.add_space(10.0);
    ui.collapsing("Configure Additional AI Provider", |ui| {
        render_ai_setup_panel(ui, state, command_tx);
    });
}

fn dispatch_ai_prompt(
    state: &mut AppState,
    profile: &AiProfile,
    prompt: String,
    command_tx: &Sender<Command>,
) -> bool {
    let trimmed = prompt.trim().to_string();
    if trimmed.is_empty() {
        return false;
    }
    let docker_context = if state.ai_include_docker_context {
        Some(build_docker_context_summary(state))
    } else {
        None
    };
    if let Err(error) = command_tx.try_send(Command::SendAiPrompt {
        profile: profile.clone(),
        prompt: trimmed.clone(),
        docker_context,
    }) {
        state.push_notification(
            NotificationLevel::Error,
            "AI prompt not sent",
            format!("The runtime could not queue the prompt: {error}"),
        );
        return false;
    }

    state.ai_last_prompt = Some(trimmed.clone());
    if state.active_ai_conversation_id.is_none()
        && let Err(error) = state.create_ai_conversation(profile.kind, &profile.model)
    {
        state.push_notification(NotificationLevel::Error, "AI history not saved", error);
    }
    if let Some(conversation) = state.ai_conversations.iter_mut().find(|conversation| {
        Some(conversation.id.as_str()) == state.active_ai_conversation_id.as_deref()
    }) {
        conversation.provider_kind = profile.kind;
        conversation.model = profile.model.clone();
        if conversation.title == "New chat" {
            conversation.title = trimmed.chars().take(48).collect();
            state.ai_conversation_rename_draft = conversation.title.clone();
        }
    }
    state.ai_messages.push(crate::ai::AiMessage {
        role: AiRole::User,
        content: trimmed,
        timestamp: crate::state::app_state::current_clock_hms(),
        created_at_ms: crate::ai::unix_timestamp_ms(),
        provider_kind: profile.kind,
        model: profile.model.clone(),
        token_info: None,
        proposed_action: None,
        action_submitted: false,
    });
    if let Err(error) = state.persist_active_ai_conversation() {
        state.push_notification(NotificationLevel::Error, "AI history not saved", error);
    }
    state.ai_loading = true;
    state.ai_streaming_buffer.clear();
    true
}

fn execute_proposed_ai_action(
    state: &mut AppState,
    msg_idx: usize,
    act: &AiProposedAction,
    command_tx: &Sender<Command>,
) {
    if let Err(error) = act.validate() {
        state.push_notification(NotificationLevel::Warning, "Invalid AI action", error);
        return;
    }
    match act.kind.as_str() {
        "start_container" if !act.target.is_empty() => {
            submit_ai_action(
                state,
                msg_idx,
                command_tx,
                Command::StartContainer(act.target.clone()),
            );
        }
        "stop_container" if !act.target.is_empty() => {
            submit_ai_action(
                state,
                msg_idx,
                command_tx,
                Command::StopContainer(act.target.clone(), 10),
            );
        }
        "restart_container" if !act.target.is_empty() => {
            submit_ai_action(
                state,
                msg_idx,
                command_tx,
                Command::RestartContainer(act.target.clone(), 10),
            );
        }
        "prune_containers" => {
            state.confirm_action = Some(ConfirmAction::PruneContainers);
        }
        "prune_images" => {
            state.confirm_action = Some(ConfirmAction::PruneImages {
                dangling_only: true,
            });
        }
        _ => {
            state.push_notification(
                NotificationLevel::Warning,
                "Invalid AI action",
                format!(
                    "The action kind '{}' is invalid. Ask Oxen AI to propose one supported action at a time.",
                    act.kind
                ),
            );
        }
    }
}

fn submit_ai_action(
    state: &mut AppState,
    msg_idx: usize,
    command_tx: &Sender<Command>,
    command: Command,
) {
    match command_tx.try_send(command) {
        Ok(()) => {
            if let Some(message) = state.ai_messages.get_mut(msg_idx) {
                message.action_submitted = true;
            }
        }
        Err(error) => state.push_notification(
            NotificationLevel::Error,
            "Action not submitted",
            format!("The runtime could not queue the action: {error}"),
        ),
    }
}

fn render_ai_setup_panel(ui: &mut egui::Ui, state: &mut AppState, command_tx: &Sender<Command>) {
    surface(ui, |ui| {
        let (store_name, store_available) = credential_store_status();
        let credential_store_message = if store_available {
            format!(
                "API keys are stored securely in {store_name} and never saved in plaintext JSON."
            )
        } else {
            format!(
                "{store_name} is unavailable. API key saving will fail until the OS credential service is available."
            )
        };
        ui.label(
            egui::RichText::new("Connect an AI Provider (Optional)")
                .strong()
                .size(14.5),
        );
        ui.label(
            egui::RichText::new(credential_store_message)
                .small()
                .color(theme::muted_fg()),
        );
        ui.add_space(8.0);

        egui::Grid::new("oxen-ai-setup-grid")
            .num_columns(2)
            .spacing([14.0, 8.0])
            .show(ui, |ui| {
                ui.label(egui::RichText::new("Provider").small());
                let prev = state.ai_new_kind;
                egui::ComboBox::from_id_salt("oxen-ai-provider-kind")
                    .selected_text(state.ai_new_kind.label())
                    .show_ui(ui, |ui| {
                        for k in AiProviderKind::all() {
                            ui.selectable_value(&mut state.ai_new_kind, k, k.label());
                        }
                    });
                if state.ai_new_kind != prev {
                    state.ai_new_endpoint = state.ai_new_kind.default_endpoint().into();
                    state.ai_new_model = state
                        .ai_new_kind
                        .default_models()
                        .first()
                        .copied()
                        .unwrap_or("")
                        .into();
                }
                ui.end_row();

                ui.label(egui::RichText::new("Label").small());
                ui.add(
                    egui::TextEdit::singleline(&mut state.ai_new_label)
                        .desired_width(280.0)
                        .hint_text(state.ai_new_kind.label()),
                );
                ui.end_row();

                ui.label(egui::RichText::new("Model").small());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.ai_new_model).desired_width(200.0),
                    );
                    let suggestions: Vec<String> = if state.ai_new_kind == AiProviderKind::Ollama
                        && !state.ai_ollama_models.is_empty()
                    {
                        state.ai_ollama_models.clone()
                    } else {
                        state
                            .ai_new_kind
                            .default_models()
                            .iter()
                            .map(|s| s.to_string())
                            .collect()
                    };
                    egui::ComboBox::from_id_salt("oxen-ai-model-presets")
                        .selected_text("Presets")
                        .show_ui(ui, |ui| {
                            for m in suggestions {
                                ui.selectable_value(&mut state.ai_new_model, m.clone(), m);
                            }
                        });
                });
                ui.end_row();

                if state.ai_new_kind.requires_api_key() {
                    ui.label(egui::RichText::new("API Key").small());
                    ui.add(
                        egui::TextEdit::singleline(&mut state.ai_new_key)
                            .password(true)
                            .desired_width(280.0)
                            .hint_text("stored in OS credential store"),
                    );
                    ui.end_row();
                }
            });

        ui.collapsing("Advanced Endpoint", |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Base URL:").small());
                ui.add(egui::TextEdit::singleline(&mut state.ai_new_endpoint).desired_width(340.0));
            });
        });

        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Save Provider").clicked() {
                let id = uuid::Uuid::new_v4().to_string();
                let label = if state.ai_new_label.trim().is_empty() {
                    state.ai_new_kind.label().to_string()
                } else {
                    state.ai_new_label.trim().to_string()
                };
                let mut profile = AiProfile {
                    id: id.clone(),
                    label,
                    kind: state.ai_new_kind,
                    endpoint: state.ai_new_endpoint.trim().to_string(),
                    model: state.ai_new_model.trim().to_string(),
                    has_api_key: false,
                };
                let key = std::mem::take(&mut state.ai_new_key);
                if !key.trim().is_empty()
                    && let Err(e) = profile.save_api_key(key.trim())
                {
                    state.ai_status_message = Some(e);
                }
                state.ai_profiles.push(profile.clone());
                state.settings.active_ai_profile_id = id;
                let _ = state.settings.save();
                let _ = save_ai_profiles(&state.ai_profiles);
                state.ai_new_label.clear();
                let _ = command_tx.try_send(Command::TestAiConnection(profile));
            }
            if state.ai_new_kind == AiProviderKind::Ollama
                && ui.button("Auto-detect Ollama Models").clicked()
            {
                let _ = command_tx.try_send(Command::DetectOllama(state.ai_new_endpoint.clone()));
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::AiMessage;
    use crate::state::settings::Settings;

    fn test_profile() -> AiProfile {
        AiProfile {
            id: "test-profile".into(),
            label: "Test provider".into(),
            kind: AiProviderKind::Ollama,
            endpoint: AiProviderKind::Ollama.default_endpoint().into(),
            model: "test-model".into(),
            has_api_key: false,
        }
    }

    #[test]
    fn failed_prompt_submission_keeps_chat_idle_and_reports_error() {
        let (command_tx, command_rx) = tokio::sync::mpsc::channel(1);
        drop(command_rx);
        let mut state = AppState::new(Settings::default());
        let submitted = dispatch_ai_prompt(
            &mut state,
            &test_profile(),
            "  inspect containers  ".into(),
            &command_tx,
        );

        assert!(!submitted);
        assert!(!state.ai_loading);
        assert!(state.ai_messages.is_empty());
        assert_eq!(
            state
                .notifications
                .front()
                .map(|notification| notification.title.as_str()),
            Some("AI prompt not sent")
        );
    }

    #[test]
    fn proposed_action_is_only_marked_submitted_after_queue_accepts_it() {
        let (command_tx, mut command_rx) = tokio::sync::mpsc::channel(1);
        let mut state = AppState::new(Settings::default());
        state.ai_messages.push(AiMessage {
            role: AiRole::Assistant,
            content: String::new(),
            timestamp: String::new(),
            created_at_ms: 0,
            provider_kind: AiProviderKind::Ollama,
            model: String::new(),
            token_info: None,
            proposed_action: None,
            action_submitted: false,
        });

        submit_ai_action(
            &mut state,
            0,
            &command_tx,
            Command::StartContainer("container-id".into()),
        );

        assert!(state.ai_messages[0].action_submitted);
        assert!(matches!(
            command_rx.try_recv(),
            Ok(Command::StartContainer(id)) if id == "container-id"
        ));
    }

    #[test]
    fn failed_action_submission_does_not_claim_the_action_was_submitted() {
        let (command_tx, command_rx) = tokio::sync::mpsc::channel(1);
        drop(command_rx);
        let mut state = AppState::new(Settings::default());
        state.ai_messages.push(AiMessage {
            role: AiRole::Assistant,
            content: String::new(),
            timestamp: String::new(),
            created_at_ms: 0,
            provider_kind: AiProviderKind::Ollama,
            model: String::new(),
            token_info: None,
            proposed_action: None,
            action_submitted: false,
        });

        submit_ai_action(
            &mut state,
            0,
            &command_tx,
            Command::StartContainer("container-id".into()),
        );

        assert!(!state.ai_messages[0].action_submitted);
        assert_eq!(
            state
                .notifications
                .front()
                .map(|notification| notification.title.as_str()),
            Some("Action not submitted")
        );
    }
}
