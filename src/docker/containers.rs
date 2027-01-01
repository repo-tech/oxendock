// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Container lifecycle, creation, stats calculation, filtering, and sorting helpers.

use bollard::Docker;
use bollard::models::{
    ContainerCreateBody, ContainerInspectResponse, ContainerStatsResponse, ContainerSummary,
    ContainerSummaryStateEnum, HostConfig, PortBinding, RestartPolicy, RestartPolicyNameEnum,
};
use bollard::query_parameters::{
    CreateContainerOptionsBuilder, KillContainerOptionsBuilder, ListContainersOptionsBuilder,
    PruneContainersOptionsBuilder, RemoveContainerOptionsBuilder, RenameContainerOptionsBuilder,
    RestartContainerOptionsBuilder, StatsOptionsBuilder, StopContainerOptionsBuilder,
};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Normalized snapshot of container resource consumption from Docker stats API.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ContainerStatsSnapshot {
    pub container_id: String,
    pub cpu_percent: Option<f64>,
    pub memory_usage_bytes: Option<u64>,
    pub memory_limit_bytes: Option<u64>,
    pub network_rx_bytes: u64,
    pub network_tx_bytes: u64,
    pub block_read_bytes: u64,
    pub block_write_bytes: u64,
    pub pids: Option<u64>,
    pub num_procs: Option<u32>,
}

impl ContainerStatsSnapshot {
    /// Compute CPU percentage using Docker's standard delta formula.
    pub fn from_response(container_id: String, stats: &ContainerStatsResponse) -> Self {
        let cpu_percent = compute_cpu_percent(stats);
        let memory_usage_bytes = stats.memory_stats.as_ref().and_then(|m| {
            m.usage.map(|usage| {
                // Subtract inactive file cache on Linux cgroup v1/v2 if reported.
                let cache = m
                    .stats
                    .as_ref()
                    .and_then(|s| s.get("inactive_file").or_else(|| s.get("cache")).copied())
                    .unwrap_or(0);
                usage.saturating_sub(cache)
            })
        });
        let memory_limit_bytes = stats.memory_stats.as_ref().and_then(|m| m.limit);

        let (mut network_rx_bytes, mut network_tx_bytes) = (0u64, 0u64);
        if let Some(networks) = &stats.networks {
            for net in networks.values() {
                network_rx_bytes = network_rx_bytes.saturating_add(net.rx_bytes.unwrap_or(0));
                network_tx_bytes = network_tx_bytes.saturating_add(net.tx_bytes.unwrap_or(0));
            }
        }

        let (mut block_read_bytes, mut block_write_bytes) = (0u64, 0u64);
        if let Some(blkio) = &stats.blkio_stats
            && let Some(entries) = &blkio.io_service_bytes_recursive
        {
            for entry in entries {
                let op = entry.op.as_deref().unwrap_or("").to_ascii_lowercase();
                let value = entry.value.unwrap_or(0);
                if op == "read" {
                    block_read_bytes = block_read_bytes.saturating_add(value);
                } else if op == "write" {
                    block_write_bytes = block_write_bytes.saturating_add(value);
                }
            }
        }

        let pids = stats.pids_stats.as_ref().and_then(|p| p.current);
        let num_procs = stats.num_procs;

        Self {
            container_id,
            cpu_percent,
            memory_usage_bytes,
            memory_limit_bytes,
            network_rx_bytes,
            network_tx_bytes,
            block_read_bytes,
            block_write_bytes,
            pids,
            num_procs,
        }
    }

    pub fn memory_percent(&self) -> Option<f64> {
        match (self.memory_usage_bytes, self.memory_limit_bytes) {
            (Some(used), Some(limit)) if limit > 0 => {
                Some(((used as f64 / limit as f64) * 100.0).clamp(0.0, 100.0))
            }
            _ => None,
        }
    }
}

