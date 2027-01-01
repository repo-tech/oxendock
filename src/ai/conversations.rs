// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

use crate::ai::AiConversation;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

const SCHEMA_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct ConversationFile {
    schema_version: u32,
    conversations: Vec<AiConversation>,
}

pub fn conversations_path() -> PathBuf {
    crate::state::settings::Settings::config_dir().join("ai_conversations.json")
}

pub fn load(path: &Path) -> Result<Vec<AiConversation>, String> {
    let content = match std::fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("could not read AI conversation history: {error}")),
    };

    let file: ConversationFile = serde_json::from_str(&content)
        .map_err(|error| format!("AI conversation history is corrupted: {error}"))?;
    if file.schema_version != SCHEMA_VERSION {
        return Err(format!(
            "AI conversation history uses unsupported schema version {}",
            file.schema_version
        ));
    }

    Ok(file.conversations)
}

pub fn save(path: &Path, conversations: &[AiConversation]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("could not create AI history directory: {error}"))?;
    }

    let content = serde_json::to_vec_pretty(&ConversationFile {
        schema_version: SCHEMA_VERSION,
        conversations: conversations.to_vec(),
    })
    .map_err(|error| format!("could not encode AI conversation history: {error}"))?;
    let temp_path = path.with_extension(format!("json.tmp-{}", std::process::id()));

    let result = (|| {
        let mut file = std::fs::File::create(&temp_path)
            .map_err(|error| format!("could not create temporary AI history file: {error}"))?;
        file.write_all(&content)
            .and_then(|()| file.sync_all())
            .map_err(|error| format!("could not write AI conversation history: {error}"))?;
        std::fs::rename(&temp_path, path)
            .map_err(|error| format!("could not replace AI conversation history: {error}"))
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(&temp_path);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{AiMessage, AiProviderKind, AiRole};

    fn test_path() -> PathBuf {
        std::env::temp_dir().join(format!(
            "oxendock-ai-history-{}-{}.json",
            std::process::id(),
            uuid::Uuid::new_v4()
        ))
    }

    fn conversation() -> AiConversation {
        AiConversation {
            id: "conversation-1".into(),
            title: "Test conversation".into(),
            created_at_ms: 1,
            updated_at_ms: 2,
            provider_kind: AiProviderKind::OpenAi,
            model: "test-model".into(),
            messages: vec![AiMessage {
                role: AiRole::User,
                content: "hello".into(),
                timestamp: "12:00:00".into(),
                created_at_ms: 2,
                provider_kind: AiProviderKind::OpenAi,
                model: "test-model".into(),
                token_info: None,
                proposed_action: None,
                action_submitted: false,
            }],
        }
    }

    #[test]
    fn saves_and_reloads_multiple_conversations_with_message_metadata() {
        let path = test_path();
        let conversations = vec![conversation(), conversation()];

        save(&path, &conversations).unwrap();
        let loaded = load(&path).unwrap();

        assert_eq!(loaded, conversations);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn missing_history_is_an_empty_collection() {
        let path = test_path();

        assert!(load(&path).unwrap().is_empty());
    }

    #[test]
    fn malformed_or_unsupported_history_is_reported_without_replacing_it() {
        let path = test_path();
        std::fs::write(&path, r#"{"schema_version":9,"conversations":[]}"#).unwrap();

        assert!(
            load(&path)
                .unwrap_err()
                .contains("unsupported schema version")
        );
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            r#"{"schema_version":9,"conversations":[]}"#
        );
        std::fs::remove_file(path).unwrap();
    }
}
