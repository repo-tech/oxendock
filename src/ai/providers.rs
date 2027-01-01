// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Real HTTP/HTTPS clients for Ollama, OpenAI, OpenAI-compatible, Anthropic, and Google Gemini.

use crate::ai::{AiProfile, AiProposedAction, AiProviderKind};
use serde_json::json;
use std::time::Duration;

const SYSTEM_PROMPT: &str = "\
You are Oxen AI, an infrastructure and Docker assistant built into OxenDock.\n\
Only state facts observed in the provided Docker context or standard Docker/Compose knowledge.\n\
Never invent container IDs, logs, or metrics.\n\
If you propose a safe container or prune action, include ONE optional block at the end:\n\
[OXENDOCK_ACTION]{\"title\":\"...\",\"impact\":\"...\",\"api_operation\":\"...\",\"kind\":\"one_exact_value\",\"target\":\"container_name_or_empty\"}[/OXENDOCK_ACTION]\n\
The kind must be exactly one of: start_container, stop_container, restart_container, prune_containers, prune_images. Never combine values with separators. Use an empty target only for prune actions. All proposed actions require explicit user confirmation before execution.";

#[derive(Debug, Clone)]
pub struct AiReply {
    pub text: String,
    pub token_info: Option<String>,
    pub proposed_action: Option<AiProposedAction>,
}

fn http_client(timeout_secs: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))
}

fn with_gemini_api_key(req: reqwest::RequestBuilder, api_key: &str) -> reqwest::RequestBuilder {
    req.header("x-goog-api-key", api_key)
}

fn redact_api_key(message: String, api_key: Option<&str>) -> String {
    match api_key.filter(|key| !key.is_empty()) {
        Some(key) => message.replace(key, "[REDACTED]"),
        None => message,
    }
}

/// Probe local Ollama (`http://127.0.0.1:11434/api/tags`) and return discovered model names.
pub async fn detect_ollama_models(endpoint: &str) -> Result<Vec<String>, String> {
    let base = endpoint.trim().trim_end_matches('/');
    let url = format!("{base}/api/tags");
    let client = http_client(3)?;
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Ollama unreachable at {base}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Ollama returned HTTP {}", resp.status()));
    }
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid Ollama response: {e}"))?;
    let models = body
        .get("models")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(String::from))
                .collect()
        })
        .unwrap_or_default();
    Ok(models)
}

/// Test connectivity and credentials for the given AI profile.
pub async fn test_connection(profile: &AiProfile, api_key: Option<&str>) -> Result<String, String> {
    let base = profile.endpoint.trim().trim_end_matches('/');
    let client = http_client(10)?;
    match profile.kind {
        AiProviderKind::Ollama => {
            let models = detect_ollama_models(base).await?;
            Ok(format!(
                "Connected to Ollama ({} model(s) installed).",
                models.len()
            ))
        }
        AiProviderKind::OpenAi | AiProviderKind::OpenAiCompatible => {
            let key = api_key.unwrap_or("");
            let mut req = client.get(format!("{base}/models"));
            if !key.is_empty() {
                req = req.bearer_auth(key);
            }
            let resp = req.send().await.map_err(|e| e.to_string())?;
            if resp.status().is_success() {
                Ok("Connected to OpenAI-compatible API.".into())
            } else {
                Err(format!("API returned HTTP {}", resp.status()))
            }
        }
        AiProviderKind::Anthropic => {
            let key = api_key.ok_or("Anthropic API key is required.")?;
            let resp = client
                .post(format!("{base}/messages"))
                .header("x-api-key", key)
                .header("anthropic-version", "2023-06-01")
                .json(&json!({
                    "model": profile.model,
                    "max_tokens": 8,
                    "messages": [{"role": "user", "content": "ping"}]
                }))
                .send()
                .await
                .map_err(|e| e.to_string())?;
            if resp.status().is_success() {
                Ok("Connected to Anthropic API.".into())
            } else {
                Err(format!("Anthropic API returned HTTP {}", resp.status()))
            }
        }
        AiProviderKind::Gemini => {
            let key = api_key.ok_or("Google Gemini API key is required.")?;
            let req = with_gemini_api_key(client.get(format!("{base}/models")), key);
            let resp = req.send().await.map_err(|e| e.to_string())?;
            if resp.status().is_success() {
                Ok("Connected to Google Gemini API.".into())
            } else {
                Err(format!("Gemini API returned HTTP {}", resp.status()))
            }
        }
    }
}

/// Parse a single NDJSON line from Ollama `/api/chat` stream.
pub fn parse_ollama_ndjson_line(
    line: &str,
) -> Result<(Option<String>, Option<String>, bool), String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Ok((None, None, false));
    }
    let val = serde_json::from_str::<serde_json::Value>(trimmed)
        .map_err(|e| format!("Invalid Ollama NDJSON event: {e}"))?;
    if !val.is_object() {
        return Err("Invalid Ollama NDJSON event: expected a JSON object.".into());
    }
    if let Some(error) = provider_stream_error(&val) {
        return Err(format!("Ollama stream error: {error}"));
    }
    if let Some(message) = val.get("message") {
        if !message.is_object() {
            return Err("Invalid Ollama NDJSON event: message must be an object.".into());
        }
        if message
            .get("content")
            .is_some_and(|content| !content.is_string())
        {
            return Err("Invalid Ollama NDJSON event: message content must be a string.".into());
        }
    }
    if val.get("done").is_some_and(|done| !done.is_boolean()) {
        return Err("Invalid Ollama NDJSON event: done must be a boolean.".into());
    }
    let delta = val
        .get("message")
        .and_then(|m| m.get("content"))
        .and_then(|c| c.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from);
    let tokens = val
        .get("eval_count")
        .and_then(|v| v.as_u64())
        .map(|n| format!("{n} output tokens"));
    if val.get("message").is_none() && val.get("done").is_none() {
        return Err("Invalid Ollama NDJSON event: missing message or done field.".into());
    }
    let done = val.get("done").and_then(|done| done.as_bool()) == Some(true);
    Ok((delta, tokens, done))
}