pub fn compute_cpu_percent(stats: &ContainerStatsResponse) -> Option<f64> {
    let cpu = stats.cpu_stats.as_ref()?;
    let pre = stats.precpu_stats.as_ref()?;
    let total = cpu.cpu_usage.as_ref()?.total_usage?;
    let pre_total = pre.cpu_usage.as_ref()?.total_usage?;
    let system = cpu.system_cpu_usage?;
    let pre_system = pre.system_cpu_usage?;

    let cpu_delta = total.saturating_sub(pre_total) as f64;
    let system_delta = system.saturating_sub(pre_system) as f64;
    if system_delta <= 0.0 || cpu_delta < 0.0 {
        return None;
    }

    let online_cpus = cpu
        .online_cpus
        .filter(|&n| n > 0)
        .or_else(|| {
            cpu.cpu_usage
                .as_ref()
                .and_then(|u| u.percpu_usage.as_ref().map(|v| v.len() as u32))
                .filter(|&n| n > 0)
        })
        .unwrap_or(1) as f64;

    Some((cpu_delta / system_delta) * online_cpus * 100.0)
}

/// Specification for creating a new container from the UI.
#[derive(Debug, Clone, Default)]
pub struct CreateContainerSpec {
    pub name: String,
    pub image: String,
    /// Optional Docker `Cmd` override. The image's Entrypoint remains in effect.
    pub command: String,
    /// Optional arguments included after `command` in the Docker `Cmd` override.
    pub arguments: String,
    pub ports: Vec<String>,  // e.g. "8080:80" or "8080:80/tcp"
    pub env: Vec<String>,    // e.g. "KEY=VALUE"
    pub mounts: Vec<String>, // e.g. "volume_name:/data" or "C:\\src:/app"
    pub network: String,
    pub restart_policy: String, // "", "no", "always", "unless-stopped", "on-failure"
    pub auto_start: bool,
}

impl CreateContainerSpec {
    pub fn validate(&self) -> Result<(), String> {
        self.validate_for_daemon("linux")
    }

    pub fn validate_for_daemon(&self, daemon_os_type: &str) -> Result<(), String> {
        if self.image.trim().is_empty() {
            return Err("Image reference is required (e.g. nginx:alpine).".into());
        }
        for env in &self.env {
            let trimmed = env.trim();
            if !trimmed.is_empty() && !trimmed.contains('=') {
                return Err(format!(
                    "Invalid environment variable '{trimmed}'. Use KEY=VALUE format."
                ));
            }
        }
        for port in &self.ports {
            let trimmed = port.trim();
            if !trimmed.is_empty() && !trimmed.contains(':') {
                return Err(format!(
                    "Invalid port mapping '{trimmed}'. Use HOST:CONTAINER format (e.g. 8080:80)."
                ));
            }
        }
        for mount in &self.mounts {
            let trimmed = mount.trim();
            if !trimmed.is_empty() {
                resolve_mount_spec(trimmed, daemon_os_type)?;
            }
        }
        Ok(())
    }

    pub fn build_body(&self) -> Result<(Option<String>, ContainerCreateBody), String> {
        self.build_body_for_daemon("linux")
    }

    pub fn build_body_for_daemon(
        &self,
        daemon_os_type: &str,
    ) -> Result<(Option<String>, ContainerCreateBody), String> {
        self.build_body_for_daemon_with_image_config(daemon_os_type, &ImageCommandConfig::default())
    }

