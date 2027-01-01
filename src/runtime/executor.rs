// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Background Tokio runtime and bounded command/event loop.
//!
//! Owns the single shared Tokio executor, keeps all Docker/daemon/Compose/sysinfo
//! I/O off the UI thread, and runs streaming tasks (logs, exec terminal, image
//! pulls/pushes, Docker events) as independent cancellable tasks so long-running
//! operations never stall other commands.

use crate::cloud::authentication::load_profiles;
use crate::cloud::pull::resolve_credentials;
use crate::cloud::search::RegistrySearchResult;
use crate::constants::{COMMAND_CHANNEL_CAP, EVENT_CHANNEL_CAP};
use crate::daemon::{DaemonClient, DaemonConfig, DaemonStatus};
use crate::docker::connection::StructuredError;
use crate::docker::images::ImageLayerProgress;
use crate::docker::logs::{
    LogEntry, LogReconnectPolicy, LogRecoveryOutcome, LogResumeDeduplicator, rfc3339_unix_seconds,
};
use crate::docker::{DockerService, compose, containers, exec, images, networks, volumes};
use crate::runtime::events::{Command, Event, LogStreamStatus};
use crate::state::app_state::{ActivityEntry, EngineStatus, current_clock_hms};
use crate::state::settings::Settings;
use crate::system::SystemMonitor;
use bollard::query_parameters::{
    CreateImageOptionsBuilder, LogsOptionsBuilder, PushImageOptionsBuilder,
};
use futures_util::StreamExt;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;

const MAX_ACTIVE_LOG_STREAMS: usize = 8;

/// Try to send an event on the bounded event channel without deadlocking.
fn emit(tx: &mpsc::Sender<Event>, event: Event) {
    if let Err(err) = tx.try_send(event) {
        tracing::debug!("event channel full or closed: {err}");
    }
}

fn emit_error(tx: &mpsc::Sender<Event>, context: &str, raw: &str) {
    let structured = StructuredError::classify(context, raw);
    emit(tx, Event::StructuredError(structured));
}

async fn next_command_or_reap_ai(
    command_rx: &mut mpsc::Receiver<Command>,
    ai_task: &mut Option<JoinHandle<Result<crate::ai::providers::AiReply, String>>>,
    event_tx: &mpsc::Sender<Event>,
) -> Option<Command> {
    loop {
        let Some(task) = ai_task.as_mut() else {
            return command_rx.recv().await;
        };
        let result = tokio::select! {
            biased;
            result = task => Some(result),
            command = command_rx.recv() => return command,
        };
        if let Some(result) = result {
            ai_task.take();
            match result {
                Ok(chat_result) => emit(event_tx, Event::AiChatResult(chat_result)),
                Err(error) if error.is_cancelled() => {}
                Err(error) => emit(
                    event_tx,
                    Event::AiChatResult(Err(format!("AI task failed: {error}"))),
                ),
            }
        }
    }
}

async fn stop_ai_prompt_task(
    task: JoinHandle<Result<crate::ai::providers::AiReply, String>>,
    event_tx: &mpsc::Sender<Event>,
    notify_cancelled: bool,
) {
    task.abort();
    match task.await {
        Ok(chat_result) => emit(event_tx, Event::AiChatResult(chat_result)),
        Err(error) if error.is_cancelled() => {
            if notify_cancelled {
                emit(
                    event_tx,
                    Event::AiChatResult(Err("Cancelled by user.".into())),
                );
            }
        }
        Err(error) => emit(
            event_tx,
            Event::AiChatResult(Err(format!("AI task failed: {error}"))),
        ),
    }
}

async fn wait_for_engine_replacement(
    connection: &mut watch::Receiver<EngineConnectionSnapshot>,
    command_tx: &mpsc::Sender<Command>,
    after_generation: u64,
) -> Option<Option<DockerService>> {
    let current = connection.borrow().clone();
    if current.shutting_down {
        return None;
    }
    if current.generation > after_generation
        && let Some(service) = current.service
    {
        return Some(Some(service));
    }
    if command_tx.send(Command::ReconnectDocker).await.is_err() {
        return None;
    }
    loop {
        if connection.changed().await.is_err() {
            return None;
        }
        let current = connection.borrow().clone();
        if current.shutting_down {
            return None;
        }
        if current.generation >= after_generation {
            return Some(current.service);
        }
    }
}

fn emit_log_status(
    tx: &mpsc::Sender<Event>,
    container_id: &str,
    subscription_id: u64,
    engine_generation: u64,
    status: LogStreamStatus,
) {
    emit(
        tx,
        Event::ContainerLogStreamState {
            container_id: container_id.to_owned(),
            subscription_id,
            engine_generation,
            status,
        },
    );
}

fn publish_connection(
    connection: &watch::Sender<EngineConnectionSnapshot>,
    events: &mpsc::Sender<Event>,
    snapshot: EngineConnectionSnapshot,
) {
    let generation = snapshot.generation;
    connection.send_replace(snapshot);
    emit(events, Event::EngineConnectionGeneration(generation));
}

fn emit_log_batch_if_current(
    tx: &mpsc::Sender<Event>,
    connection: &watch::Receiver<EngineConnectionSnapshot>,
    container_id: &str,
    subscription_id: u64,
    engine_generation: u64,
    entries: Vec<LogEntry>,
) {
    let current = connection.borrow();
    if !current.shutting_down && current.generation == engine_generation && !entries.is_empty() {
        emit(
            tx,
            Event::ContainerLogBatch {
                container_id: container_id.to_owned(),
                subscription_id,
                engine_generation,
                entries,
            },
        );
    }
}

fn is_missing_container_error(error: &str) -> bool {
    let error = error.to_ascii_lowercase();
    error.contains("no such container")
        || error.contains("container not found")
        || error.contains("404 page not found")
}

fn is_log_stream_container_running(
    status: Option<bollard::models::ContainerStateStatusEnum>,
) -> bool {
    status == Some(bollard::models::ContainerStateStatusEnum::RUNNING)
}

fn format_reclaimed(bytes: i64) -> String {
    crate::system::disk::format_bytes(bytes.max(0) as u64)
}

async fn invalidate_active_exec(active_exec: &mut Option<ActiveExec>, tx: &mpsc::Sender<Event>) {
    if let Some(exec) = active_exec.take() {
        let was_running = !exec.task.is_finished();
        exec.task.abort();
        let _ = exec.task.await;
        exec.resize_task.abort();
        let _ = exec.resize_task.await;
        if was_running {
            emit(
                tx,
                Event::ExecExited {
                    exec_id: Some(exec.exec_id),
                    exit_code: None,
                    error: Some(
                        "Docker Engine connection changed; start a new terminal session.".into(),
                    ),
                },
            );
        }
    }
}

/// Active exec session handle held by the command loop.
struct ActiveExec {
    exec_id: String,
    stdin_tx: mpsc::Sender<Vec<u8>>,
    task: JoinHandle<()>,
    resize_tx: watch::Sender<(u16, u16)>,
    resize_task: JoinHandle<()>,
}

struct LogStreamTask {
    subscription_id: u64,
    task: JoinHandle<()>,
}

struct ActiveTransfer {
    cancel: tokio::sync::oneshot::Sender<()>,
    task: JoinHandle<()>,
}

async fn stop_transfer(transfer: &mut Option<ActiveTransfer>) {
    if let Some(transfer) = transfer.take() {
        let _ = transfer.cancel.send(());
        let _ = transfer.task.await;
    }
}

async fn stop_log_streams(streams: &mut HashMap<String, LogStreamTask>) {
    for (_, stream) in streams.drain() {
        stream.task.abort();
        let _ = stream.task.await;
    }
}

/// Published by the command actor so long-lived operations can wait for the
/// authoritative connection instead of constructing their own Docker clients.
#[derive(Clone)]
struct EngineConnectionSnapshot {
    generation: u64,
    service: Option<DockerService>,
    shutting_down: bool,
}

#[derive(Debug)]
struct ReconnectBackoff {
    failures: u32,
    next_allowed: Instant,
}

impl Default for ReconnectBackoff {
    fn default() -> Self {
        Self {
            failures: 0,
            next_allowed: Instant::now(),
        }
    }
}

impl ReconnectBackoff {
    fn can_start(&self, now: Instant) -> bool {
        now >= self.next_allowed
    }

    fn failed(&mut self, now: Instant) {
        let delay_secs = (1u64 << self.failures.saturating_add(1).min(5)).min(30);
        self.failures = self.failures.saturating_add(1);
        self.next_allowed = now + Duration::from_secs(delay_secs);
    }

    fn succeeded(&mut self, now: Instant) {
        self.failures = 0;
        self.next_allowed = now;
    }
}

/// The application background runtime.
pub struct Runtime {
    inner: tokio::runtime::Runtime,
    command_tx: mpsc::Sender<Command>,
    #[allow(dead_code)]
    event_tx: mpsc::Sender<Event>,
    shutdown_ack: watch::Receiver<bool>,
}

impl Runtime {
    /// Create the runtime with bounded channels and start the command loop.
    pub fn new() -> anyhow::Result<(Self, mpsc::Receiver<Event>)> {
        let inner = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("oxendock-runtime")
            .enable_all()
            .build()?;

        let (command_tx, command_rx) = mpsc::channel::<Command>(COMMAND_CHANNEL_CAP);
        let (event_tx, event_rx) = mpsc::channel::<Event>(EVENT_CHANNEL_CAP);
        let (connection_tx, connection_rx) = watch::channel(EngineConnectionSnapshot {
            generation: 0,
            service: None,
            shutting_down: false,
        });
        let (shutdown_tx, shutdown_ack) = watch::channel(false);

        let rt = Self {
            inner,
            command_tx,
            event_tx: event_tx.clone(),
            shutdown_ack,
        };

        rt.spawn_command_loop(
            command_rx,
            event_tx,
            rt.command_tx.clone(),
            connection_tx,
            connection_rx,
            shutdown_tx,
        );

        Ok((rt, event_rx))
    }

    /// Cloneable bounded sender for UI -> background runtime commands.
    pub fn command_tx(&self) -> mpsc::Sender<Command> {
        self.command_tx.clone()
    }

    /// Spawn a background task on the shared runtime.
    pub fn spawn<F>(&self, future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.inner.spawn(future)
    }