/// Parse a single SSE line from OpenAI / OpenAI-compatible `/chat/completions` stream.
/// Returns `(delta_text, token_info, is_done)`.
pub fn parse_openai_sse_line(line: &str) -> Result<(Option<String>, Option<String>, bool), String> {
    let Some(data) = line.trim().strip_prefix("data:").map(str::trim) else {
        return Ok((None, None, false));
    };
    if data == "[DONE]" {
        return Ok((None, None, true));
    }
    if data.is_empty() {
        return Ok((None, None, false));
    }
    let val = serde_json::from_str::<serde_json::Value>(data)
        .map_err(|e| format!("Invalid OpenAI SSE event: {e}"))?;
    if !val.is_object() {
        return Err("Invalid OpenAI SSE event: expected a JSON object.".into());
    }
    if let Some(error) = provider_stream_error(&val) {
        return Err(format!("OpenAI stream error: {error}"));
    }
    if val.get("choices").is_none() && val.get("usage").is_none() {
        return Err("Invalid OpenAI SSE event: missing choices or usage field.".into());
    }
    if val
        .get("choices")
        .is_some_and(|choices| !choices.is_array())
    {
        return Err("Invalid OpenAI SSE event: choices must be an array.".into());
    }
    if val
        .get("usage")
        .is_some_and(|usage| !usage.is_object() && !usage.is_null())
    {
        return Err("Invalid OpenAI SSE event: usage must be an object.".into());
    }
    let delta = val
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("delta"))
        .and_then(|d| d.get("content"))
        .and_then(|c| c.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from);
    let tokens = val
        .get("usage")
        .and_then(|u| u.get("total_tokens"))
        .and_then(|v| v.as_u64())
        .map(|t| format!("{t} tokens"));
    Ok((delta, tokens, false))
}

/// Parse a single SSE line from Anthropic `/messages` stream.
pub fn parse_anthropic_sse_line(
    line: &str,
) -> Result<(Option<String>, Option<String>, bool), String> {
    let Some(data) = line.trim().strip_prefix("data:").map(str::trim) else {
        return Ok((None, None, false));
    };
    if data.is_empty() {
        return Ok((None, None, false));
    }
    let val = serde_json::from_str::<serde_json::Value>(data)
        .map_err(|e| format!("Invalid Anthropic SSE event: {e}"))?;
    if !val.is_object() {
        return Err("Invalid Anthropic SSE event: expected a JSON object.".into());
    }
    if let Some(error) = provider_stream_error(&val) {
        return Err(format!("Anthropic stream error: {error}"));
    }
    if val.get("type").and_then(|value| value.as_str()).is_none() {
        return Err("Invalid Anthropic SSE event: missing type field.".into());
    }
    if val.get("delta").is_some_and(|delta| !delta.is_object()) {
        return Err("Invalid Anthropic SSE event: delta must be an object.".into());
    }
    if val.get("usage").is_some_and(|usage| !usage.is_object()) {
        return Err("Invalid Anthropic SSE event: usage must be an object.".into());
    }
    let delta = val
        .get("delta")
        .and_then(|d| d.get("text"))
        .and_then(|t| t.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from);
    let tokens = val
        .get("usage")
        .and_then(|u| u.get("output_tokens"))
        .and_then(|v| v.as_u64())
        .map(|n| format!("{n} output tokens"));
    let done = val.get("type").and_then(|kind| kind.as_str()) == Some("message_stop");
    Ok((delta, tokens, done))
}

/// Parse a single SSE line from Google Gemini `:streamGenerateContent?alt=sse`.
pub fn parse_gemini_sse_line(line: &str) -> Result<(Option<String>, Option<String>, bool), String> {
    let Some(data) = line.trim().strip_prefix("data:").map(str::trim) else {
        return Ok((None, None, false));
    };
    if data.is_empty() {
        return Ok((None, None, false));
    }
    let val = serde_json::from_str::<serde_json::Value>(data)
        .map_err(|e| format!("Invalid Gemini SSE event: {e}"))?;
    if !val.is_object() {
        return Err("Invalid Gemini SSE event: expected a JSON object.".into());
    }
    if let Some(error) = provider_stream_error(&val) {
        return Err(format!("Gemini stream error: {error}"));
    }
    if let Some(block_reason) = val
        .get("promptFeedback")
        .and_then(|feedback| feedback.get("blockReason"))
        .and_then(|reason| reason.as_str())
        .filter(|reason| *reason != "BLOCK_REASON_UNSPECIFIED")
    {
        return Err(format!("Gemini blocked the prompt: {block_reason}"));
    }
    if val.get("candidates").is_none()
        && val.get("usageMetadata").is_none()
        && val.get("promptFeedback").is_none()
    {
        return Err("Invalid Gemini SSE event: missing response fields.".into());
    }
    if val
        .get("candidates")
        .is_some_and(|candidates| !candidates.is_array())
    {
        return Err("Invalid Gemini SSE event: candidates must be an array.".into());
    }
    if val
        .get("usageMetadata")
        .is_some_and(|usage| !usage.is_object())
    {
        return Err("Invalid Gemini SSE event: usageMetadata must be an object.".into());
    }
    if val
        .get("promptFeedback")
        .is_some_and(|feedback| !feedback.is_object())
    {
        return Err("Invalid Gemini SSE event: promptFeedback must be an object.".into());
    }
    let delta = val
        .get("candidates")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("content"))
        .and_then(|c| c.get("parts"))
        .and_then(|p| p.get(0))
        .and_then(|p| p.get("text"))
        .and_then(|t| t.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from);
    let tokens = val
        .get("usageMetadata")
        .and_then(|u| u.get("totalTokenCount"))
        .and_then(|v| v.as_u64())
        .map(|t| format!("{t} tokens"));
    let done = val
        .get("candidates")
        .and_then(|candidates| candidates.as_array())
        .is_some_and(|candidates| {
            candidates.iter().any(|candidate| {
                candidate
                    .get("finishReason")
                    .and_then(|reason| reason.as_str())
                    .is_some_and(|reason| {
                        !reason.is_empty() && reason != "FINISH_REASON_UNSPECIFIED"
                    })
            })
        });
    Ok((delta, tokens, done))
}