    pub fn build_body_for_daemon_with_image_config(
        &self,
        daemon_os_type: &str,
        image_config: &ImageCommandConfig,
    ) -> Result<(Option<String>, ContainerCreateBody), String> {
        let resolved_command = self.resolve_command(image_config)?;
        let name = {
            let n = self.name.trim();
            if n.is_empty() {
                None
            } else {
                Some(n.to_string())
            }
        };

        let mut exposed_ports: Vec<String> = Vec::new();
        let mut port_bindings: HashMap<String, Option<Vec<PortBinding>>> = HashMap::new();
        for mapping in &self.ports {
            let trimmed = mapping.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some((host_port, container_part)) = trimmed.split_once(':') {
                let container_key = if container_part.contains('/') {
                    container_part.to_string()
                } else {
                    format!("{container_part}/tcp")
                };
                exposed_ports.push(container_key.clone());
                port_bindings.entry(container_key).or_insert_with(|| {
                    Some(vec![PortBinding {
                        host_ip: Some("0.0.0.0".into()),
                        host_port: Some(host_port.trim().to_string()),
                    }])
                });
            }
        }

        let env: Vec<String> = self
            .env
            .iter()
            .map(|e| e.trim().to_string())
            .filter(|e| !e.is_empty())
            .collect();

        let binds: Vec<String> = self
            .mounts
            .iter()
            .map(|m| m.trim())
            .filter(|m| !m.is_empty())
            .map(|m| resolve_mount_spec(m, daemon_os_type).unwrap_or_else(|_| m.to_string()))
            .collect();

        let restart_policy = match self.restart_policy.trim() {
            "always" => Some(RestartPolicy {
                name: Some(RestartPolicyNameEnum::ALWAYS),
                maximum_retry_count: None,
            }),
            "unless-stopped" => Some(RestartPolicy {
                name: Some(RestartPolicyNameEnum::UNLESS_STOPPED),
                maximum_retry_count: None,
            }),
            "on-failure" => Some(RestartPolicy {
                name: Some(RestartPolicyNameEnum::ON_FAILURE),
                maximum_retry_count: Some(3),
            }),
            "no" => Some(RestartPolicy {
                name: Some(RestartPolicyNameEnum::NO),
                maximum_retry_count: None,
            }),
            _ => None,
        };

        let network_mode = {
            let net = self.network.trim();
            if net.is_empty() {
                None
            } else {
                Some(net.to_string())
            }
        };

        let host_config = HostConfig {
            port_bindings: if port_bindings.is_empty() {
                None
            } else {
                Some(port_bindings)
            },
            binds: if binds.is_empty() { None } else { Some(binds) },
            restart_policy,
            network_mode,
            ..Default::default()
        };

        let body = ContainerCreateBody {
            image: Some(self.image.trim().to_string()),
            entrypoint: resolved_command.entrypoint,
            cmd: resolved_command.cmd,
            env: if env.is_empty() { None } else { Some(env) },
            exposed_ports: if exposed_ports.is_empty() {
                None
            } else {
                Some(exposed_ports)
            },
            host_config: Some(host_config),
            ..Default::default()
        };

        Ok((name, body))
    }

