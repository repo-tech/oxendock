// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Docker Compose discovery and lifecycle operations.
//!
//! Uses safe direct process execution (never a shell) against the detected
//! `docker compose` plugin or standalone `docker-compose` executable. Falls
//! back to reading `com.docker.compose.project` container labels for discovery.

use bollard::models::{ContainerSummary, ContainerSummaryStateEnum};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Stdio;
use tokio::process::Command;

/// Detected Compose CLI backend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComposeEnvironment {
    pub available: bool,
    pub program: String,
    pub prefix_args: Vec<String>,
    pub version: String,
    pub note: String,
}

impl Default for ComposeEnvironment {
    fn default() -> Self {
        Self {
            available: false,
            program: String::new(),
            prefix_args: Vec::new(),
            version: String::new(),
            note: "Not checked yet".into(),
        }
    }
}

/// Discovered Compose project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComposeProject {
    pub name: String,
    pub status: String,
    pub config_files: Vec<String>,
    pub services: Vec<ComposeService>,
}

/// Service belonging to a Compose project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComposeService {
    pub name: String,
    pub container_id: String,
    pub container_name: String,
    pub image: String,
    pub state: String,
    pub status: String,
}

/// Action to run against a Compose project or YAML file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposeAction {
    Up,
    Start,
    Stop,
    Restart,
    Rebuild,
    Pull,
    Down,
    Logs,
    Validate,
}

impl ComposeAction {
    pub fn label(self) -> &'static str {
        match self {
            ComposeAction::Up => "Up",
            ComposeAction::Start => "Start",
            ComposeAction::Stop => "Stop",
            ComposeAction::Restart => "Restart",
            ComposeAction::Rebuild => "Rebuild",
            ComposeAction::Pull => "Pull",
            ComposeAction::Down => "Remove (down)",
            ComposeAction::Logs => "Logs",
            ComposeAction::Validate => "Validate",
        }
    }
}

/// Detect whether `docker compose` (V2 plugin) or `docker-compose` (standalone) is installed.
pub async fn detect_compose() -> ComposeEnvironment {
    let candidates: Vec<(&str, Vec<&str>)> = vec![
        ("docker", vec!["compose", "version"]),
        ("docker-compose", vec!["version"]),
    ];

    for (prog, args) in candidates {
        let mut cmd = Command::new(prog);
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000);
        cmd.args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Ok(output) =
            tokio::time::timeout(std::time::Duration::from_secs(5), cmd.output()).await
            && let Ok(out) = output
            && out.status.success()
        {
            let version = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let prefix_args = if prog == "docker" {
                vec!["compose".into()]
            } else {
                Vec::new()
            };
            return ComposeEnvironment {
                available: true,
                program: prog.into(),
                prefix_args,
                version,
                note: "Compose CLI detected and ready.".into(),
            };
        }
    }

    ComposeEnvironment {
        available: false,
        program: String::new(),
        prefix_args: Vec::new(),
        version: String::new(),
        note: "Neither 'docker compose' nor 'docker-compose' was found in PATH.".into(),
    }
}