    /// Block the calling thread on a future (never called on the UI render loop).
    pub fn block_on<F: std::future::Future>(&self, future: F) -> F::Output {
        self.inner.block_on(future)
    }

    /// Gracefully shut down the runtime and wait for background tasks to finish.
    pub fn shutdown(self) {
        let Self {
            inner,
            command_tx,
            mut shutdown_ack,
            ..
        } = self;
        inner.block_on(async move {
            if command_tx.send(Command::Shutdown).await.is_ok() {
                while !*shutdown_ack.borrow() {
                    if shutdown_ack.changed().await.is_err() {
                        break;
                    }
                }
            }
        });
        drop(inner);
    }

    fn spawn_command_loop(
        &self,
        mut command_rx: mpsc::Receiver<Command>,
        event_tx: mpsc::Sender<Event>,
        command_tx: mpsc::Sender<Command>,
        connection_tx: watch::Sender<EngineConnectionSnapshot>,
        connection_rx: watch::Receiver<EngineConnectionSnapshot>,
        shutdown_tx: watch::Sender<bool>,
    ) {
        self.inner.spawn(async move {
            let mut docker: Option<DockerService> = None;
            let mut daemon_os_type = String::from("linux");
            let mut compose_env = compose::ComposeEnvironment::default();
            let mut log_streams: HashMap<String, LogStreamTask> = HashMap::new();
            let mut next_log_subscription_id = 0u64;
            let mut transfer: Option<ActiveTransfer> = None;
            let mut events_task: Option<JoinHandle<()>> = None;
            let mut ai_task: Option<JoinHandle<Result<crate::ai::providers::AiReply, String>>> =
                None;
            let mut active_exec: Option<ActiveExec> = None;
            let mut reconnect_backoff = ReconnectBackoff::default();
            let monitor = Arc::new(Mutex::new(SystemMonitor::new()));

            loop {
                let Some(cmd) =
                    next_command_or_reap_ai(&mut command_rx, &mut ai_task, &event_tx).await
                else {
                    break;
                };
                match cmd {
                    Command::Shutdown => {
                        stop_log_streams(&mut log_streams).await;
                        stop_transfer(&mut transfer).await;
                        if let Some(task) = events_task.take() {
                            task.abort();
                            let _ = task.await;
                        }
                        if let Some(task) = ai_task.take() {
                            stop_ai_prompt_task(task, &event_tx, false).await;
                        }
                        if let Some(ex) = active_exec.take() {
                            ex.task.abort();
                            ex.resize_task.abort();
                            let _ = ex.task.await;
                            let _ = ex.resize_task.await;
                        }
                        let generation = connection_tx.borrow().generation.wrapping_add(1);
                        publish_connection(
                            &connection_tx,
                            &event_tx,
                            EngineConnectionSnapshot {
                                generation,
                                service: None,
                                shutting_down: true,
                            },
                        );
                        shutdown_tx.send_replace(true);
                        break;
                    }
                    Command::RefreshSystemInformation => {
                        let monitor = Arc::clone(&monitor);
                        let tx = event_tx.clone();
                        tokio::spawn(async move {
                            let res = tokio::task::spawn_blocking(move || {
                                monitor.lock().ok().map(|mut m| m.sample())
                            })
                            .await;
                            match res {
                                Ok(Some((host, disk, all_disks))) => {
                                    emit(&tx, Event::HostMetricsUpdated(host));
                                    if let Some(d) = disk {
                                        emit(&tx, Event::SystemInformationUpdated(d));
                                    }
                                    emit(&tx, Event::AllDisksUpdated(all_disks));
                                }
                                Ok(None) => {}
                                Err(err) => emit_error(
                                    &tx,
                                    "System metrics refresh",
                                    &err.to_string(),
                                ),
                            }
                        });
                    }
                    Command::RefreshDaemon => {
                        emit(
                            &event_tx,
                            Event::DaemonConnectionChanged(DaemonStatus::Connecting),
                        );
                        match DaemonConfig::from_environment() {
                            Ok(config) => {
                                let client = DaemonClient::new(config);
                                match client.request("health").await {
                                    Ok(response) if response.success => {
                                        emit(
                                            &event_tx,
                                            Event::DaemonConnectionChanged(DaemonStatus::Connected),
                                        );
                                        if let Ok(info_resp) = client.request("info").await
                                            && info_resp.success
                                            && let Some(result) = info_resp.result
                                        {
                                            emit(&event_tx, Event::DaemonInfo(result));
                                        }
                                    }
                                    Ok(response) => {
                                        let detail = response
                                            .error
                                            .map(|e| format!("{}: {}", e.code, e.message))
                                            .unwrap_or_else(|| "daemon request failed".into());
                                        emit(
                                            &event_tx,
                                            Event::DaemonConnectionChanged(DaemonStatus::Error(
                                                detail,
                                            )),
                                        );
                                    }
                                    Err(error) => {
                                        emit(
                                            &event_tx,
                                            Event::DaemonConnectionChanged(
                                                DaemonStatus::Disconnected,
                                            ),
                                        );
                                        tracing::debug!("daemon unavailable: {error}");
                                    }
                                }
                            }
                            Err(error) => {
                                emit(
                                    &event_tx,
                                    Event::DaemonConnectionChanged(DaemonStatus::Error(error)),
                                );
                            }
                        }
                    }
                    Command::StartDaemon => {
                        let config = match DaemonConfig::from_environment() {
                            Ok(c) => c,
                            Err(e) => {
                                emit(
                                    &event_tx,
                                    Event::DaemonConnectionChanged(DaemonStatus::Error(e)),
                                );
                                continue;
                            }
                        };
                        let daemon_path = find_daemon_executable();
                        let mut proc = std::process::Command::new(daemon_path);
                        proc.env("OXENDOCK_IPC_ENDPOINT", &config.endpoint);
                        proc.env("OXENDOCK_DATA_DIR", &config.data_dir);
                        proc.stdin(std::process::Stdio::null());
                        proc.stdout(std::process::Stdio::null());
                        proc.stderr(std::process::Stdio::null());
                        #[cfg(windows)]
                        {
                            use std::os::windows::process::CommandExt;
                            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                            proc.creation_flags(CREATE_NO_WINDOW);
                        }
                        match proc.spawn() {
                            Ok(_) => emit(
                                &event_tx,
                                Event::DaemonConnectionChanged(DaemonStatus::Connecting),
                            ),
                            Err(e) => emit(
                                &event_tx,
                                Event::DaemonConnectionChanged(DaemonStatus::Error(format!(
                                    "Could not start oxendockd: {e}"
                                ))),
                            ),
                        }
                    }
                    Command::StopDaemon => {
                        if let Ok(config) = DaemonConfig::from_environment() {
                            let client = DaemonClient::new(config);
                            match client.request("shutdown").await {
                                Ok(resp) if resp.success => emit(
                                    &event_tx,
                                    Event::DaemonConnectionChanged(DaemonStatus::Disconnected),
                                ),
                                Ok(resp) => {
                                    let detail = resp
                                        .error
                                        .map(|e| format!("{}: {}", e.code, e.message))
                                        .unwrap_or_else(|| "daemon shutdown failed".into());
                                    emit(
                                        &event_tx,
                                        Event::DaemonConnectionChanged(DaemonStatus::Error(detail)),
                                    );
                                }
                                Err(_) => emit(
                                    &event_tx,
                                    Event::DaemonConnectionChanged(DaemonStatus::Disconnected),
                                ),
                            }
                        }
                    }
                    cmd @ (Command::ConnectDocker | Command::ReconnectDocker) => {
                        let automatic = matches!(&cmd, Command::ReconnectDocker);
                        if automatic && !reconnect_backoff.can_start(Instant::now()) {
                            let generation =
                                connection_tx.borrow().generation.wrapping_add(1);
                            publish_connection(
                                &connection_tx,
                                &event_tx,
                                EngineConnectionSnapshot {
                                    generation,
                                    service: None,
                                    shutting_down: false,
                                },
                            );
                            continue;
                        }
                        if let Some(service) = docker.as_ref()
                            && service.health_check().await.is_ok()
                        {
                            reconnect_backoff.succeeded(Instant::now());
                            connection_tx.send_replace(connection_rx.borrow().clone());
                            if automatic {
                                continue;
                            }
                            emit(
                                &event_tx,
                                Event::EngineConnectionChanged(EngineStatus::Connected),
                            );
                            continue;
                        }
                        let had_connection = docker.take().is_some();
                        if had_connection {
                            invalidate_active_exec(&mut active_exec, &event_tx).await;
                        }
                        let generation = connection_tx.borrow().generation.wrapping_add(1);
                        publish_connection(
                            &connection_tx,
                            &event_tx,
                            EngineConnectionSnapshot {
                                generation,
                                service: None,
                                shutting_down: false,
                            },
                        );
                        emit(&event_tx, Event::EngineConnectionChanged(EngineStatus::Connecting));
                        let custom_ep = Settings::load().docker_endpoint;
                        let ep_opt = (!custom_ep.trim().is_empty()).then_some(custom_ep.as_str());
                        match DockerService::connect_with_health_endpoint(ep_opt).await {
                            Ok(service) => {
                                reconnect_backoff.succeeded(Instant::now());
                                emit(
                                    &event_tx,
                                    Event::EngineConnectionChanged(EngineStatus::Connected),
                                );
                                // Fetch metadata and storage asynchronously.
                                let svc_meta = service.clone();
                                let tx_meta = event_tx.clone();
                                if let Ok(meta) = svc_meta.fetch_metadata().await {
                                    if !meta.os_type.is_empty() {
                                        daemon_os_type = meta.os_type.clone();
                                    }
                                    emit(&tx_meta, Event::EngineMetadataUpdated(Box::new(meta)));
                                }
                                tokio::spawn(async move {
                                    if let Ok(df) = svc_meta.fetch_storage_summary().await {
                                        emit(&tx_meta, Event::DockerStorageUpdated(df));
                                    }
                                });

                                // Restart Docker Engine event watcher.
                                if let Some(task) = events_task.take() {
                                    task.abort();
                                    let _ = task.await;
                                }
                                events_task = Some(spawn_docker_events_stream(
                                    service.clone(),
                                    event_tx.clone(),
                                    command_tx.clone(),
                                ));

                                // Refresh inventories cleanly on connection.
                                spawn_refresh_inventories(service.clone(), event_tx.clone());
                                docker = Some(service.clone());
                                let generation = connection_tx.borrow().generation.wrapping_add(1);
                                publish_connection(
                                    &connection_tx,
                                    &event_tx,
                                    EngineConnectionSnapshot {
                                        generation,
                                        service: Some(service),
                                        shutting_down: false,
                                    },
                                );
                            }
                            Err(err) => {
                                reconnect_backoff.failed(Instant::now());
                                let structured = StructuredError::classify(
                                    "Docker Engine connection",
                                    &err.to_string(),
                                );
                                emit(
                                    &event_tx,
                                    Event::EngineConnectionChanged(EngineStatus::Disconnected(
                                        structured.what_happened.clone(),
                                    )),
                                );
                                emit(&event_tx, Event::StructuredError(structured));
                                docker = None;
                                let generation = connection_tx.borrow().generation.wrapping_add(1);
                                publish_connection(
                                    &connection_tx,
                                    &event_tx,
                                    EngineConnectionSnapshot {
                                        generation,
                                        service: None,
                                        shutting_down: false,
                                    },
                                );
                            }
                        }
                    }
                    Command::PingDocker => {
                        if let Some(service) = &docker {
                            match service.health_check().await {
                                Ok(_) => emit(
                                    &event_tx,
                                    Event::EngineConnectionChanged(EngineStatus::Connected),
                                ),
                                Err(e) => {
                                    let structured = StructuredError::classify(
                                        "Docker health check",
                                        &e.to_string(),
                                    );
                                    emit(
                                        &event_tx,
                                        Event::EngineConnectionChanged(EngineStatus::Disconnected(
                                            structured.what_happened.clone(),
                                        )),
                                    );
                                    docker = None;
                                    invalidate_active_exec(&mut active_exec, &event_tx).await;
                                    let generation = connection_tx.borrow().generation.wrapping_add(1);
                                    publish_connection(
                                        &connection_tx,
                                        &event_tx,
                                        EngineConnectionSnapshot {
                                            generation,
                                            service: None,
                                            shutting_down: false,
                                        },
                                    );
                                }
                            }
                        }
                    }
                    Command::FetchEngineMetadata => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match service.fetch_metadata().await {
                                    Ok(meta) => {
                                        emit(&tx, Event::EngineMetadataUpdated(Box::new(meta)))
                                    }
                                    Err(e) => {
                                        emit_error(&tx, "Engine metadata", &e.to_string());
                                    }
                                }
                            });
                        }
                    }
                    Command::FetchDockerStorage => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match service.fetch_storage_summary().await {
                                    Ok(df) => emit(&tx, Event::DockerStorageUpdated(df)),
                                    Err(e) => {
                                        tracing::debug!("docker df unavailable: {e}");
                                    }
                                }
                            });
                        }
                    }
                    Command::StartDockerDesktop => {
                        emit(&event_tx, Event::EngineConnectionChanged(EngineStatus::Recovering));
                        start_docker_desktop(&event_tx);
                    }
                    Command::InstallDockerDesktop => {
                        install_docker_desktop(&event_tx);
                    }
                    // --- Containers ---
                    Command::ListContainers => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match containers::list_all(service.client()).await {
                                    Ok(list) => emit(&tx, Event::ContainerList(list)),
                                    Err(e) => emit_error(&tx, "List containers", &e),
                                }
                            });
                        } else {
                            emit(
                                &event_tx,
                                Event::ContainerList(Vec::new()),
                            );
                        }
                    }
                    Command::CreateContainer(spec) => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            let os_type = daemon_os_type.clone();
                            tokio::spawn(async move {
                                if let Err(e) = spec.validate_for_daemon(&os_type) {
                                    emit(&tx, Event::CreateContainerFailed(e));
                                    return;
                                }
                                let image_inspect = match service.client().inspect_image(
                                    spec.image.trim(),
                                    None::<bollard::query_parameters::InspectImageOptions>,
                                ).await {
                                    Ok(inspect) => inspect,
                                    Err(error) => {
                                        emit(&tx, Event::CreateContainerFailed(format!(
                                            "Could not inspect image '{}': {error}", spec.image.trim()
                                        )));
                                        return;
                                    }
                                };
                                let image_config = image_inspect.config.map(|config| {
                                    containers::ImageCommandConfig {
                                        entrypoint: config.entrypoint,
                                        cmd: config.cmd,
                                    }
                                }).unwrap_or_default();
                                let (name, body) = match spec.build_body_for_daemon_with_image_config(
                                    &os_type,
                                    &image_config,
                                ) {
                                    Ok(body) => body,
                                    Err(error) => {
                                        emit(&tx, Event::CreateContainerFailed(error));
                                        return;
                                    }
                                };
                                let mut builder =
                                    bollard::query_parameters::CreateContainerOptionsBuilder::default();
                                if let Some(ref n) = name {
                                    builder = builder.name(n);
                                }
                                match service
                                    .client()
                                    .create_container(Some(builder.build()), body)
                                    .await
                                {
                                    Ok(resp) => {
                                        if spec.auto_start
                                            && let Err(e) =
                                                containers::start(service.client(), &resp.id).await
                                        {
                                            emit_error(&tx, "Start created container", &e);
                                        }
                                        let id = resp.id;
                                        let short = &id[..id.len().min(12)];
                                        emit(
                                            &tx,
                                            Event::OperationSucceeded {
                                                title: "Container created".into(),
                                                message: format!(
                                                    "{} ({short})",
                                                    if spec.name.is_empty() {
                                                        &spec.image
                                                    } else {
                                                        &spec.name
                                                    }
                                                ),
                                            },
                                        );
                                        emit(
                                            &tx,
                                            Event::ActivityEvent(ActivityEntry {
                                                timestamp: current_clock_hms(),
                                                kind: "container".into(),
                                                action: "create".into(),
                                                target: if spec.name.is_empty() {
                                                    short.to_string()
                                                } else {
                                                    spec.name.clone()
                                                },
                                                detail: spec.image.clone(),
                                            }),
                                        );
                                        if let Ok(list) = containers::list_all(service.client()).await
                                        {
                                            emit(&tx, Event::ContainerList(list));
                                        }
                                    }
                                    Err(e) => emit(
                                        &tx,
                                        Event::CreateContainerFailed(format!(
                                            "Docker rejected container creation: {e}"
                                        )),
                                    ),
                                }
                            });
                        } else {
                            emit(
                                &event_tx,
                                Event::CreateContainerFailed("Docker is not connected".into()),
                            );
                        }
                    }
                    Command::StartContainer(id) => {
                        run_container_op(
                            docker.clone(),
                            event_tx.clone(),
                            id,
                            "Start container",
                            "start",
                            |c, id| async move { containers::start(&c, &id).await },
                        );
                    }
                    Command::StopContainer(id, timeout) => {
                        run_container_op(
                            docker.clone(),
                            event_tx.clone(),
                            id,
                            "Stop container",
                            "stop",
                            move |c, id| async move { containers::stop(&c, &id, timeout).await },
                        );
                    }
                    Command::RestartContainer(id, timeout) => {
                        run_container_op(
                            docker.clone(),
                            event_tx.clone(),
                            id,
                            "Restart container",
                            "restart",
                            move |c, id| async move { containers::restart(&c, &id, timeout).await },
                        );
                    }
                    Command::PauseContainer(id) => {
                        run_container_op(
                            docker.clone(),
                            event_tx.clone(),
                            id,
                            "Pause container",
                            "pause",
                            |c, id| async move { containers::pause(&c, &id).await },
                        );
                    }
                    Command::UnpauseContainer(id) => {
                        run_container_op(
                            docker.clone(),
                            event_tx.clone(),
                            id,
                            "Unpause container",
                            "unpause",
                            |c, id| async move { containers::unpause(&c, &id).await },
                        );
                    }
                    Command::KillContainer(id) => {
                        run_container_op(
                            docker.clone(),
                            event_tx.clone(),
                            id,
                            "Kill container",
                            "kill",
                            |c, id| async move { containers::kill(&c, &id, None).await },
                        );
                    }
                    Command::RenameContainer(id, new_name) => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match containers::rename(service.client(), &id, &new_name).await {
                                    Ok(()) => {
                                        emit(
                                            &tx,
                                            Event::OperationSucceeded {
                                                title: "Container renamed".into(),
                                                message: format!("Renamed to '{new_name}'"),
                                            },
                                        );
                                        if let Ok(list) = containers::list_all(service.client()).await
                                        {
                                            emit(&tx, Event::ContainerList(list));
                                        }
                                    }
                                    Err(e) => emit_error(&tx, "Rename container", &e),
                                }
                            });
                        }
                    }
                    Command::RemoveContainer(id, force, remove_volumes) => {
                        run_container_op(
                            docker.clone(),
                            event_tx.clone(),
                            id,
                            "Remove container",
                            "destroy",
                            move |c, id| async move {
                                containers::remove(&c, &id, force, remove_volumes).await
                            },
                        );
                    }
                    Command::PruneContainers => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match containers::prune(service.client()).await {
                                    Ok((count, reclaimed)) => {
                                        emit(
                                            &tx,
                                            Event::OperationSucceeded {
                                                title: "Containers pruned".into(),
                                                message: format!(
                                                    "Removed {count} container(s), reclaimed {}.",
                                                    format_reclaimed(reclaimed)
                                                ),
                                            },
                                        );
                                        if let Ok(list) = containers::list_all(service.client()).await
                                        {
                                            emit(&tx, Event::ContainerList(list));
                                        }
                                    }
                                    Err(e) => emit_error(&tx, "Prune containers", &e),
                                }
                            });
                        }
                    }
                    Command::InspectContainer(id) => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match containers::inspect(service.client(), &id).await {
                                    Ok(details) => {
                                        emit(&tx, Event::ContainerInspect(Box::new(details)))
                                    }
                                    Err(e) => emit_error(&tx, "Inspect container", &e),
                                }
                            });
                        }
                    }
                    Command::FetchContainerStats(id) => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                if let Ok(snapshot) =
                                    containers::stats_once(service.client(), &id).await
                                {
                                    emit(&tx, Event::ContainerStats(snapshot));
                                }
                            });
                        }
                    }
                    // --- Logs (live, cancellable) ---
                    Command::ContainerLogContainerStopped(id) => {
                        let matches: Vec<String> = log_streams
                            .keys()
                            .filter(|stream_id| {
                                stream_id.starts_with(&id) || id.starts_with(stream_id.as_str())
                            })
                            .cloned()
                            .collect();
                        for stream_id in matches {
                            if let Some(task) = log_streams.remove(&stream_id) {
                                task.task.abort();
                                let _ = task.task.await;
                                emit(
                                    &event_tx,
                                    Event::ContainerLogStreamState {
                                        container_id: stream_id,
                                        subscription_id: task.subscription_id,
                                        engine_generation: connection_rx.borrow().generation,
                                        status: LogStreamStatus::Stopped,
                                    },
                                );
                            }
                        }
                    }
                    Command::StopLogStream => {
                        stop_log_streams(&mut log_streams).await;
                    }
                    Command::StreamLogs(id) => {
                        if let Some(previous) = log_streams.remove(&id) {
                            previous.task.abort();
                            let _ = previous.task.await;
                        }
                        log_streams.retain(|_, stream| !stream.task.is_finished());
                        if !log_streams.contains_key(&id)
                            && log_streams.len() >= MAX_ACTIVE_LOG_STREAMS
                        {
                            next_log_subscription_id =
                                next_log_subscription_id.wrapping_add(1);
                            emit_log_status(
                                &event_tx,
                                &id,
                                next_log_subscription_id,
                                connection_rx.borrow().generation,
                                LogStreamStatus::CapacityReached,
                            );
                            continue;
                        }
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            let reconnect_tx = command_tx.clone();
                            let mut connection = connection_rx.clone();
                            next_log_subscription_id = next_log_subscription_id.wrapping_add(1);
                            let subscription_id = next_log_subscription_id;
                            let mut engine_generation = connection.borrow().generation;
                            emit(
                                &tx,
                                Event::ContainerLogStreamState {
                                    container_id: id.clone(),
                                    subscription_id,
                                    engine_generation,
                                    status: LogStreamStatus::Starting,
                                },
                            );
                            let stream_id = id.clone();
                            let handle = tokio::spawn(async move {
                                let mut service = service;
                                let mut since = 0i32;
                                let mut retry = LogReconnectPolicy::default();
                                let mut deduplicator = LogResumeDeduplicator::default();
                                let mut awaiting_resume = false;
                                let mut final_status = LogStreamStatus::Stopped;
                                'reattach: loop {
                                    let options = LogsOptionsBuilder::default().stdout(true).stderr(true).timestamps(true).follow(true).since(since).tail(if since == 0 { "300" } else { "all" }).build();
                                    let mut stream = service.client().logs(&id, Some(options));
                                    let mut batch = Vec::with_capacity(32);
                                    let mut flush_tick = tokio::time::interval(std::time::Duration::from_millis(120));
                                    loop {
                                        tokio::select! {
                                            maybe = stream.next() => match maybe {
                                                Some(Ok(output)) => {
                                                    let resuming = awaiting_resume;
                                                    if resuming {
                                                        let (auto_resumed, manual_refresh_required) =
                                                            LogRecoveryOutcome::AutoResumed.diagnostic_fields();
                                                        tracing::info!(container_id = %id, auto_resumed, manual_refresh_required, "container log stream reattached");
                                                        engine_generation = connection.borrow().generation;
                                                        final_status = LogStreamStatus::Active;
                                                        emit_log_status(&tx, &id, subscription_id, engine_generation, LogStreamStatus::Active);
                                                        awaiting_resume = false;
                                                        retry.stream_resumed();
                                                    }
                                                    let entries = if deduplicator.is_resuming() {
                                                        deduplicator.filter_resumed(LogEntry::from_output(output))
                                                    } else {
                                                        let entries = LogEntry::from_output(output);
                                                        deduplicator.observe(entries.iter().cloned());
                                                        entries
                                                    };
                                                    for entry in &entries {
                                                        if let Some(seconds) = entry
                                                            .timestamp
                                                            .as_deref()
                                                            .and_then(rfc3339_unix_seconds)
                                                        {
                                                            since = since.max(seconds.min(i32::MAX as i64) as i32);
                                                        }
                                                    }
                                                    batch.extend(entries);
                                                    if batch.len() >= 64 {
                                                        emit_log_batch_if_current(&tx, &connection, &id, subscription_id, engine_generation, std::mem::take(&mut batch));
                                                    }
                                                },
                                                Some(Err(e)) => {
                                                    let error = e.to_string();
                                                    if is_missing_container_error(&error) {
                                                        final_status = LogStreamStatus::ContainerUnavailable("The container no longer exists.".into());
                                                        break 'reattach;
                                                    }
                                                    tracing::debug!(container_id = %id, %error, "log stream interrupted");
                                                    break;
                                                },
                                                None => break 'reattach,
                                            },
                                            _ = flush_tick.tick() => if !batch.is_empty() {
                                                emit_log_batch_if_current(&tx, &connection, &id, subscription_id, engine_generation, std::mem::take(&mut batch));
                                            },
                                            changed = connection.changed() => {
                                                if changed.is_err() || connection.borrow().shutting_down {
                                                    final_status = LogStreamStatus::Stopped;
                                                    break 'reattach;
                                                }
                                                let current = connection.borrow();
                                                if current.generation != engine_generation || current.service.is_none() {
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                    emit_log_batch_if_current(&tx, &connection, &id, subscription_id, engine_generation, batch);
                                    deduplicator.begin_resume();
                                    final_status = LogStreamStatus::Reconnecting;
                                    emit_log_status(&tx, &id, subscription_id, engine_generation, final_status.clone());
                                    let Some(delay) = retry.next_delay() else {
                                        let (auto_resumed, manual_refresh_required) =
                                            LogRecoveryOutcome::ManualRefreshRequired.diagnostic_fields();
                                        tracing::warn!(container_id = %id, auto_resumed, manual_refresh_required, "container log stream could not be reattached");
                                        final_status = LogStreamStatus::ManualRefreshRequired;
                                        break;
                                    };
                                    let observed_generation = connection.borrow().generation;
                                    tokio::time::sleep(delay).await;
                                    match wait_for_engine_replacement(
                                        &mut connection,
                                        &reconnect_tx,
                                        observed_generation,
                                    )
                                    .await
                                    {
                                        Some(Some(reconnected)) => {
                                            match reconnected.client().inspect_container(&id, None).await {
                                                Ok(details) => {
                                                    let running = is_log_stream_container_running(
                                                        details.state.and_then(|state| state.status),
                                                    );
                                                    if !running {
                                                        final_status = LogStreamStatus::ContainerUnavailable("The container stopped while the Engine was reconnecting.".into());
                                                        break 'reattach;
                                                    }
                                                }
                                                Err(error) if is_missing_container_error(&error.to_string()) => {
                                                    final_status = LogStreamStatus::ContainerUnavailable("The container was removed while the Engine was reconnecting.".into());
                                                    break 'reattach;
                                                }
                                                Err(error) => {
                                                    tracing::debug!(container_id = %id, %error, "container is not ready for log reattachment");
                                                    continue;
                                                }
                                            }
                                            service = reconnected;
                                            engine_generation = connection.borrow().generation;
                                            awaiting_resume = true;
                                        }
                                        Some(None) => continue,
                                        None => {
                                            final_status = LogStreamStatus::Stopped;
                                            break 'reattach;
                                        },
                                    }
                                }
                                emit_log_status(&tx, &id, subscription_id, engine_generation, final_status);
                            });
                            log_streams.insert(
                                stream_id,
                                LogStreamTask {
                                    subscription_id,
                                    task: handle,
                                },
                            );
                        } else {
                            emit_error(&event_tx, "Stream logs", "Docker is not connected");
                        }
                    }
                    // --- Interactive Terminal / Exec ---
                    Command::StopExecSession => {
                        if let Some(ex) = active_exec.take() {
                            ex.task.abort();
                            ex.resize_task.abort();
                            let _ = ex.task.await;
                            let _ = ex.resize_task.await;
                        }
                    }
                    Command::StartExecSession {
                        container_id,
                        shell,
                        cols,
                        rows,
                    } => {
                        if let Some(ex) = active_exec.take() {
                            ex.task.abort();
                            ex.resize_task.abort();
                            let _ = ex.task.await;
                            let _ = ex.resize_task.await;
                        }
                        if let Some(service) = docker.clone() {
                            let client = service.client().clone();
                            match exec::start_interactive_exec(
                                &client,
                                &container_id,
                                shell.as_deref(),
                                cols,
                                rows,
                            )
                            .await
                            {
                                Ok((exec_id, used_shell, stdin_tx, exit_rx, mut output)) => {
                                    emit(
                                        &event_tx,
                                        Event::ExecStarted {
                                            container_id,
                                            exec_id: exec_id.clone(),
                                            shell: used_shell,
                                        },
                                    );
                                    let tx = event_tx.clone();
                                    let output_exec_id = exec_id.clone();
                                    let resize_client = client.clone();
                                    let resize_exec_id = exec_id.clone();
                                    let (resize_tx, mut resize_rx) = watch::channel((cols, rows));
                                    let resize_task = tokio::spawn(async move {
                                        while resize_rx.changed().await.is_ok() {
                                            let (cols, rows) = *resize_rx.borrow_and_update();
                                            if let Err(error) = exec::resize_exec_session(
                                                &resize_client,
                                                &resize_exec_id,
                                                cols,
                                                rows,
                                            )
                                            .await
                                            {
                                                tracing::debug!(%error, "could not resize active exec PTY");
                                            }
                                        }
                                    });
                                    let handle = tokio::spawn(async move {
                                        while let Some(chunk) = output.next().await {
                                            match chunk {
                                                Ok(bollard::container::LogOutput::StdOut { message })
                                                | Ok(bollard::container::LogOutput::StdErr { message })
                                                | Ok(bollard::container::LogOutput::Console { message }) => {
                                                    let text = String::from_utf8_lossy(&message);
                                                    let cleaned = exec::strip_ansi_codes(&text);
                                                    if !cleaned.is_empty() {
                                                        emit(&tx, Event::ExecOutput {
                                                            exec_id: output_exec_id.clone(),
                                                            text: cleaned,
                                                        });
                                                    }
                                                }
                                                Ok(_) => {}
                                                Err(e) => {
                                                    emit(
                                                        &tx,
                                                        Event::ExecExited {
                                                            exec_id: Some(output_exec_id.clone()),
                                                            exit_code: None,
                                                            error: Some(e.to_string()),
                                                        },
                                                    );
                                                    return;
                                                }
                                            }
                                        }
                                        let code = exit_rx.await.ok().flatten();
                                        emit(
                                            &tx,
                                            Event::ExecExited {
                                                exec_id: Some(output_exec_id),
                                                exit_code: code,
                                                error: None,
                                            },
                                        );
                                    });
                                    active_exec = Some(ActiveExec {
                                        exec_id,
                                        stdin_tx,
                                        task: handle,
                                        resize_tx,
                                        resize_task,
                                    });
                                }
                                Err(e) => {
                                    emit(
                                        &event_tx,
                                        Event::ExecExited {
                                            exec_id: None,
                                            exit_code: None,
                                            error: Some(e),
                                        },
                                    );
                                }
                            }
                        } else {
                            emit(
                                &event_tx,
                                Event::ExecExited {
                                    exec_id: None,
                                    exit_code: None,
                                    error: Some("Docker Engine is not connected.".into()),
                                },
                            );
                        }
                    }
                    Command::SendExecInput(bytes) => {
                        if let Some(ex) = &active_exec {
                            let _ = ex.stdin_tx.try_send(bytes);
                        }
                    }
                    Command::ResizeExec { cols, rows } => {
                        if let Some(ex) = &active_exec {
                            ex.resize_tx.send_replace((cols, rows));
                        }
                    }
                    // --- Images ---
                    Command::ListImages => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match images::list_all(service.client()).await {
                                    Ok(list) => emit(&tx, Event::ImageList(list)),
                                    Err(e) => emit_error(&tx, "List images", &e),
                                }
                            });
                        } else {
                            emit(&event_tx, Event::ImageList(Vec::new()));
                        }
                    }
                    Command::InspectImage(image_ref) => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            let reference = image_ref.clone();
                            tokio::spawn(async move {
                                match images::inspect(service.client(), &image_ref).await {
                                    Ok(insp) => emit(
                                        &tx,
                                        Event::ImageInspect {
                                            reference,
                                            inspect: Box::new(insp),
                                        },
                                    ),
                                    Err(e) => {
                                        emit_error(&tx, "Inspect image", &e);
                                        emit(
                                            &tx,
                                            Event::ImageInspectFailed {
                                                reference,
                                                error: e,
                                            },
                                        );
                                    }
                                }
                            });
                        }
                    }
                    Command::FetchImageHistory(image_ref) => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            let reference = image_ref.clone();
                            tokio::spawn(async move {
                                match images::history(service.client(), &image_ref).await {
                                    Ok(history) => emit(
                                        &tx,
                                        Event::ImageHistory { reference, history },
                                    ),
                                    Err(error) => {
                                        emit_error(&tx, "Image history", &error);
                                        emit(
                                            &tx,
                                            Event::ImageHistoryFailed { reference, error },
                                        );
                                    }
                                }
                            });
                        }
                    }
                    Command::TagImage { source, repo, tag } => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match images::tag(service.client(), &source, &repo, &tag).await {
                                    Ok(()) => {
                                        emit(
                                            &tx,
                                            Event::OperationSucceeded {
                                                title: "Image tagged".into(),
                                                message: format!("{repo}:{tag}"),
                                            },
                                        );
                                        if let Ok(list) = images::list_all(service.client()).await {
                                            emit(&tx, Event::ImageList(list));
                                        }
                                    }
                                    Err(e) => emit_error(&tx, "Tag image", &e),
                                }
                            });
                        }
                    }
                    Command::RemoveImage { reference, force } => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match images::remove(service.client(), &reference, force).await {
                                    Ok(()) => {
                                        emit(
                                            &tx,
                                            Event::OperationSucceeded {
                                                title: "Image removed".into(),
                                                message: reference.clone(),
                                            },
                                        );
                                        emit(
                                            &tx,
                                            Event::ActivityEvent(ActivityEntry {
                                                timestamp: current_clock_hms(),
                                                kind: "image".into(),
                                                action: "delete".into(),
                                                target: reference,
                                                detail: String::new(),
                                            }),
                                        );
                                        if let Ok(list) = images::list_all(service.client()).await {
                                            emit(&tx, Event::ImageList(list));
                                        }
                                    }
                                    Err(e) => emit_error(&tx, "Remove image", &e),
                                }
                            });
                        }
                    }
                    Command::PruneImages { dangling_only } => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match images::prune(service.client(), dangling_only).await {
                                    Ok((count, reclaimed)) => {
                                        emit(
                                            &tx,
                                            Event::OperationSucceeded {
                                                title: "Images pruned".into(),
                                                message: format!(
                                                    "Removed {count} item(s), reclaimed {}.",
                                                    format_reclaimed(reclaimed)
                                                ),
                                            },
                                        );
                                        if let Ok(list) = images::list_all(service.client()).await {
                                            emit(&tx, Event::ImageList(list));
                                        }
                                    }
                                    Err(e) => emit_error(&tx, "Prune images", &e),
                                }
                            });
                        }
                    }
                    Command::CancelImageTransfer => {
                        stop_transfer(&mut transfer).await;
                    }
                    Command::PullImage {
                        repository,
                        tag,
                        registry_id,
                    } => {
                        stop_transfer(&mut transfer).await;
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            let eff_tag = if tag.trim().is_empty() {
                                "latest".into()
                            } else {
                                tag.trim().to_string()
                            };
                            let reference = format!("{}:{eff_tag}", repository.trim());
                            let transfer_id = uuid::Uuid::new_v4().to_string();
                            let creds = match registry_id.as_deref().filter(|s| !s.is_empty()) {
                                Some(reg_id) => {
                                    let profiles = load_profiles();
                                    match resolve_credentials(Some(reg_id), &profiles) {
                                        Ok(c) => c,
                                        Err(e) => {
                                            emit_error(&tx, "Pull image auth", &e);
                                            continue;
                                        }
                                    }
                                }
                                None => None,
                            };

                            emit(
                                &tx,
                                Event::ImageTransferStarted {
                                    transfer_id: transfer_id.clone(),
                                    reference: reference.clone(),
                                    operation: "Pull".into(),
                                    registry_id: registry_id.clone(),
                                },
                            );
                            let (cancel_tx, mut cancel_rx) = tokio::sync::oneshot::channel();
                            let task = tokio::spawn(async move {
                                let options = CreateImageOptionsBuilder::default()
                                    .from_image(repository.trim())
                                    .tag(&eff_tag)
                                    .build();
                                let mut stream =
                                    service.client().create_image(Some(options), None, creds);
                                let mut error_out: Option<String> = None;
                                loop {
                                    let item = tokio::select! {
                                        biased;
                                        _ = &mut cancel_rx => {
                                            error_out = Some("Cancelled by user.".into());
                                            break;
                                        }
                                        item = stream.next() => item,
                                    };
                                    let Some(item) = item else { break; };
                                    match item {
                                        Ok(info) => {
                                            if let Some(error) = images::pull_stream_error(&info) {
                                                error_out = Some(error);
                                                break;
                                            }
                                            let layer = ImageLayerProgress {
                                                id: info.id.unwrap_or_default(),
                                                status: info.status.unwrap_or_default(),
                                                current: info
                                                    .progress_detail
                                                    .as_ref()
                                                    .and_then(|d| d.current)
                                                    .map(|v| v.max(0) as u64),
                                                total: info
                                                    .progress_detail
                                                    .as_ref()
                                                    .and_then(|d| d.total)
                                                    .map(|v| v.max(0) as u64),
                                            };
                                            emit(&tx, Event::ImageLayerProgress {
                                                transfer_id: transfer_id.clone(),
                                                reference: reference.clone(),
                                                operation: "Pull".into(),
                                                layer,
                                            });
                                        }
                                        Err(e) => {
                                            error_out = Some(e.to_string());
                                            break;
                                        }
                                    }
                                }
                                let _ = tx.send(Event::ImageTransferFinished {
                                        transfer_id,
                                        reference: reference.clone(),
                                        operation: "Pull".into(),
                                        error: error_out.clone(),
                                    }).await;
                                if let Some(err) = error_out {
                                    emit_error(&tx, &format!("Pull {reference}"), &err);
                                } else {
                                    emit(
                                        &tx,
                                        Event::OperationSucceeded {
                                            title: "Image pulled".into(),
                                            message: reference.clone(),
                                        },
                                    );
                                    emit(
                                        &tx,
                                        Event::ActivityEvent(ActivityEntry {
                                            timestamp: current_clock_hms(),
                                            kind: "image".into(),
                                            action: "pull".into(),
                                            target: reference,
                                            detail: String::new(),
                                        }),
                                    );
                                    if let Ok(list) = images::list_all(service.client()).await {
                                        emit(&tx, Event::ImageList(list));
                                    }
                                }
                            });
                            transfer = Some(ActiveTransfer {
                                cancel: cancel_tx,
                                task,
                            });
                        } else {
                            emit_error(&event_tx, "Pull image", "Docker is not connected");
                        }
                    }
                    Command::PushImage {
                        reference,
                        registry_id,
                    } => {
                        stop_transfer(&mut transfer).await;
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            let transfer_id = uuid::Uuid::new_v4().to_string();
                            let creds = match registry_id.as_deref().filter(|s| !s.is_empty()) {
                                Some(reg_id) => {
                                    let profiles = load_profiles();
                                    match resolve_credentials(Some(reg_id), &profiles) {
                                        Ok(c) => c,
                                        Err(e) => {
                                            emit_error(&tx, "Push image auth", &e);
                                            continue;
                                        }
                                    }
                                }
                                None => None,
                            };
                            emit(
                                &tx,
                                Event::ImageTransferStarted {
                                    transfer_id: transfer_id.clone(),
                                    reference: reference.clone(),
                                    operation: "Push".into(),
                                    registry_id: registry_id.clone(),
                                },
                            );
                            let (cancel_tx, mut cancel_rx) = tokio::sync::oneshot::channel();
                            let task = tokio::spawn(async move {
                                let (repo, tag) = crate::docker::images::split_repo_tag(&reference);
                                let options = PushImageOptionsBuilder::default().tag(tag).build();
                                let mut stream =
                                    service.client().push_image(repo, Some(options), creds);
                                let mut error_out: Option<String> = None;
                                loop {
                                    let item = tokio::select! {
                                        biased;
                                        _ = &mut cancel_rx => {
                                            error_out = Some("Cancelled by user.".into());
                                            break;
                                        }
                                        item = stream.next() => item,
                                    };
                                    let Some(item) = item else { break; };
                                    match item {
                                        Ok(info) => {
                                            if let Some(err) = info.error_detail.as_ref()
                                                .and_then(|detail| detail.message.clone())
                                                .filter(|message| !message.trim().is_empty())
                                            {
                                                error_out = Some(err);
                                                break;
                                            }
                                            let layer = ImageLayerProgress {
                                                id: String::new(),
                                                status: info.status.unwrap_or_default(),
                                                current: info
                                                    .progress_detail
                                                    .as_ref()
                                                    .and_then(|d| d.current)
                                                    .map(|v| v.max(0) as u64),
                                                total: info
                                                    .progress_detail
                                                    .as_ref()
                                                    .and_then(|d| d.total)
                                                    .map(|v| v.max(0) as u64),
                                            };
                                            emit(&tx, Event::ImageLayerProgress {
                                                transfer_id: transfer_id.clone(),
                                                reference: reference.clone(),
                                                operation: "Push".into(),
                                                layer,
                                            });
                                        }
                                        Err(e) => {
                                            error_out = Some(e.to_string());
                                            break;
                                        }
                                    }
                                }
                                let _ = tx.send(Event::ImageTransferFinished {
                                        transfer_id,
                                        reference: reference.clone(),
                                        operation: "Push".into(),
                                        error: error_out.clone(),
                                    }).await;
                                if let Some(err) = error_out {
                                    emit_error(&tx, &format!("Push {reference}"), &err);
                                } else {
                                    emit(
                                        &tx,
                                        Event::OperationSucceeded {
                                            title: "Image pushed".into(),
                                            message: reference,
                                        },
                                    );
                                }
                            });
                            transfer = Some(ActiveTransfer {
                                cancel: cancel_tx,
                                task,
                            });
                        } else {
                            emit_error(&event_tx, "Push image", "Docker is not connected");
                        }
                    }
                    // --- Volumes ---
                    Command::ListVolumes => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match volumes::list_all(service.client()).await {
                                    Ok(list) => emit(&tx, Event::VolumeList(list)),
                                    Err(e) => emit_error(&tx, "List volumes", &e),
                                }
                            });
                        } else {
                            emit(&event_tx, Event::VolumeList(Vec::new()));
                        }
                    }
                    Command::CreateVolume(spec) => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match volumes::create(service.client(), &spec).await {
                                    Ok(vol) => {
                                        emit(
                                            &tx,
                                            Event::OperationSucceeded {
                                                title: "Volume created".into(),
                                                message: vol.name.clone(),
                                            },
                                        );
                                        emit(
                                            &tx,
                                            Event::ActivityEvent(ActivityEntry {
                                                timestamp: current_clock_hms(),
                                                kind: "volume".into(),
                                                action: "create".into(),
                                                target: vol.name,
                                                detail: vol.driver,
                                            }),
                                        );
                                        if let Ok(list) = volumes::list_all(service.client()).await
                                        {
                                            emit(&tx, Event::VolumeList(list));
                                        }
                                    }
                                    Err(e) => emit_error(&tx, "Create volume", &e),
                                }
                            });
                        }
                    }
                    Command::InspectVolume(name) => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match volumes::inspect(service.client(), &name).await {
                                    Ok(vol) => emit(&tx, Event::VolumeInspect(Box::new(vol))),
                                    Err(e) => emit_error(&tx, "Inspect volume", &e),
                                }
                            });
                        }
                    }
                    Command::RemoveVolume { name, force } => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match volumes::remove(service.client(), &name, force).await {
                                    Ok(()) => {
                                        emit(
                                            &tx,
                                            Event::OperationSucceeded {
                                                title: "Volume removed".into(),
                                                message: name,
                                            },
                                        );
                                        if let Ok(list) = volumes::list_all(service.client()).await
                                        {
                                            emit(&tx, Event::VolumeList(list));
                                        }
                                    }
                                    Err(e) => emit_error(&tx, "Remove volume", &e),
                                }
                            });
                        }
                    }
                    Command::PruneVolumes => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match volumes::prune(service.client()).await {
                                    Ok((count, reclaimed)) => {
                                        emit(
                                            &tx,
                                            Event::OperationSucceeded {
                                                title: "Volumes pruned".into(),
                                                message: format!(
                                                    "Removed {count} volume(s), reclaimed {}.",
                                                    crate::system::disk::format_bytes(reclaimed)
                                                ),
                                            },
                                        );
                                        if let Ok(list) = volumes::list_all(service.client()).await
                                        {
                                            emit(&tx, Event::VolumeList(list));
                                        }
                                    }
                                    Err(e) => emit_error(&tx, "Prune volumes", &e),
                                }
                            });
                        }
                    }
                    // --- Networks ---
                    Command::ListNetworks => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match networks::list_all(service.client()).await {
                                    Ok(list) => emit(&tx, Event::NetworkList(list)),
                                    Err(e) => emit_error(&tx, "List networks", &e),
                                }
                            });
                        } else {
                            emit(&event_tx, Event::NetworkList(Vec::new()));
                        }
                    }
                    Command::CreateNetwork(spec) => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match networks::create(service.client(), &spec).await {
                                    Ok(_id) => {
                                        emit(
                                            &tx,
                                            Event::OperationSucceeded {
                                                title: "Network created".into(),
                                                message: spec.name.clone(),
                                            },
                                        );
                                        emit(
                                            &tx,
                                            Event::ActivityEvent(ActivityEntry {
                                                timestamp: current_clock_hms(),
                                                kind: "network".into(),
                                                action: "create".into(),
                                                target: spec.name,
                                                detail: spec.driver,
                                            }),
                                        );
                                        if let Ok(list) = networks::list_all(service.client()).await
                                        {
                                            emit(&tx, Event::NetworkList(list));
                                        }
                                    }
                                    Err(e) => emit_error(&tx, "Create network", &e),
                                }
                            });
                        }
                    }
                    Command::InspectNetwork(id) => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match networks::inspect(service.client(), &id).await {
                                    Ok(net) => emit(&tx, Event::NetworkInspect(Box::new(net))),
                                    Err(e) => emit_error(&tx, "Inspect network", &e),
                                }
                            });
                        }
                    }
                    Command::RemoveNetwork(id) => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match networks::remove(service.client(), &id).await {
                                    Ok(()) => {
                                        emit(
                                            &tx,
                                            Event::OperationSucceeded {
                                                title: "Network removed".into(),
                                                message: id,
                                            },
                                        );
                                        if let Ok(list) = networks::list_all(service.client()).await
                                        {
                                            emit(&tx, Event::NetworkList(list));
                                        }
                                    }
                                    Err(e) => emit_error(&tx, "Remove network", &e),
                                }
                            });
                        }
                    }
                    Command::ConnectNetwork(network_id, container_id) => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match networks::connect(service.client(), &network_id, &container_id)
                                    .await
                                {
                                    Ok(()) => {
                                        emit(
                                            &tx,
                                            Event::OperationSucceeded {
                                                title: "Network connected".into(),
                                                message: format!(
                                                    "Connected '{container_id}' to network."
                                                ),
                                            },
                                        );
                                        if let Ok(net) =
                                            networks::inspect(service.client(), &network_id).await
                                        {
                                            emit(&tx, Event::NetworkInspect(Box::new(net)));
                                        }
                                    }
                                    Err(e) => emit_error(&tx, "Connect network", &e),
                                }
                            });
                        }
                    }
                    Command::DisconnectNetwork(network_id, container_id) => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match networks::disconnect(
                                    service.client(),
                                    &network_id,
                                    &container_id,
                                    false,
                                )
                                .await
                                {
                                    Ok(()) => {
                                        emit(
                                            &tx,
                                            Event::OperationSucceeded {
                                                title: "Network disconnected".into(),
                                                message: format!(
                                                    "Disconnected '{container_id}' from network."
                                                ),
                                            },
                                        );
                                        if let Ok(net) =
                                            networks::inspect(service.client(), &network_id).await
                                        {
                                            emit(&tx, Event::NetworkInspect(Box::new(net)));
                                        }
                                    }
                                    Err(e) => emit_error(&tx, "Disconnect network", &e),
                                }
                            });
                        }
                    }
                    Command::PruneNetworks => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match networks::prune(service.client()).await {
                                    Ok(count) => {
                                        emit(
                                            &tx,
                                            Event::OperationSucceeded {
                                                title: "Networks pruned".into(),
                                                message: format!("Removed {count} network(s)."),
                                            },
                                        );
                                        if let Ok(list) = networks::list_all(service.client()).await
                                        {
                                            emit(&tx, Event::NetworkList(list));
                                        }
                                    }
                                    Err(e) => emit_error(&tx, "Prune networks", &e),
                                }
                            });
                        }
                    }
                    // --- Compose ---
                    Command::DetectCompose => {
                        let detected = compose::detect_compose().await;
                        compose_env = detected.clone();
                        emit(&event_tx, Event::ComposeEnvDetected(detected));
                    }
                    Command::ListComposeProjects => {
                        let env_clone = compose_env.clone();
                        let svc = docker.clone();
                        let tx = event_tx.clone();
                        tokio::spawn(async move {
                            let env = if env_clone.available {
                                env_clone
                            } else {
                                let d = compose::detect_compose().await;
                                emit(&tx, Event::ComposeEnvDetected(d.clone()));
                                d
                            };
                            let list = match svc {
                                Some(s) => containers::list_all(s.client()).await.unwrap_or_default(),
                                None => Vec::new(),
                            };
                            let projects = compose::list_projects(&env, &list).await;
                            emit(&tx, Event::ComposeProjectList(projects));
                        });
                    }
                    Command::RunComposeAction {
                        project,
                        file,
                        action,
                    } => {
                        let env_clone = compose_env.clone();
                        let svc = docker.clone();
                        let tx = event_tx.clone();
                        tokio::spawn(async move {
                            let env = if env_clone.available {
                                env_clone
                            } else {
                                let d = compose::detect_compose().await;
                                emit(&tx, Event::ComposeEnvDetected(d.clone()));
                                d
                            };
                            match compose::run_compose_action(
                                &env,
                                project.as_deref(),
                                file.as_deref(),
                                action,
                            )
                            .await
                            {
                                Ok(output) => {
                                    emit(
                                        &tx,
                                        Event::ComposeActionOutput {
                                            action: action.label().into(),
                                            output,
                                            is_error: false,
                                        },
                                    );
                                    if let Some(s) = svc {
                                        let list =
                                            containers::list_all(s.client()).await.unwrap_or_default();
                                        emit(&tx, Event::ContainerList(list.clone()));
                                        let projects = compose::list_projects(&env, &list).await;
                                        emit(&tx, Event::ComposeProjectList(projects));
                                    }
                                }
                                Err(err) => {
                                    emit(
                                        &tx,
                                        Event::ComposeActionOutput {
                                            action: action.label().into(),
                                            output: err.clone(),
                                            is_error: true,
                                        },
                                    );
                                    emit_error(&tx, "Docker Compose", &err);
                                }
                            }
                        });
                    }
                    // --- Cloud Hub search via Docker Engine API ---
                    Command::SearchDockerHub(term) => {
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            tokio::spawn(async move {
                                match crate::cloud::docker_hub::search_hub(
                                    service.client(),
                                    &term,
                                    25,
                                )
                                .await
                                {
                                    Ok(items) => {
                                        let results: Vec<RegistrySearchResult> = items
                                            .into_iter()
                                            .map(RegistrySearchResult::from)
                                            .collect();
                                        emit(&tx, Event::CloudSearchResults(results));
                                    }
                                    Err(e) => {
                                        emit(&tx, Event::CloudSearchResults(Vec::new()));
                                        emit_error(&tx, "Docker Hub search", &e);
                                    }
                                }
                            });
                        } else {
                            emit(&event_tx, Event::CloudSearchResults(Vec::new()));
                            emit_error(&event_tx, "Docker Hub search", "Docker is not connected");
                        }
                    }
                    // --- Native OS Pickers ---
                    Command::PickComposeFile => {
                        let tx = event_tx.clone();
                        tokio::task::spawn_blocking(move || {
                            if let Some(path) = crate::system::dialogs::pick_compose_file() {
                                emit(&tx, Event::ComposeFilePicked(path));
                            }
                        });
                    }
                    Command::PickEnvFile => {
                        let tx = event_tx.clone();
                        tokio::task::spawn_blocking(move || {
                            if let Some(path) = crate::system::dialogs::pick_env_file()
                                && let Ok(content) = std::fs::read_to_string(&path)
                            {
                                let pairs = crate::system::dialogs::parse_dotenv(&content);
                                emit(&tx, Event::EnvFileImported(pairs));
                            }
                        });
                    }
                    Command::PickMountFolder => {
                        let tx = event_tx.clone();
                        tokio::task::spawn_blocking(move || {
                            if let Some(path) = crate::system::dialogs::pick_folder() {
                                emit(
                                    &tx,
                                    Event::MountFolderPicked(path.display().to_string()),
                                );
                            }
                        });
                    }
                    // --- Oxen AI ---
                    Command::DetectOllama(endpoint) => {
                        let tx = event_tx.clone();
                        tokio::spawn(async move {
                            let res = crate::ai::providers::detect_ollama_models(&endpoint).await;
                            emit(&tx, Event::OllamaModelsDetected(res));
                        });
                    }
                    Command::TestAiConnection(profile) => {
                        let tx = event_tx.clone();
                        tokio::spawn(async move {
                            let key = if profile.kind.requires_api_key() {
                                profile.read_api_key().ok()
                            } else {
                                None
                            };
                            let res = crate::ai::providers::test_connection(&profile, key.as_deref())
                                .await;
                            emit(&tx, Event::AiConnectionResult(res));
                        });
                    }
                    Command::CancelAiPrompt => {
                        if let Some(task) = ai_task.take() {
                            stop_ai_prompt_task(task, &event_tx, true).await;
                        }
                    }
                    Command::SendAiPrompt {
                        profile,
                        prompt,
                        docker_context,
                    } => {
                        if let Some(task) = ai_task.take() {
                            stop_ai_prompt_task(task, &event_tx, false).await;
                        }
                        let tx = event_tx.clone();
                        ai_task = Some(tokio::spawn(async move {
                            let key = if profile.kind.requires_api_key() {
                                match profile.read_api_key() {
                                    Ok(k) => Some(k),
                                    Err(e) => return Err(e),
                                }
                            } else {
                                None
                            };
                            let chunk_tx = tx.clone();
                            crate::ai::providers::send_chat_streaming(
                                &profile,
                                key.as_deref(),
                                &prompt,
                                docker_context.as_deref(),
                                |chunk| {
                                    emit(&chunk_tx, Event::AiChatChunk(chunk));
                                },
                            )
                            .await
                        }));
                    }
                }
            }
            if let Some(task) = ai_task.take() {
                stop_ai_prompt_task(task, &event_tx, false).await;
            }
        });
    }
}