    /// Validate that Docker has an executable while leaving image defaults to Docker.
    /// Explicit command/argument fields override only `Cmd`; image Entrypoint is preserved.
    pub fn resolve_command(
        &self,
        image_config: &ImageCommandConfig,
    ) -> Result<ResolvedContainerCommand, String> {
        let command = parse_command_field(&self.command, "Command")?;
        let arguments = parse_command_field(&self.arguments, "Arguments")?;
        let override_cmd = match (command, arguments) {
            (Some(mut command), Some(arguments)) => {
                command.extend(arguments);
                Some(command)
            }
            (Some(command), None) => Some(command),
            (None, Some(arguments)) => Some(arguments),
            (None, None) => None,
        };

        let has_entrypoint = image_config
            .entrypoint
            .as_deref()
            .is_some_and(has_executable);
        let effective_cmd = override_cmd.as_ref().or(image_config.cmd.as_ref());
        let has_cmd = effective_cmd.is_some_and(|cmd| has_executable(cmd));
        if !has_entrypoint && !has_cmd {
            return Err(format!(
                "Image '{}' has no executable in its Entrypoint or Cmd. Enter a Command (and optional Arguments) to create a container.",
                self.image.trim()
            ));
        }

        // None is intentional: Docker then applies the image's Entrypoint and Cmd.
        Ok(ResolvedContainerCommand {
            entrypoint: None,
            cmd: override_cmd,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResolvedContainerCommand {
    pub entrypoint: Option<Vec<String>>,
    pub cmd: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImageCommandConfig {
    pub entrypoint: Option<Vec<String>>,
    pub cmd: Option<Vec<String>>,
}

fn has_executable(values: &[String]) -> bool {
    values.first().is_some_and(|value| !value.trim().is_empty())
}

fn parse_command_field(value: &str, label: &str) -> Result<Option<Vec<String>>, String> {
    if value.trim().is_empty() {
        return Ok(None);
    }
    let mut quote = None;
    for ch in value.chars() {
        match (quote, ch) {
            (Some(active), current) if active == current => quote = None,
            (None, '\'' | '"') => quote = Some(ch),
            _ => {}
        }
    }
    if quote.is_some() {
        return Err(format!("{label} contains an unmatched quote."));
    }
    let values = split_command_args(value);
    if values.is_empty() || values[0].trim().is_empty() {
        return Err(format!("{label} must begin with an executable."));
    }
    Ok(Some(values))
}

/// Parse and validate a bind mount or named-volume string (`source:destination[:mode]`),
/// handling Windows drive-letter paths (`C:\Users\dev\app:/app`) and translating
/// `/mnt/<drive>/...` paths when connected to a Windows-hosted Docker Desktop engine.
pub fn resolve_mount_spec(raw: &str, daemon_os_type: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Mount specification cannot be empty.".into());
    }

    // Split into (source, dest, optional_mode) without breaking on `C:\...` drive colon.
    let bytes = trimmed.as_bytes();
    let has_win_drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/');

    let (source, rest) = if has_win_drive {
        let after_drive = &trimmed[2..];
        let (src_rest, dst_part) = after_drive.split_once(':').ok_or_else(|| {
            format!(
                "Invalid mount '{trimmed}'. Expected HOST_PATH:CONTAINER_PATH (e.g. C:\\app:/app)."
            )
        })?;
        (format!("{}{}", &trimmed[..2], src_rest), dst_part)
    } else {
        let (src, dst) = trimmed.split_once(':').ok_or_else(|| {
            format!(
                "Invalid mount '{trimmed}'. Expected SOURCE:CONTAINER_PATH (e.g. data_vol:/data)."
            )
        })?;
        (src.to_string(), dst)
    };

    let (dest, mode) = match rest.split_once(':') {
        Some((d, m)) => (d.trim(), Some(m.trim())),
        None => (rest.trim(), None),
    };
    if dest.is_empty() {
        return Err(format!(
            "Container destination path is missing in '{trimmed}'."
        ));
    }

    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut resolved_source = source.trim().to_string();
    let is_bind_path = has_win_drive
        || resolved_source.starts_with('/')
        || resolved_source.starts_with('\\')
        || resolved_source.starts_with('.');

    if is_bind_path {
        // On Windows host, translate `/mnt/<drive>/...` if that Windows path exists,
        // preventing `mount denied: the source path "/mnt/c/..." doesn't contain colon`.
        #[cfg(windows)]
        if let Some(after_mnt) = resolved_source.strip_prefix("/mnt/")
            && let Some((drive, tail)) = after_mnt.split_once('/')
            && drive.len() == 1
            && drive.chars().all(|c| c.is_ascii_alphabetic())
        {
            let win_candidate = format!(
                "{}:\\{}",
                drive.to_ascii_uppercase(),
                tail.replace('/', "\\")
            );
            if std::path::Path::new(&win_candidate).exists() {
                resolved_source = win_candidate;
            } else {
                return Err(format!(
                    "WSL path '{resolved_source}' cannot be mounted directly by Windows Docker Desktop and '{win_candidate}' does not exist. Select a Windows folder via Browse."
                ));
            }
        }

        if daemon_os_type.eq_ignore_ascii_case("windows") && resolved_source.starts_with('/') {
            return Err(format!(
                "Linux-style path '{resolved_source}' is incompatible with a Windows-container Docker Engine. Use a Windows path like C:\\path."
            ));
        }
    }

    let mut out = format!("{resolved_source}:{dest}");
    if let Some(m) = mode
        && !m.is_empty()
    {
        out.push(':');
        out.push_str(m);
    }
    Ok(out)
}

/// Minimal quote-aware argument splitter for container command overrides.
pub fn split_command_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;

    for ch in input.chars() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(ch),
            (None, c) if c.is_whitespace() => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            (_, c) => current.push(c),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

/// State filter for the Containers table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ContainerStateFilter {
    #[default]
    All,
    Running,
    Stopped,
    Paused,
    Exited,
}

impl ContainerStateFilter {
    pub fn label(self) -> &'static str {
        match self {
            ContainerStateFilter::All => "All",
            ContainerStateFilter::Running => "Running",
            ContainerStateFilter::Stopped => "Stopped",
            ContainerStateFilter::Paused => "Paused",
            ContainerStateFilter::Exited => "Exited",
        }
    }

    pub fn all() -> [ContainerStateFilter; 5] {
        [
            ContainerStateFilter::All,
            ContainerStateFilter::Running,
            ContainerStateFilter::Stopped,
            ContainerStateFilter::Paused,
            ContainerStateFilter::Exited,
        ]
    }

    pub fn matches(self, state: Option<ContainerSummaryStateEnum>) -> bool {
        match self {
            ContainerStateFilter::All => true,
            ContainerStateFilter::Running => state == Some(ContainerSummaryStateEnum::RUNNING),
            ContainerStateFilter::Stopped => !matches!(
                state,
                Some(ContainerSummaryStateEnum::RUNNING | ContainerSummaryStateEnum::PAUSED)
            ),
            ContainerStateFilter::Paused => state == Some(ContainerSummaryStateEnum::PAUSED),
            ContainerStateFilter::Exited => state == Some(ContainerSummaryStateEnum::EXITED),
        }
    }
}

/// Sort column for the Containers table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ContainerSortKey {
    #[default]
    Name,
    State,
    Image,
    Created,
}

impl ContainerSortKey {
    pub fn label(self) -> &'static str {
        match self {
            ContainerSortKey::Name => "Name",
            ContainerSortKey::State => "State",
            ContainerSortKey::Image => "Image",
            ContainerSortKey::Created => "Created",
        }
    }