fn provider_stream_error(value: &serde_json::Value) -> Option<String> {
    let error = value.get("error")?;
    Some(
        error
            .as_str()
            .or_else(|| error.get("message").and_then(|message| message.as_str()))
            .map(str::to_owned)
            .unwrap_or_else(|| error.to_string()),
    )
}

#[derive(Default)]
struct StreamLineBuffer {
    bytes: Vec<u8>,
}

impl StreamLineBuffer {
    fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        self.bytes.extend_from_slice(chunk);
        self.take_complete_lines()
    }

    fn finish(&mut self) -> Vec<String> {
        if self.bytes.is_empty() {
            Vec::new()
        } else {
            vec![String::from_utf8_lossy(&std::mem::take(&mut self.bytes)).into_owned()]
        }
    }

    fn take_complete_lines(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        let mut start = 0;
        for end in 0..self.bytes.len() {
            if self.bytes[end] == b'\n' {
                lines.push(String::from_utf8_lossy(&self.bytes[start..end]).into_owned());
                start = end + 1;
            }
        }
        if start > 0 {
            self.bytes.drain(..start);
        }
        lines
    }
}

/// Send a streaming chat prompt with optional Docker context to the configured provider.
/// Emits incremental text chunks via `on_chunk` and returns the final cleaned `AiReply`.
pub async fn send_chat_streaming<F>(
    profile: &AiProfile,
    api_key: Option<&str>,
    prompt: &str,
    docker_context: Option<&str>,
    mut on_chunk: F,
) -> Result<AiReply, String>
where
    F: FnMut(String) + Send,
{
    use futures_util::StreamExt;

    let base = profile.endpoint.trim().trim_end_matches('/');
    let client = http_client(120)?;

    let user_content = match docker_context {
        Some(ctx) if !ctx.trim().is_empty() => {
            format!("Live Docker Context:\n```text\n{ctx}\n```\n\nUser Question:\n{prompt}")
        }
        _ => prompt.to_string(),
    };

    let mut full_text = String::new();
    let mut token_info: Option<String> = None;

    match profile.kind {
        AiProviderKind::Ollama => {
            let resp = client
                .post(format!("{base}/api/chat"))
                .json(&json!({
                    "model": profile.model,
                    "stream": true,
                    "messages": [
                        {"role": "system", "content": SYSTEM_PROMPT},
                        {"role": "user", "content": user_content}
                    ]
                }))
                .send()
                .await
                .map_err(|e| format!("Ollama request failed: {e}"))?;
            let status = resp.status();
            if !status.is_success() {
                let body = resp.text().await.map_err(|e| {
                    format!("Ollama error ({status}); failed to read error body: {e}")
                })?;
                return Err(format!(
                    "Ollama error ({status}): {}",
                    redact_api_key(body, None)
                ));
            }
            let mut stream = resp.bytes_stream();
            let mut buf = StreamLineBuffer::default();
            let mut process_line = |line: String| -> Result<bool, String> {
                let (delta, tokens, done) =
                    parse_ollama_ndjson_line(&line).map_err(|error| redact_api_key(error, None))?;
                if let Some(delta) = delta {
                    full_text.push_str(&delta);
                    on_chunk(delta);
                }
                if tokens.is_some() {
                    token_info = tokens;
                }
                Ok(done)
            };
            let mut done = false;
            while let Some(item) = stream.next().await {
                let chunk = item.map_err(|e| format!("Ollama stream error: {e}"))?;
                for line in buf.push(&chunk) {
                    if process_line(line)? {
                        done = true;
                        break;
                    }
                }
                if done {
                    break;
                }
            }
            if !done {
                for line in buf.finish() {
                    if process_line(line)? {
                        done = true;
                        break;
                    }
                }
            }
            if !done {
                return Err("Ollama stream ended before the final done event.".into());
            }
        }
        AiProviderKind::OpenAi | AiProviderKind::OpenAiCompatible => {
            let mut req = client
                .post(format!("{base}/chat/completions"))
                .json(&json!({
                    "model": profile.model,
                    "stream": true,
                    "messages": [
                        {"role": "system", "content": SYSTEM_PROMPT},
                        {"role": "user", "content": user_content}
                    ]
                }));
            if let Some(key) = api_key.filter(|k| !k.is_empty()) {
                req = req.bearer_auth(key);
            }
            let resp = req
                .send()
                .await
                .map_err(|e| format!("{} request failed: {e}", profile.kind.label()))?;
            let status = resp.status();
            if !status.is_success() {
                let body = resp
                    .text()
                    .await
                    .map_err(|e| format!("API error ({status}); failed to read error body: {e}"))?;
                return Err(format!(
                    "API error ({status}): {}",
                    redact_api_key(body, api_key)
                ));
            }
            let mut stream = resp.bytes_stream();
            let mut buf = StreamLineBuffer::default();
            let mut process_line = |line: String| -> Result<bool, String> {
                let (delta, tokens, done) =
                    parse_openai_sse_line(&line).map_err(|error| redact_api_key(error, api_key))?;
                if let Some(delta) = delta {
                    full_text.push_str(&delta);
                    on_chunk(delta);
                }
                if tokens.is_some() {
                    token_info = tokens;
                }
                Ok(done)
            };
            let mut done = false;
            while let Some(item) = stream.next().await {
                let chunk =
                    item.map_err(|e| format!("{} stream error: {e}", profile.kind.label()))?;
                for line in buf.push(&chunk) {
                    if process_line(line)? {
                        done = true;
                        break;
                    }
                }
                if done {
                    break;
                }
            }
            if !done {
                for line in buf.finish() {
                    if process_line(line)? {
                        done = true;
                        break;
                    }
                }
            }
            if !done {
                return Err("API stream ended before the [DONE] marker.".into());
            }
        }
        AiProviderKind::Anthropic => {
            let key = api_key.ok_or("Anthropic API key is missing.")?;
            let resp = client
                .post(format!("{base}/messages"))
                .header("x-api-key", key)
                .header("anthropic-version", "2023-06-01")
                .json(&json!({
                    "model": profile.model,
                    "max_tokens": 1536,
                    "stream": true,
                    "system": SYSTEM_PROMPT,
                    "messages": [{"role": "user", "content": user_content}]
                }))
                .send()
                .await
                .map_err(|e| format!("Anthropic request failed: {e}"))?;
            let status = resp.status();
            if !status.is_success() {
                let body = resp.text().await.map_err(|e| {
                    format!("Anthropic error ({status}); failed to read error body: {e}")
                })?;
                return Err(format!(
                    "Anthropic error ({status}): {}",
                    redact_api_key(body, Some(key))
                ));
            }
            let mut stream = resp.bytes_stream();
            let mut buf = StreamLineBuffer::default();
            let mut process_line = |line: String| -> Result<bool, String> {
                let (delta, tokens, done) = parse_anthropic_sse_line(&line)
                    .map_err(|error| redact_api_key(error, Some(key)))?;
                if let Some(delta) = delta {
                    full_text.push_str(&delta);
                    on_chunk(delta);
                }
                if tokens.is_some() {
                    token_info = tokens;
                }
                Ok(done)
            };
            let mut done = false;
            while let Some(item) = stream.next().await {
                let chunk = item.map_err(|e| format!("Anthropic stream error: {e}"))?;
                for line in buf.push(&chunk) {
                    if process_line(line)? {
                        done = true;
                        break;
                    }
                }
                if done {
                    break;
                }
            }
            if !done {
                for line in buf.finish() {
                    if process_line(line)? {
                        done = true;
                        break;
                    }
                }
            }
            if !done {
                return Err("Anthropic stream ended before the message_stop event.".into());
            }
        }
        AiProviderKind::Gemini => {
            let key = api_key.ok_or("Google Gemini API key is missing.")?;
            let req = with_gemini_api_key(
                client.post(format!(
                    "{base}/models/{}:streamGenerateContent?alt=sse",
                    profile.model
                )),
                key,
            );
            let resp = req
                .json(&json!({
                    "systemInstruction": {"parts": [{"text": SYSTEM_PROMPT}]},
                    "contents": [{"role": "user", "parts": [{"text": user_content}]}]
                }))
                .send()
                .await
                .map_err(|e| format!("Gemini request failed: {e}"))?;
            let status = resp.status();
            if !status.is_success() {
                let body = resp.text().await.map_err(|e| {
                    format!("Gemini error ({status}); failed to read error body: {e}")
                })?;
                return Err(format!(
                    "Gemini error ({status}): {}",
                    redact_api_key(body, Some(key))
                ));
            }
            let mut stream = resp.bytes_stream();
            let mut buf = StreamLineBuffer::default();
            let mut process_line = |line: String| -> Result<bool, String> {
                let (delta, tokens, done) = parse_gemini_sse_line(&line)
                    .map_err(|error| redact_api_key(error, Some(key)))?;
                if let Some(delta) = delta {
                    full_text.push_str(&delta);
                    on_chunk(delta);
                }
                if tokens.is_some() {
                    token_info = tokens;
                }
                Ok(done)
            };
            let mut done = false;
            while let Some(item) = stream.next().await {
                let chunk = item.map_err(|e| format!("Gemini stream error: {e}"))?;
                for line in buf.push(&chunk) {
                    if process_line(line)? {
                        done = true;
                        break;
                    }
                }
                if done {
                    break;
                }
            }
            if !done {
                for line in buf.finish() {
                    if process_line(line)? {
                        done = true;
                        break;
                    }
                }
            }
            if !done {
                return Err("Gemini stream ended without a final finishReason.".into());
            }
        }
    }

    if full_text.trim().is_empty() {
        return Err(format!(
            "{} returned an empty response.",
            profile.kind.label()
        ));
    }

    let (clean_text, proposed_action) = extract_proposed_action(&full_text);
    Ok(AiReply {
        text: clean_text,
        token_info,
        proposed_action,
    })
}