/// Build Compose projects from container labels as a fast, zero-subprocess baseline.
pub fn discover_projects_from_containers(containers: &[ContainerSummary]) -> Vec<ComposeProject> {
    let mut map: BTreeMap<String, ComposeProject> = BTreeMap::new();
    for c in containers {
        let Some(labels) = &c.labels else { continue };
        let Some(project_name) = labels.get("com.docker.compose.project") else {
            continue;
        };
        if project_name.trim().is_empty() {
            continue;
        }
        let service_name = labels
            .get("com.docker.compose.service")
            .cloned()
            .unwrap_or_else(|| crate::docker::containers::container_display_name(c).to_string());
        let config_files: Vec<String> = labels
            .get("com.docker.compose.project.config_files")
            .map(|s| {
                s.split(',')
                    .map(|p| p.trim().to_string())
                    .filter(|p| !p.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        let entry = map
            .entry(project_name.clone())
            .or_insert_with(|| ComposeProject {
                name: project_name.clone(),
                status: String::new(),
                config_files: config_files.clone(),
                services: Vec::new(),
            });
        for cf in config_files {
            if !entry.config_files.contains(&cf) {
                entry.config_files.push(cf);
            }
        }
        let state_str = match c.state {
            Some(ContainerSummaryStateEnum::RUNNING) => "running",
            Some(ContainerSummaryStateEnum::PAUSED) => "paused",
            Some(ContainerSummaryStateEnum::EXITED) => "exited",
            Some(ContainerSummaryStateEnum::CREATED) => "created",
            Some(ContainerSummaryStateEnum::DEAD) => "dead",
            Some(ContainerSummaryStateEnum::RESTARTING) => "restarting",
            _ => "unknown",
        };
        entry.services.push(ComposeService {
            name: service_name,
            container_id: c.id.clone().unwrap_or_default(),
            container_name: crate::docker::containers::container_display_name(c).to_string(),
            image: c.image.clone().unwrap_or_default(),
            state: state_str.into(),
            status: c.status.clone().unwrap_or_default(),
        });
    }

    for project in map.values_mut() {
        let running = project
            .services
            .iter()
            .filter(|s| s.state == "running")
            .count();
        let total = project.services.len();
        project.status = if running == total && total > 0 {
            format!("running ({running}/{total})")
        } else if running > 0 {
            format!("partial ({running}/{total})")
        } else {
            format!("stopped (0/{total})")
        };
        project.services.sort_by(|a, b| a.name.cmp(&b.name));
    }

    map.into_values().collect()
}

/// Merge projects discovered via `docker compose ls --format json` with container-derived services.
pub async fn list_projects(
    env: &ComposeEnvironment,
    containers: &[ContainerSummary],
) -> Vec<ComposeProject> {
    let mut from_labels: BTreeMap<String, ComposeProject> =
        discover_projects_from_containers(containers)
            .into_iter()
            .map(|p| (p.name.clone(), p))
            .collect();

    if !env.available {
        return from_labels.into_values().collect();
    }

    let mut cmd = Command::new(&env.program);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    cmd.args(&env.prefix_args)
        .args(["ls", "--all", "--format", "json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if let Ok(Ok(out)) =
        tokio::time::timeout(std::time::Duration::from_secs(10), cmd.output()).await
        && out.status.success()
        && let Ok(items) = serde_json::from_slice::<Vec<serde_json::Value>>(&out.stdout)
    {
        for item in items {
            let Some(name) = item.get("Name").and_then(|v| v.as_str()) else {
                continue;
            };
            let status = item
                .get("Status")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let config_files: Vec<String> = item
                .get("ConfigFiles")
                .and_then(|v| v.as_str())
                .map(|s| {
                    s.split(',')
                        .map(|p| p.trim().to_string())
                        .filter(|p| !p.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            let entry = from_labels
                .entry(name.to_string())
                .or_insert_with(|| ComposeProject {
                    name: name.to_string(),
                    status: status.clone(),
                    config_files: config_files.clone(),
                    services: Vec::new(),
                });
            if !status.is_empty() {
                entry.status = status;
            }
            for cf in config_files {
                if !entry.config_files.contains(&cf) {
                    entry.config_files.push(cf);
                }
            }
        }
    }

    from_labels.into_values().collect()
}

/// Run a Compose action safely (no shell invocation, strict argument list).
pub async fn run_compose_action(
    env: &ComposeEnvironment,
    project_name: Option<&str>,
    compose_file: Option<&str>,
    action: ComposeAction,
) -> Result<String, String> {
    if !env.available {
        return Err(
            "Docker Compose CLI is not installed. Install Docker Desktop or the compose plugin."
                .into(),
        );
    }

    let mut args: Vec<String> = env.prefix_args.clone();
    if let Some(file) = compose_file.map(str::trim).filter(|s| !s.is_empty()) {
        if !Path::new(file).is_file() {
            return Err(format!("Compose file not found: {file}"));
        }
        args.push("-f".into());
        args.push(file.into());
    }
    if let Some(project) = project_name.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("-p".into());
        args.push(project.into());
    }

    match action {
        ComposeAction::Up => {
            args.push("up".into());
            args.push("-d".into());
        }
        ComposeAction::Start => args.push("start".into()),
        ComposeAction::Stop => args.push("stop".into()),
        ComposeAction::Restart => args.push("restart".into()),
        ComposeAction::Rebuild => {
            args.push("up".into());
            args.push("-d".into());
            args.push("--build".into());
        }
        ComposeAction::Pull => args.push("pull".into()),
        ComposeAction::Down => args.push("down".into()),
        ComposeAction::Logs => {
            args.push("logs".into());
            args.push("--no-color".into());
            args.push("--tail".into());
            args.push("200".into());
        }
        ComposeAction::Validate => {
            args.push("config".into());
            args.push("--quiet".into());
        }
    }

    let mut cmd = Command::new(&env.program);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    cmd.args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if let Some(file) = compose_file.map(str::trim).filter(|s| !s.is_empty())
        && let Some(parent) = Path::new(file).parent()
        && parent.is_dir()
    {
        cmd.current_dir(parent);
    }

    let output = tokio::time::timeout(std::time::Duration::from_secs(180), cmd.output())
        .await
        .map_err(|_| format!("Compose '{}' timed out after 180 seconds.", action.label()))?
        .map_err(|e| format!("Failed to run '{}': {e}", env.program))?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if output.status.success() {
        let combined = match (stdout.is_empty(), stderr.is_empty()) {
            (false, false) => format!("{stdout}\n{stderr}"),
            (false, true) => stdout,
            (true, false) => stderr,
            (true, true) => format!("Compose {} completed successfully.", action.label()),
        };
        Ok(combined)
    } else {
        let detail = if stderr.is_empty() { stdout } else { stderr };
        Err(format!("Compose {} failed: {detail}", action.label()))
    }
}