    pub fn all() -> [ContainerSortKey; 4] {
        [
            ContainerSortKey::Name,
            ContainerSortKey::State,
            ContainerSortKey::Image,
            ContainerSortKey::Created,
        ]
    }
}

pub fn container_display_name(container: &ContainerSummary) -> &str {
    container
        .names
        .as_ref()
        .and_then(|names| names.first())
        .map(|name| name.trim_start_matches('/'))
        .unwrap_or("(unnamed)")
}

pub fn format_ports(container: &ContainerSummary) -> String {
    let Some(ports) = &container.ports else {
        return "-".into();
    };
    if ports.is_empty() {
        return "-".into();
    }
    let mut parts = Vec::new();
    for p in ports.iter().take(4) {
        let typ = p.typ.as_ref().map(|t| t.as_ref()).unwrap_or("tcp");
        if let Some(pub_port) = p.public_port {
            parts.push(format!("{pub_port}:{}/{typ}", p.private_port));
        } else {
            parts.push(format!("{}/{typ}", p.private_port));
        }
    }
    if ports.len() > 4 {
        parts.push(format!("+{} more", ports.len() - 4));
    }
    parts.join(", ")
}

pub fn filter_and_sort_containers<'a>(
    containers: &'a [ContainerSummary],
    query: &str,
    state_filter: ContainerStateFilter,
    sort_key: ContainerSortKey,
    sort_ascending: bool,
) -> Vec<&'a ContainerSummary> {
    let q = query.trim().to_lowercase();
    let mut list: Vec<&ContainerSummary> = containers
        .iter()
        .filter(|c| state_filter.matches(c.state))
        .filter(|c| {
            if q.is_empty() {
                return true;
            }
            let name = container_display_name(c).to_lowercase();
            let image = c.image.as_deref().unwrap_or("").to_lowercase();
            let id = c.id.as_deref().unwrap_or("").to_lowercase();
            name.contains(&q) || image.contains(&q) || id.contains(&q)
        })
        .collect();

    list.sort_by(|a, b| {
        let ord = match sort_key {
            ContainerSortKey::Name => container_display_name(a)
                .to_lowercase()
                .cmp(&container_display_name(b).to_lowercase()),
            ContainerSortKey::State => format!("{:?}", a.state).cmp(&format!("{:?}", b.state)),
            ContainerSortKey::Image => a
                .image
                .as_deref()
                .unwrap_or("")
                .to_lowercase()
                .cmp(&b.image.as_deref().unwrap_or("").to_lowercase()),
            ContainerSortKey::Created => a.created.unwrap_or(0).cmp(&b.created.unwrap_or(0)),
        };
        if sort_ascending { ord } else { ord.reverse() }
    });

    list
}

// --- Async Docker Engine API operations ---

pub async fn list_all(client: &Docker) -> Result<Vec<ContainerSummary>, String> {
    let options = ListContainersOptionsBuilder::default().all(true).build();
    client
        .list_containers(Some(options))
        .await
        .map_err(|e| e.to_string())
}