/// Send a chat prompt with optional Docker context to the configured provider.
pub async fn send_chat(
    profile: &AiProfile,
    api_key: Option<&str>,
    prompt: &str,
    docker_context: Option<&str>,
) -> Result<AiReply, String> {
    let base = profile.endpoint.trim().trim_end_matches('/');
    let client = http_client(60)?;

    let user_content = match docker_context {
        Some(ctx) if !ctx.trim().is_empty() => {
            format!("Live Docker Context:\n```text\n{ctx}\n```\n\nUser Question:\n{prompt}")
        }
        _ => prompt.to_string(),
    };

    let (raw_text, token_info) = match profile.kind {
        AiProviderKind::Ollama => {
            let resp = client
                .post(format!("{base}/api/chat"))
                .json(&json!({
                    "model": profile.model,
                    "stream": false,
                    "messages": [
                        {"role": "system", "content": SYSTEM_PROMPT},
                        {"role": "user", "content": user_content}
                    ]
                }))
                .send()
                .await
                .map_err(|e| format!("Ollama request failed: {e}"))?;
            let status = resp.status();
            let val: serde_json::Value = resp
                .json()
                .await
                .map_err(|e| format!("Invalid Ollama JSON: {e}"))?;
            if !status.is_success() {
                return Err(format!("Ollama error ({status}): {val}"));
            }
            let text = val
                .get("message")
                .and_then(|m| m.get("content"))
                .and_then(|c| c.as_str())
                .unwrap_or("")
                .to_string();
            let eval_count = val.get("eval_count").and_then(|v| v.as_u64());
            let tokens = eval_count.map(|n| format!("{n} output tokens"));
            (text, tokens)
        }
        AiProviderKind::OpenAi | AiProviderKind::OpenAiCompatible => {
            let mut req = client
                .post(format!("{base}/chat/completions"))
                .json(&json!({
                    "model": profile.model,
                    "messages": [
                        {"role": "system", "content": SYSTEM_PROMPT},
                        {"role": "user", "content": user_content}
                    ]
                }));
            if let Some(key) = api_key.filter(|k| !k.is_empty()) {
                req = req.bearer_auth(key);
            }
            let resp = req.send().await.map_err(|e| e.to_string())?;
            let status = resp.status();
            let val: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
            if !status.is_success() {
                return Err(format!("API error ({status}): {val}"));
            }
            let text = val
                .get("choices")
                .and_then(|c| c.get(0))
                .and_then(|c| c.get("message"))
                .and_then(|m| m.get("content"))
                .and_then(|c| c.as_str())
                .unwrap_or("")
                .to_string();
            let total = val
                .get("usage")
                .and_then(|u| u.get("total_tokens"))
                .and_then(|v| v.as_u64());
            (text, total.map(|t| format!("{t} tokens")))
        }
        AiProviderKind::Anthropic => {
            let key = api_key.ok_or("Anthropic API key is missing.")?;
            let resp = client
                .post(format!("{base}/messages"))
                .header("x-api-key", key)
                .header("anthropic-version", "2023-06-01")
                .json(&json!({
                    "model": profile.model,
                    "max_tokens": 1536,
                    "system": SYSTEM_PROMPT,
                    "messages": [{"role": "user", "content": user_content}]
                }))
                .send()
                .await
                .map_err(|e| e.to_string())?;
            let status = resp.status();
            let val: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
            if !status.is_success() {
                return Err(format!("Anthropic error ({status}): {val}"));
            }
            let text = val
                .get("content")
                .and_then(|c| c.get(0))
                .and_then(|b| b.get("text"))
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .to_string();
            let out_tok = val
                .get("usage")
                .and_then(|u| u.get("output_tokens"))
                .and_then(|v| v.as_u64());
            (text, out_tok.map(|t| format!("{t} output tokens")))
        }
        AiProviderKind::Gemini => {
            let key = api_key.ok_or("Google Gemini API key is missing.")?;
            let req = with_gemini_api_key(
                client.post(format!("{base}/models/{}:generateContent", profile.model)),
                key,
            );
            let resp = req
                .json(&json!({
                    "systemInstruction": {"parts": [{"text": SYSTEM_PROMPT}]},
                    "contents": [{"role": "user", "parts": [{"text": user_content}]}]
                }))
                .send()
                .await
                .map_err(|e| e.to_string())?;
            let status = resp.status();
            let val: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
            if !status.is_success() {
                return Err(format!("Gemini error ({status}): {val}"));
            }
            let text = val
                .get("candidates")
                .and_then(|c| c.get(0))
                .and_then(|c| c.get("content"))
                .and_then(|c| c.get("parts"))
                .and_then(|p| p.get(0))
                .and_then(|p| p.get("text"))
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .to_string();
            let total = val
                .get("usageMetadata")
                .and_then(|u| u.get("totalTokenCount"))
                .and_then(|v| v.as_u64());
            (text, total.map(|t| format!("{t} tokens")))
        }
    };

    let (clean_text, proposed_action) = extract_proposed_action(&raw_text);
    Ok(AiReply {
        text: clean_text,
        token_info,
        proposed_action,
    })
}

