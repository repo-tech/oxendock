// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Oxen AI — built-in, optional AI workspace for Docker analysis and safe workflows.
//!
//! API keys are stored exclusively in the OS credential store via
//! `src/cloud/authentication.rs`, never in plaintext JSON files and never logged.

pub mod context;
pub mod conversations;
pub mod providers;

use crate::cloud::authentication::{delete_secret, has_secret, read_secret, store_secret};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AiProviderKind {
    #[default]
    Ollama,
    OpenAi,
    Anthropic,
    Gemini,
    OpenAiCompatible,
}

impl AiProviderKind {
    pub fn label(self) -> &'static str {
        match self {
            AiProviderKind::Ollama => "Ollama (Local)",
            AiProviderKind::OpenAi => "OpenAI",
            AiProviderKind::Anthropic => "Anthropic (Claude)",
            AiProviderKind::Gemini => "Google Gemini",
            AiProviderKind::OpenAiCompatible => "OpenAI-Compatible",
        }
    }

    pub fn all() -> [AiProviderKind; 5] {
        [
            AiProviderKind::Ollama,
            AiProviderKind::OpenAi,
            AiProviderKind::Anthropic,
            AiProviderKind::Gemini,
            AiProviderKind::OpenAiCompatible,
        ]
    }

    pub fn default_endpoint(self) -> &'static str {
        match self {
            AiProviderKind::Ollama => "http://127.0.0.1:11434",
            AiProviderKind::OpenAi => "https://api.openai.com/v1",
            AiProviderKind::Anthropic => "https://api.anthropic.com/v1",
            AiProviderKind::Gemini => "https://generativelanguage.googleapis.com/v1beta",
            AiProviderKind::OpenAiCompatible => "http://127.0.0.1:8080/v1",
        }
    }

    pub fn default_models(self) -> &'static [&'static str] {
        match self {
            AiProviderKind::Ollama => &["llama3.2", "qwen2.5-coder", "mistral"],
            AiProviderKind::OpenAi => &["gpt-4o-mini", "gpt-4o", "o3-mini"],
            AiProviderKind::Anthropic => &["claude-3-5-sonnet-latest", "claude-3-5-haiku-latest"],
            AiProviderKind::Gemini => &["gemini-2.5-flash", "gemini-2.5-pro"],
            AiProviderKind::OpenAiCompatible => &["default"],
        }
    }

    pub fn requires_api_key(self) -> bool {
        !matches!(self, AiProviderKind::Ollama)
    }
}

/// AI provider profile metadata (contains NO secrets).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiProfile {
    pub id: String,
    pub label: String,
    pub kind: AiProviderKind,
    pub endpoint: String,
    pub model: String,
    #[serde(skip)]
    pub has_api_key: bool,
}

impl AiProfile {
    pub fn credential_target(&self) -> String {
        format!("OxenDock/AI/{}", self.id)
    }

    pub fn save_api_key(&mut self, key: &str) -> Result<(), String> {
        store_secret(&self.credential_target(), &self.label, key)?;
        self.has_api_key = true;
        Ok(())
    }

    pub fn read_api_key(&self) -> Result<String, String> {
        read_secret(&self.credential_target())
    }

    pub fn delete_api_key(&mut self) -> Result<(), String> {
        delete_secret(&self.credential_target())?;
        self.has_api_key = false;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiRole {
    User,
    Assistant,
}

/// Safe proposed Docker action extracted from an AI response.
/// Never executed automatically — requires explicit user confirmation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AiProposedAction {
    pub title: String,
    pub impact: String,
    pub api_operation: String,
    pub kind: String, // "start_container", "stop_container", "restart_container", "prune_images", "prune_containers"
    pub target: String, // container id/name if applicable
}

impl AiProposedAction {
    pub fn validate(&self) -> Result<(), String> {
        let kind = self.kind.as_str();
        let target_valid = match kind {
            "prune_containers" | "prune_images" => self.target.is_empty(),
            "start_container" | "stop_container" | "restart_container" => {
                !self.target.is_empty()
                    && self.target.len() <= 256
                    && self
                        .target
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
            }
            _ => false,
        };
        if !target_valid {
            return Err(format!("Invalid parameters for AI action '{kind}'."));
        }
        let fields_valid = [&self.title, &self.impact, &self.api_operation]
            .into_iter()
            .all(|field| {
                let trimmed = field.trim();
                !trimmed.is_empty()
                    && trimmed.len() <= 512
                    && !trimmed.chars().any(|ch| matches!(ch, '\n' | '\r'))
            });
        if !fields_valid {
            return Err("AI action title, impact, and API operation must be non-empty single-line text (512 characters max).".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AiMessage {
    pub role: AiRole,
    pub content: String,
    pub timestamp: String,
    pub created_at_ms: u64,
    pub provider_kind: AiProviderKind,
    pub model: String,
    pub token_info: Option<String>,
    pub proposed_action: Option<AiProposedAction>,
    pub action_submitted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AiConversation {
    pub id: String,
    pub title: String,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub provider_kind: AiProviderKind,
    pub model: String,
    pub messages: Vec<AiMessage>,
}

pub fn unix_timestamp_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u64::MAX as u128) as u64
}

pub fn ai_profiles_path() -> PathBuf {
    crate::state::settings::Settings::config_dir().join("ai_profiles.json")
}

pub fn load_ai_profiles() -> Vec<AiProfile> {
    let path = ai_profiles_path();
    let Ok(content) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let mut profiles: Vec<AiProfile> = serde_json::from_str(&content).unwrap_or_default();
    for p in &mut profiles {
        p.has_api_key = has_secret(&p.credential_target());
    }
    profiles
}

pub fn save_ai_profiles(profiles: &[AiProfile]) -> Result<(), String> {
    let path = ai_profiles_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(profiles).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())
}