fn spawn_refresh_inventories(service: DockerService, tx: mpsc::Sender<Event>) {
    tokio::spawn(async move {
        let client = service.client();
        let (c, i, v, n) = tokio::join!(
            containers::list_all(client),
            images::list_all(client),
            volumes::list_all(client),
            networks::list_all(client),
        );
        if let Ok(list) = c {
            emit(&tx, Event::ContainerList(list));
        }
        if let Ok(list) = i {
            emit(&tx, Event::ImageList(list));
        }
        if let Ok(list) = v {
            emit(&tx, Event::VolumeList(list));
        }
        if let Ok(list) = n {
            emit(&tx, Event::NetworkList(list));
        }
    });
}

fn spawn_docker_events_stream(
    service: DockerService,
    tx: mpsc::Sender<Event>,
    command_tx: mpsc::Sender<Command>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut stream = service.client().events(None);
        let mut last_refresh = std::time::Instant::now() - std::time::Duration::from_secs(5);
        while let Some(item) = stream.next().await {
            match item {
                Ok(evt) => {
                    let kind = evt
                        .typ
                        .map(|t| t.as_ref().to_string())
                        .unwrap_or_else(|| "engine".into());
                    let action = evt.action.unwrap_or_default();
                    let container_id = evt.actor.as_ref().and_then(|actor| actor.id.clone());
                    if kind == "container"
                        && matches!(action.as_str(), "stop" | "die" | "destroy")
                        && let Some(container_id) = container_id
                        && command_tx
                            .send(Command::ContainerLogContainerStopped(container_id))
                            .await
                            .is_err()
                    {
                        break;
                    }
                    let target = evt
                        .actor
                        .as_ref()
                        .and_then(|a| {
                            a.attributes
                                .as_ref()
                                .and_then(|m| m.get("name").cloned())
                                .or_else(|| a.id.clone().map(|id| id.chars().take(12).collect()))
                        })
                        .unwrap_or_default();
                    let detail = evt
                        .actor
                        .as_ref()
                        .and_then(|a| a.attributes.as_ref().and_then(|m| m.get("image").cloned()))
                        .unwrap_or_default();
                    if !action.is_empty() && action != "exec_create" && action != "exec_start" {
                        emit(
                            &tx,
                            Event::ActivityEvent(ActivityEntry {
                                timestamp: current_clock_hms(),
                                kind: kind.clone(),
                                action,
                                target,
                                detail,
                            }),
                        );
                        if last_refresh.elapsed() >= std::time::Duration::from_millis(500) {
                            last_refresh = std::time::Instant::now();
                            let client = service.client();
                            match kind.as_str() {
                                "container" => {
                                    if let Ok(list) = containers::list_all(client).await {
                                        emit(&tx, Event::ContainerList(list));
                                    }
                                }
                                "image" => {
                                    if let Ok(list) = images::list_all(client).await {
                                        emit(&tx, Event::ImageList(list));
                                    }
                                }
                                "volume" => {
                                    if let Ok(list) = volumes::list_all(client).await {
                                        emit(&tx, Event::VolumeList(list));
                                    }
                                }
                                "network" => {
                                    if let Ok(list) = networks::list_all(client).await {
                                        emit(&tx, Event::NetworkList(list));
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                Err(_) => break,
            }
        }
    })
}

fn run_container_op<F, Fut>(
    docker: Option<DockerService>,
    tx: mpsc::Sender<Event>,
    id: String,
    context: &'static str,
    event_action: &'static str,
    op: F,
) where
    F: FnOnce(bollard::Docker, String) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Result<(), String>> + Send,
{
    if let Some(service) = docker {
        let client = service.client().clone();
        tokio::spawn(async move {
            match op(client.clone(), id.clone()).await {
                Ok(()) => {
                    let short = &id[..id.len().min(12)];
                    match event_action {
                        "start" => emit(&tx, Event::ContainerStarted(id.clone())),
                        "stop" => emit(&tx, Event::ContainerStopped(id.clone())),
                        _ => emit(
                            &tx,
                            Event::OperationSucceeded {
                                title: context.into(),
                                message: format!("Container {short}"),
                            },
                        ),
                    }
                    if let Ok(list) = containers::list_all(&client).await {
                        emit(&tx, Event::ContainerList(list));
                    }
                }
                Err(e) => emit_error(&tx, context, &e),
            }
        });
    } else {
        emit_error(&tx, context, "Docker is not connected");
    }
}

fn find_daemon_executable() -> std::path::PathBuf {
    if let Ok(current) = std::env::current_exe()
        && let Some(parent) = current.parent()
    {
        #[cfg(windows)]
        let candidate = parent.join("oxendockd.exe");
        #[cfg(not(windows))]
        let candidate = parent.join("oxendockd");
        if candidate.is_file() {
            return candidate;
        }
    }
    #[cfg(windows)]
    {
        std::path::PathBuf::from("oxendockd.exe")
    }
    #[cfg(not(windows))]
    {
        std::path::PathBuf::from("oxendockd")
    }
}

fn start_docker_desktop(tx: &mpsc::Sender<Event>) {
    #[cfg(windows)]
    {
        let candidates = [
            std::env::var_os("ProgramFiles").map(|root| {
                std::path::PathBuf::from(root).join(r"Docker\Docker\Docker Desktop.exe")
            }),
            std::env::var_os("ProgramFiles").map(|root| {
                std::path::PathBuf::from(root).join(r"Docker\Docker\frontend\Docker Desktop.exe")
            }),
            std::env::var_os("LOCALAPPDATA")
                .map(|root| std::path::PathBuf::from(root).join(r"Docker\Docker Desktop.exe")),
            Some(std::path::PathBuf::from(
                r"C:\Program Files\Docker\Docker\Docker Desktop.exe",
            )),
        ];
        if let Some(executable) = candidates.into_iter().flatten().find(|p| p.is_file()) {
            match std::process::Command::new(executable).spawn() {
                Ok(_) => emit(
                    tx,
                    Event::OperationSucceeded {
                        title: "Docker Desktop starting".into(),
                        message: "Launched Docker Desktop. OxenDock will reconnect automatically."
                            .into(),
                    },
                ),
                Err(e) => emit_error(tx, "Start Docker Desktop", &e.to_string()),
            }
        } else {
            emit_error(
                tx,
                "Start Docker Desktop",
                "Docker Desktop executable was not found. Use 'Install / Repair' or start Docker manually.",
            );
        }
    }
    #[cfg(not(windows))]
    {
        emit_error(
            tx,
            "Start Docker Desktop",
            "Automatic Docker Desktop launch is available on Windows. Start the Docker service with systemctl or your engine manager.",
        );
    }
}

fn install_docker_desktop(tx: &mpsc::Sender<Event>) {
    #[cfg(windows)]
    {
        match std::process::Command::new("winget")
            .args([
                "install",
                "--exact",
                "--id",
                "Docker.DockerDesktop",
                "--accept-package-agreements",
                "--accept-source-agreements",
            ])
            .spawn()
        {
            Ok(_) => emit(
                tx,
                Event::OperationSucceeded {
                    title: "Docker Desktop installer started".into(),
                    message:
                        "Complete the Winget installer, launch Docker Desktop, then click Retry."
                            .into(),
                },
            ),
            Err(e) => emit_error(tx, "Install Docker Desktop", &e.to_string()),
        }
    }
    #[cfg(not(windows))]
    {
        emit_error(
            tx,
            "Install Docker Desktop",
            "Docker Desktop Winget installation is only available on Windows.",
        );
    }
}

impl Default for Runtime {
    fn default() -> Self {
        panic!("Runtime::default is not supported; use Runtime::new()")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn cancelling_active_ai_task_emits_one_cancelled_result() {
        let (event_tx, mut event_rx) = mpsc::channel(2);
        let task = tokio::spawn(std::future::pending::<
            Result<crate::ai::providers::AiReply, String>,
        >());

        stop_ai_prompt_task(task, &event_tx, true).await;

        assert!(matches!(
            event_rx.try_recv(),
            Ok(Event::AiChatResult(Err(message))) if message == "Cancelled by user."
        ));
        assert!(event_rx.try_recv().is_err());
    }

    #[tokio::test]
    async fn finishing_ai_task_before_cancel_does_not_emit_a_false_cancellation() {
        let (event_tx, mut event_rx) = mpsc::channel(2);
        let task = tokio::spawn(async {
            Err::<crate::ai::providers::AiReply, _>("request already completed".into())
        });
        while !task.is_finished() {
            tokio::task::yield_now().await;
        }

        stop_ai_prompt_task(task, &event_tx, true).await;

        assert!(matches!(
            event_rx.try_recv(),
            Ok(Event::AiChatResult(Err(message))) if message == "request already completed"
        ));
        assert!(event_rx.try_recv().is_err());
    }

    #[tokio::test]
    async fn completed_ai_task_is_reaped_before_waiting_for_commands() {
        let (command_tx, mut command_rx) = mpsc::channel(1);
        let (event_tx, mut event_rx) = mpsc::channel(1);
        let task = tokio::spawn(async {
            Err::<crate::ai::providers::AiReply, _>("request completed".into())
        });
        while !task.is_finished() {
            tokio::task::yield_now().await;
        }
        let mut ai_task = Some(task);
        command_tx.send(Command::Shutdown).await.unwrap();

        let command = next_command_or_reap_ai(&mut command_rx, &mut ai_task, &event_tx).await;

        assert!(matches!(command, Some(Command::Shutdown)));
        assert!(ai_task.is_none());
        assert!(matches!(
            event_rx.try_recv(),
            Ok(Event::AiChatResult(Err(message))) if message == "request completed"
        ));
    }

    #[tokio::test]
    async fn log_recovery_waits_for_the_shared_connection_generation() {
        let (connection_tx, mut connection_rx) = watch::channel(EngineConnectionSnapshot {
            generation: 4,
            service: None,
            shutting_down: false,
        });
        let (command_tx, mut command_rx) = mpsc::channel(1);
        let waiter = tokio::spawn(async move {
            wait_for_engine_replacement(&mut connection_rx, &command_tx, 4).await
        });

        assert!(matches!(
            command_rx.recv().await,
            Some(Command::ReconnectDocker)
        ));
        connection_tx.send_replace(EngineConnectionSnapshot {
            generation: 5,
            service: None,
            shutting_down: false,
        });
        assert!(matches!(waiter.await.unwrap(), Some(None)));
    }

    #[tokio::test]
    async fn shutdown_cancels_a_waiting_log_recovery() {
        let (connection_tx, mut connection_rx) = watch::channel(EngineConnectionSnapshot {
            generation: 7,
            service: None,
            shutting_down: false,
        });
        let (command_tx, mut command_rx) = mpsc::channel(1);
        let waiter = tokio::spawn(async move {
            wait_for_engine_replacement(&mut connection_rx, &command_tx, 7).await
        });

        assert!(matches!(
            command_rx.recv().await,
            Some(Command::ReconnectDocker)
        ));
        connection_tx.send_replace(EngineConnectionSnapshot {
            generation: 8,
            service: None,
            shutting_down: true,
        });
        assert!(waiter.await.unwrap().is_none());
    }

    #[tokio::test]
    async fn stopping_streams_waits_for_every_worker_to_terminate() {
        let mut streams = HashMap::new();
        for index in 0..3 {
            let task = tokio::spawn(std::future::pending::<()>());
            streams.insert(
                format!("container-{index}"),
                LogStreamTask {
                    subscription_id: index,
                    task,
                },
            );
        }

        stop_log_streams(&mut streams).await;

        assert!(streams.is_empty());
    }

    #[tokio::test]
    async fn simultaneous_recovery_requests_are_serialized_by_the_actor_channel() {
        let (command_tx, mut command_rx) = mpsc::channel(8);
        let mut requests = Vec::new();
        for _ in 0..8 {
            let tx = command_tx.clone();
            requests.push(tokio::spawn(async move {
                tx.send(Command::ReconnectDocker).await.unwrap();
            }));
        }
        for request in requests {
            request.await.unwrap();
        }

        let commands: Vec<_> = std::iter::from_fn(|| command_rx.try_recv().ok()).collect();
        assert_eq!(commands.len(), 8);
        assert!(
            commands
                .iter()
                .all(|cmd| matches!(cmd, Command::ReconnectDocker))
        );
    }

    #[tokio::test]
    async fn concurrent_stream_waiters_observe_the_same_connection_transition() {
        let (connection_tx, connection_rx) = watch::channel(EngineConnectionSnapshot {
            generation: 10,
            service: None,
            shutting_down: false,
        });
        let (command_tx, mut command_rx) = mpsc::channel(4);
        let mut waiters = Vec::new();
        for _ in 0..4 {
            let mut receiver = connection_rx.clone();
            let command_tx = command_tx.clone();
            waiters.push(tokio::spawn(async move {
                wait_for_engine_replacement(&mut receiver, &command_tx, 10).await
            }));
        }
        for _ in 0..4 {
            assert!(matches!(
                command_rx.recv().await,
                Some(Command::ReconnectDocker)
            ));
        }
        connection_tx.send_replace(EngineConnectionSnapshot {
            generation: 11,
            service: None,
            shutting_down: false,
        });
        for waiter in waiters {
            assert!(matches!(waiter.await.unwrap(), Some(None)));
        }
    }

    #[test]
    fn stale_log_batches_are_not_published_after_engine_generation_changes() {
        let (event_tx, mut event_rx) = mpsc::channel(4);
        let (_connection_tx, connection_rx) = watch::channel(EngineConnectionSnapshot {
            generation: 12,
            service: None,
            shutting_down: false,
        });
        let entry = LogEntry {
            stream: crate::docker::logs::LogStream::StdOut,
            timestamp: None,
            message: "line".into(),
        };

        emit_log_batch_if_current(
            &event_tx,
            &connection_rx,
            "container-id",
            2,
            11,
            vec![entry.clone()],
        );
        assert!(event_rx.try_recv().is_err());
        emit_log_batch_if_current(
            &event_tx,
            &connection_rx,
            "container-id",
            2,
            12,
            vec![entry],
        );
        assert!(matches!(
            event_rx.try_recv(),
            Ok(Event::ContainerLogBatch {
                container_id,
                subscription_id: 2,
                engine_generation: 12,
                ..
            }) if container_id == "container-id"
        ));
    }

    #[test]
    fn removed_or_invalid_container_errors_stop_log_recovery() {
        assert!(is_missing_container_error("No such container: invalid-id"));
        assert!(is_missing_container_error("container not found"));
        assert!(!is_missing_container_error("connection reset by peer"));
        assert!(is_log_stream_container_running(Some(
            bollard::models::ContainerStateStatusEnum::RUNNING
        )));
        assert!(!is_log_stream_container_running(Some(
            bollard::models::ContainerStateStatusEnum::EXITED
        )));
        assert!(!is_log_stream_container_running(None));
    }

    #[test]
    fn reconnect_backoff_is_bounded_and_resets_after_success() {
        let start = Instant::now();
        let mut backoff = ReconnectBackoff {
            failures: 0,
            next_allowed: start,
        };
        let delays = [2, 4, 8, 16, 30, 30];
        let mut now = start;

        for delay in delays {
            assert!(backoff.can_start(now));
            backoff.failed(now);
            assert!(!backoff.can_start(now + Duration::from_secs(delay - 1)));
            now += Duration::from_secs(delay);
            assert!(backoff.can_start(now));
        }

        backoff.succeeded(now);
        assert_eq!(backoff.failures, 0);
        assert!(backoff.can_start(now));
    }
}