pub fn extract_proposed_action(raw: &str) -> (String, Option<AiProposedAction>) {
    let start_tag = "[OXENDOCK_ACTION]";
    let end_tag = "[/OXENDOCK_ACTION]";
    if let Some(s_idx) = raw.find(start_tag)
        && let Some(e_rel) = raw[s_idx + start_tag.len()..].find(end_tag)
    {
        let json_str = raw[s_idx + start_tag.len()..s_idx + start_tag.len() + e_rel].trim();
        let parsed = parse_proposed_action(json_str);
        if parsed.is_none()
            || raw[s_idx + start_tag.len() + e_rel + end_tag.len()..].contains(start_tag)
        {
            return (raw.to_string(), None);
        }
        let mut cleaned = String::new();
        cleaned.push_str(raw[..s_idx].trim_end());
        let after = raw[s_idx + start_tag.len() + e_rel + end_tag.len()..].trim_start();
        if !after.is_empty() {
            if !cleaned.is_empty() {
                cleaned.push('\n');
            }
            cleaned.push_str(after);
        }
        return (cleaned, parsed);
    }
    (raw.to_string(), None)
}

fn parse_proposed_action(json: &str) -> Option<AiProposedAction> {
    let value = serde_json::from_str::<serde_json::Value>(json).ok()?;
    let object = value.as_object()?;
    const REQUIRED_KEYS: [&str; 5] = ["title", "impact", "api_operation", "kind", "target"];
    if object.len() != REQUIRED_KEYS.len()
        || REQUIRED_KEYS.iter().any(|key| !object.contains_key(*key))
    {
        return None;
    }
    let action = serde_json::from_value::<AiProposedAction>(value).ok()?;
    action.validate().ok().map(|()| action)
}