pub async fn create(client: &Docker, spec: &CreateContainerSpec) -> Result<String, String> {
    spec.validate()?;
    let image_inspect = client
        .inspect_image(
            spec.image.trim(),
            None::<bollard::query_parameters::InspectImageOptions>,
        )
        .await
        .map_err(|error| format!("Could not inspect image '{}': {error}", spec.image.trim()))?;
    let image_config = image_inspect
        .config
        .map(|config| ImageCommandConfig {
            entrypoint: config.entrypoint,
            cmd: config.cmd,
        })
        .unwrap_or_default();
    let (name, body) = spec.build_body_for_daemon_with_image_config("linux", &image_config)?;
    let mut builder = CreateContainerOptionsBuilder::default();
    if let Some(ref n) = name {
        builder = builder.name(n);
    }
    let response = client
        .create_container(Some(builder.build()), body)
        .await
        .map_err(|e| e.to_string())?;
    if spec.auto_start {
        client
            .start_container(&response.id, None)
            .await
            .map_err(|e| {
                format!(
                    "Container created ({}), failed to start: {e}",
                    &response.id[..response.id.len().min(12)]
                )
            })?;
    }
    Ok(response.id)
}

pub async fn start(client: &Docker, id: &str) -> Result<(), String> {
    client
        .start_container(id, None)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub async fn stop(client: &Docker, id: &str, timeout_secs: u64) -> Result<(), String> {
    let options = StopContainerOptionsBuilder::default()
        .t(timeout_secs.min(i32::MAX as u64) as i32)
        .build();
    client
        .stop_container(id, Some(options))
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub async fn restart(client: &Docker, id: &str, timeout_secs: u64) -> Result<(), String> {
    let options = RestartContainerOptionsBuilder::default()
        .t(timeout_secs.min(i32::MAX as u64) as i32)
        .build();
    client
        .restart_container(id, Some(options))
        .await
        .map_err(|e| e.to_string())
}

pub async fn pause(client: &Docker, id: &str) -> Result<(), String> {
    client.pause_container(id).await.map_err(|e| e.to_string())
}

pub async fn unpause(client: &Docker, id: &str) -> Result<(), String> {
    client
        .unpause_container(id)
        .await
        .map_err(|e| e.to_string())
}

pub async fn kill(client: &Docker, id: &str, signal: Option<&str>) -> Result<(), String> {
    let mut builder = KillContainerOptionsBuilder::default();
    if let Some(sig) = signal {
        builder = builder.signal(sig);
    }
    client
        .kill_container(id, Some(builder.build()))
        .await
        .map_err(|e| e.to_string())
}

pub async fn rename(client: &Docker, id: &str, new_name: &str) -> Result<(), String> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        return Err("New container name cannot be empty.".into());
    }
    let options = RenameContainerOptionsBuilder::default()
        .name(trimmed)
        .build();
    client
        .rename_container(id, options)
        .await
        .map_err(|e| e.to_string())
}

pub async fn remove(
    client: &Docker,
    id: &str,
    force: bool,
    remove_volumes: bool,
) -> Result<(), String> {
    let options = RemoveContainerOptionsBuilder::default()
        .force(force)
        .v(remove_volumes)
        .build();
    client
        .remove_container(id, Some(options))
        .await
        .map_err(|e| e.to_string())
}

pub async fn prune(client: &Docker) -> Result<(usize, i64), String> {
    let options = PruneContainersOptionsBuilder::default().build();
    let res = client
        .prune_containers(Some(options))
        .await
        .map_err(|e| e.to_string())?;
    let count = res.containers_deleted.map(|v| v.len()).unwrap_or(0);
    let reclaimed = res.space_reclaimed.unwrap_or(0);
    Ok((count, reclaimed))
}

pub async fn inspect(client: &Docker, id: &str) -> Result<ContainerInspectResponse, String> {
    client
        .inspect_container(id, None)
        .await
        .map_err(|e| e.to_string())
}

pub async fn stats_once(client: &Docker, id: &str) -> Result<ContainerStatsSnapshot, String> {
    let options = StatsOptionsBuilder::default()
        .stream(false)
        .one_shot(true)
        .build();
    let mut stream = client.stats(id, Some(options));
    match stream.next().await {
        Some(Ok(resp)) => Ok(ContainerStatsSnapshot::from_response(id.to_string(), &resp)),
        Some(Err(e)) => Err(e.to_string()),
        None => Err("Docker returned no stats data for this container.".into()),
    }
}
