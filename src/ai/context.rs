// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Real Docker-aware context builder with secret redaction.

use crate::docker::containers::container_display_name;
use crate::state::app_state::AppState;
use crate::system::disk::format_bytes;

/// Redact sensitive key-value pairs before sending context to an external AI provider.
pub fn redact_sensitive_line(line: &str) -> String {
    for (index, ch) in line.char_indices() {
        if ch == '=' || ch == ':' {
            let key = &line[..index];
            let normalized_key: String = key
                .to_ascii_lowercase()
                .chars()
                .filter(|ch| ch.is_ascii_alphanumeric())
                .collect();
            if [
                "secret",
                "password",
                "passwd",
                "token",
                "apikey",
                "accesskey",
                "privatekey",
                "auth",
                "credential",
            ]
            .iter()
            .any(|marker| normalized_key.contains(marker))
            {
                return format!("{key}=[REDACTED]");
            }
        }
    }
    line.to_string()
}

/// Build a concise, factual summary of live Docker state (no fabricated fields).
pub fn build_docker_context_summary(state: &AppState) -> String {
    let mut out = String::new();
    out.push_str(&format!("Engine Status: {}\n", state.engine_status.label()));
    if let Some(meta) = &state.engine_metadata {
        out.push_str(&format!(
            "Docker Version: {} (API {}, OS: {}, Arch: {})\n",
            meta.version, meta.api_version, meta.os, meta.architecture
        ));
    }
    if state.docker_storage.available {
        out.push_str(&format!(
            "Docker Storage (/system/df): Total {}, Images {}, Containers {}, Volumes {}, BuildCache {}\n",
            format_bytes(state.docker_storage.total_bytes),
            format_bytes(state.docker_storage.images_size_bytes),
            format_bytes(state.docker_storage.containers_rw_bytes),
            format_bytes(state.docker_storage.volumes_size_bytes),
            format_bytes(state.docker_storage.build_cache_bytes),
        ));
    }

    out.push_str(&format!("\nContainers ({}):\n", state.containers.len()));
    for c in state.containers.iter().take(25) {
        let name = container_display_name(c);
        let img = c.image.as_deref().unwrap_or("-");
        let st = c.status.as_deref().unwrap_or("-");
        out.push_str(&format!("- {name} | image={img} | status={st}\n"));
    }

    out.push_str(&format!("\nLocal Images ({}):\n", state.images.len()));
    for img in state.images.iter().take(20) {
        let tag = img
            .repo_tags
            .first()
            .map(|s| s.as_str())
            .unwrap_or("<untagged>");
        out.push_str(&format!(
            "- {tag} ({})\n",
            format_bytes(img.size.max(0) as u64)
        ));
    }

    if let Some(insp) = &state.inspected_container {
        let cname = insp.name.as_deref().unwrap_or("active");
        out.push_str(&format!("\nActive Inspected Container: {cname}\n"));
        if let Some(cfg) = &insp.config
            && let Some(envs) = &cfg.env
        {
            out.push_str("Environment (redacted):\n");
            for e in envs.iter().take(20) {
                out.push_str(&format!("  {}\n", redact_sensitive_line(e)));
            }
        }
    }

    if !state.container_logs.is_empty() {
        out.push_str("\nRecent Active Container Logs (tail):\n");
        let lines: Vec<_> = state.container_logs.iter().collect();
        let start = lines.len().saturating_sub(25);
        for entry in &lines[start..] {
            out.push_str(&format!(
                "  [{}] {}\n",
                entry.stream.label(),
                redact_sensitive_line(&entry.message)
            ));
        }
    }

    if !state.recent_errors.is_empty() {
        out.push_str("\nRecent OxenDock Errors:\n");
        for err in state.recent_errors.iter().take(5) {
            out.push_str(&format!(
                "- {}: {}\n",
                redact_sensitive_line(&err.title),
                redact_sensitive_line(&err.what_happened)
            ));
        }
    }

    out
}