#[cfg(test)]
mod tests {
    use super::{
        AiProfile, AiProviderKind, StreamLineBuffer, send_chat_streaming, with_gemini_api_key,
    };
    use std::time::Duration;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
        task::JoinHandle,
    };

    const MOCK_API_KEY: &str = "test-key-must-never-be-echoed";
    const PROVIDERS: [AiProviderKind; 4] = [
        AiProviderKind::Ollama,
        AiProviderKind::OpenAi,
        AiProviderKind::Anthropic,
        AiProviderKind::Gemini,
    ];

    fn test_profile(kind: AiProviderKind, endpoint: String) -> AiProfile {
        AiProfile {
            id: "stream-test".into(),
            label: "Stream test".into(),
            kind,
            endpoint,
            model: "test-model".into(),
            has_api_key: kind.requires_api_key(),
        }
    }

    fn content_type(kind: AiProviderKind) -> &'static str {
        match kind {
            AiProviderKind::Ollama => "application/x-ndjson",
            _ => "text/event-stream",
        }
    }

    fn complete_body(kind: AiProviderKind) -> &'static str {
        match kind {
            AiProviderKind::Ollama => {
                "{\"message\":{\"content\":\"hello\"},\"done\":false}\n{\"done\":true,\"eval_count\":3}\n"
            }
            AiProviderKind::OpenAi => {
                "data: {\"choices\":[{\"delta\":{\"content\":\"hello\"}}],\"usage\":null}\ndata: {\"choices\":[],\"usage\":{\"total_tokens\":3}}\ndata: [DONE]\n"
            }
            AiProviderKind::Anthropic => {
                "data: {\"type\":\"content_block_delta\",\"delta\":{\"text\":\"hello\"}}\ndata: {\"type\":\"message_delta\",\"usage\":{\"output_tokens\":3}}\ndata: {\"type\":\"message_stop\"}\n"
            }
            AiProviderKind::Gemini => {
                "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"hello\"}]},\"finishReason\":\"STOP\"}],\"usageMetadata\":{\"totalTokenCount\":3}}\n"
            }
            AiProviderKind::OpenAiCompatible => unreachable!(),
        }
    }

    fn incomplete_body(kind: AiProviderKind) -> &'static str {
        match kind {
            AiProviderKind::Ollama => "{\"message\":{\"content\":\"partial\"},\"done\":false}\n",
            AiProviderKind::OpenAi => {
                "data: {\"choices\":[{\"delta\":{\"content\":\"partial\"}}]}\n"
            }
            AiProviderKind::Anthropic => {
                "data: {\"type\":\"content_block_delta\",\"delta\":{\"text\":\"partial\"}}\n"
            }
            AiProviderKind::Gemini => {
                "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"partial\"}]}}]}\n"
            }
            AiProviderKind::OpenAiCompatible => unreachable!(),
        }
    }

    fn empty_complete_body(kind: AiProviderKind) -> &'static str {
        match kind {
            AiProviderKind::Ollama => "{\"done\":true}\n",
            AiProviderKind::OpenAi => "data: [DONE]\n",
            AiProviderKind::Anthropic => "data: {\"type\":\"message_stop\"}\n",
            AiProviderKind::Gemini => "data: {\"candidates\":[{\"finishReason\":\"STOP\"}]}\n",
            AiProviderKind::OpenAiCompatible => unreachable!(),
        }
    }

    fn malformed_body(kind: AiProviderKind) -> &'static str {
        match kind {
            AiProviderKind::Ollama => "not-json\n",
            _ => "data: {broken json}\n",
        }
    }

    fn in_band_error_body(kind: AiProviderKind) -> String {
        match kind {
            AiProviderKind::Ollama => "{\"error\":\"provider rejected request\"}\n".into(),
            AiProviderKind::OpenAi => format!(
                "data: {{\"error\":{{\"message\":\"provider rejected request {MOCK_API_KEY}\"}}}}\n"
            ),
            AiProviderKind::Anthropic => format!(
                "data: {{\"type\":\"error\",\"error\":{{\"message\":\"provider rejected request {MOCK_API_KEY}\"}}}}\n"
            ),
            AiProviderKind::Gemini => format!(
                "data: {{\"error\":{{\"message\":\"provider rejected request {MOCK_API_KEY}\"}}}}\n"
            ),
            AiProviderKind::OpenAiCompatible => unreachable!(),
        }
    }

    fn http_response(status: &str, content_type: &str, body: &[u8]) -> Vec<u8> {
        let headers = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        [headers.as_bytes(), body].concat()
    }

    async fn read_http_request(socket: &mut TcpStream) -> Vec<u8> {
        let mut request = Vec::new();
        let mut chunk = [0; 4096];
        loop {
            let count = socket.read(&mut chunk).await.unwrap();
            if count == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..count]);
            let Some(header_end) = request.windows(4).position(|bytes| bytes == b"\r\n\r\n") else {
                continue;
            };
            let headers = String::from_utf8_lossy(&request[..header_end]).to_ascii_lowercase();
            let content_length = headers
                .lines()
                .find_map(|line| {
                    line.strip_prefix("content-length:")
                        .and_then(|value| value.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            if request.len() >= header_end + 4 + content_length {
                break;
            }
        }
        request
    }

    async fn start_response_server(response: Vec<u8>) -> (String, JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let request = read_http_request(&mut socket).await;
            socket.write_all(&response).await.unwrap();
            request
        });
        (format!("http://{address}"), server)
    }

    async fn invoke_with_body(
        kind: AiProviderKind,
        body: &[u8],
    ) -> (Result<super::AiReply, String>, String, Vec<String>) {
        let (endpoint, server) =
            start_response_server(http_response("200 OK", content_type(kind), body)).await;
        let profile = test_profile(kind, endpoint);
        let key = kind.requires_api_key().then_some(MOCK_API_KEY);
        let mut chunks = Vec::new();
        let result = send_chat_streaming(&profile, key, "test prompt", None, |chunk| {
            chunks.push(chunk)
        })
        .await;
        let request = String::from_utf8_lossy(&server.await.unwrap()).into_owned();
        (result, request, chunks)
    }

    #[test]
    fn gemini_api_key_is_not_in_the_request_url() {
        let client = reqwest::Client::new();
        let request = with_gemini_api_key(
            client.get("https://example.invalid/v1beta/models"),
            "test-api-key",
        )
        .build()
        .unwrap();

        assert!(!request.url().as_str().contains("test-api-key"));
        assert_eq!(
            request
                .headers()
                .get("x-goog-api-key")
                .and_then(|value| value.to_str().ok()),
            Some("test-api-key")
        );
    }

    #[test]
    fn stream_line_buffer_preserves_utf8_split_across_chunks() {
        let mut buffer = StreamLineBuffer::default();
        let bytes = "data: café\n".as_bytes();
        let split = bytes.iter().position(|byte| *byte == 0xc3).unwrap() + 1;

        assert!(buffer.push(&bytes[..split]).is_empty());
        assert_eq!(buffer.push(&bytes[split..]), vec!["data: café".to_string()]);
        assert!(buffer.finish().is_empty());
    }

    #[test]
    fn stream_line_buffer_flushes_final_line_without_newline() {
        let mut buffer = StreamLineBuffer::default();

        assert!(buffer.push(b"data: final").is_empty());
        assert_eq!(buffer.finish(), vec!["data: final".to_string()]);
        assert!(buffer.finish().is_empty());
    }

    #[tokio::test]
    async fn ollama_stream_without_final_event_returns_error() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0; 4096];
            assert_ne!(socket.read(&mut request).await.unwrap(), 0);

            let body = "{\"message\":{\"content\":\"partial\"},\"done\":false}\n";
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(response.as_bytes()).await.unwrap();
        });

        let profile = AiProfile {
            id: "stream-test".into(),
            label: "Stream test".into(),
            kind: AiProviderKind::Ollama,
            endpoint: format!("http://{address}"),
            model: "test-model".into(),
            has_api_key: false,
        };
        let result = send_chat_streaming(&profile, None, "test prompt", None, |_| {}).await;
        server.await.unwrap();

        assert!(
            result
                .unwrap_err()
                .contains("ended before the final done event")
        );
    }

    #[tokio::test]
    async fn all_providers_stream_incrementally_and_finish_successfully() {
        for kind in PROVIDERS {
            let (result, _, chunks) = invoke_with_body(kind, complete_body(kind).as_bytes()).await;
            let reply = result.unwrap();
            assert_eq!(reply.text, "hello");
            assert!(reply.token_info.is_some());
            assert_eq!(chunks.join(""), "hello");
        }
    }

    #[tokio::test]
    async fn gemini_uses_native_sse_endpoint_and_header_auth() {
        let (result, request, chunks) = invoke_with_body(
            AiProviderKind::Gemini,
            complete_body(AiProviderKind::Gemini).as_bytes(),
        )
        .await;

        assert_eq!(result.unwrap().text, "hello");
        assert_eq!(chunks, vec!["hello"]);
        let request_line = request.lines().next().unwrap_or_default();
        assert!(request_line.contains("/models/test-model:streamGenerateContent?alt=sse"));
        assert!(request.to_ascii_lowercase().contains("x-goog-api-key:"));
        assert!(request.contains(MOCK_API_KEY));
        assert!(!request_line.contains(MOCK_API_KEY));
        assert!(request.contains("\"systemInstruction\""));
        assert!(request.contains("\"contents\""));
    }

    #[tokio::test]
    async fn transport_failures_name_the_provider() {
        for kind in PROVIDERS {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            drop(listener);
            let profile = test_profile(kind, format!("http://{address}"));
            let key = kind.requires_api_key().then_some(MOCK_API_KEY);

            let error = send_chat_streaming(&profile, key, "test prompt", None, |_| {})
                .await
                .unwrap_err();
            let provider_name = match kind {
                AiProviderKind::Ollama => "Ollama",
                AiProviderKind::OpenAi => "OpenAI",
                AiProviderKind::Anthropic => "Anthropic",
                AiProviderKind::Gemini => "Gemini",
                AiProviderKind::OpenAiCompatible => unreachable!(),
            };
            assert!(error.contains(provider_name));
            assert!(!error.contains(MOCK_API_KEY));
        }
    }

    #[tokio::test]
    async fn malformed_sse_and_invalid_json_fail_for_every_provider() {
        for kind in PROVIDERS {
            let (result, _, _) = invoke_with_body(kind, malformed_body(kind).as_bytes()).await;
            let error = result.unwrap_err();
            assert!(error.contains("Invalid"));
            assert!(!error.contains(MOCK_API_KEY));
        }
    }

    #[tokio::test]
    async fn in_band_provider_errors_are_returned_without_api_keys() {
        for kind in PROVIDERS {
            let (result, _, _) = invoke_with_body(kind, in_band_error_body(kind).as_bytes()).await;
            let error = result.unwrap_err();
            assert!(error.contains("provider rejected request"));
            assert!(error.contains("[REDACTED]") || kind == AiProviderKind::Ollama);
            assert!(!error.contains(MOCK_API_KEY));
        }
    }

    #[tokio::test]
    async fn http_error_bodies_are_reported_without_echoing_api_keys() {
        for kind in PROVIDERS {
            let body = if kind.requires_api_key() {
                format!("request rejected: {MOCK_API_KEY}")
            } else {
                "request rejected".to_string()
            };
            let response =
                http_response("429 Too Many Requests", content_type(kind), body.as_bytes());
            let (endpoint, server) = start_response_server(response).await;
            let profile = test_profile(kind, endpoint);
            let key = kind.requires_api_key().then_some(MOCK_API_KEY);
            let error = send_chat_streaming(&profile, key, "test prompt", None, |_| {})
                .await
                .unwrap_err();
            server.await.unwrap();

            assert!(error.contains("429"));
            assert!(error.contains("request rejected"));
            assert!(!error.contains(MOCK_API_KEY));
        }
    }

    #[tokio::test]
    async fn missing_completion_markers_and_empty_completions_are_errors() {
        for kind in PROVIDERS {
            let (result, _, _) = invoke_with_body(kind, incomplete_body(kind).as_bytes()).await;
            assert!(result.unwrap_err().contains("ended"));

            let (result, _, _) = invoke_with_body(kind, empty_complete_body(kind).as_bytes()).await;
            assert!(result.unwrap_err().contains("empty response"));

            let (result, _, _) = invoke_with_body(kind, b"").await;
            assert!(result.unwrap_err().contains("ended"));
        }
    }

    #[tokio::test]
    async fn interrupted_http_bodies_fail_for_every_provider() {
        for kind in PROVIDERS {
            let body = incomplete_body(kind).as_bytes();
            let headers = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                content_type(kind),
                body.len() + 32
            );
            let (endpoint, server) =
                start_response_server([headers.as_bytes(), body].concat()).await;
            let profile = test_profile(kind, endpoint);
            let key = kind.requires_api_key().then_some(MOCK_API_KEY);
            let result = send_chat_streaming(&profile, key, "test prompt", None, |_| {}).await;
            server.await.unwrap();
            assert!(result.is_err());
        }
    }

    #[tokio::test]
    async fn cancelling_stream_drops_the_http_connection() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let _request = read_http_request(&mut socket).await;
            let event = "data: {\"choices\":[{\"delta\":{\"content\":\"partial\"}}]}\n";
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\nConnection: keep-alive\r\n\r\n{:X}\r\n{event}\r\n",
                event.len()
            );
            socket.write_all(response.as_bytes()).await.unwrap();
            let mut probe = [0; 16];
            tokio::time::timeout(Duration::from_secs(3), socket.read(&mut probe))
                .await
                .ok()
                .and_then(Result::ok)
                == Some(0)
        });

        let profile = test_profile(AiProviderKind::OpenAi, format!("http://{address}"));
        let (chunk_tx, mut chunk_rx) = tokio::sync::mpsc::unbounded_channel();
        let request = tokio::spawn(async move {
            send_chat_streaming(
                &profile,
                Some(MOCK_API_KEY),
                "test prompt",
                None,
                move |chunk| {
                    let _ = chunk_tx.send(chunk);
                },
            )
            .await
        });

        assert_eq!(
            tokio::time::timeout(Duration::from_secs(3), chunk_rx.recv())
                .await
                .unwrap()
                .unwrap(),
            "partial"
        );
        request.abort();
        assert!(request.await.unwrap_err().is_cancelled());
        assert!(server.await.unwrap());
    }
}
