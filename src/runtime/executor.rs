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
use crate::docker::logs::LogEntry;
use crate::docker::{DockerService, compose, containers, exec, images, networks, volumes};
use crate::runtime::events::{Command, Event};
use crate::state::app_state::{ActivityEntry, EngineStatus, current_clock_hms};
use crate::state::settings::Settings;
use crate::system::SystemMonitor;
use bollard::query_parameters::{
    CreateImageOptionsBuilder, LogsOptionsBuilder, PushImageOptionsBuilder,
};
use futures_util::StreamExt;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tokio::task::{AbortHandle, JoinHandle};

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

fn format_reclaimed(bytes: i64) -> String {
    crate::system::disk::format_bytes(bytes.max(0) as u64)
}

/// Active exec session handle held by the command loop.
struct ActiveExec {
    exec_id: String,
    stdin_tx: mpsc::Sender<Vec<u8>>,
    abort: AbortHandle,
}

/// The application background runtime.
pub struct Runtime {
    inner: tokio::runtime::Runtime,
    command_tx: mpsc::Sender<Command>,
    #[allow(dead_code)]
    event_tx: mpsc::Sender<Event>,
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

        let rt = Self {
            inner,
            command_tx,
            event_tx: event_tx.clone(),
        };

        rt.spawn_command_loop(command_rx, event_tx);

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
        let _ = self.command_tx.try_send(Command::Shutdown);
        drop(self.inner);
    }

    fn spawn_command_loop(
        &self,
        mut command_rx: mpsc::Receiver<Command>,
        event_tx: mpsc::Sender<Event>,
    ) {
        self.inner.spawn(async move {
            let mut docker: Option<DockerService> = None;
            let mut daemon_os_type = String::from("linux");
            let mut compose_env = compose::ComposeEnvironment::default();
            let mut log_abort: Option<AbortHandle> = None;
            let mut transfer_cancel: Option<tokio::sync::oneshot::Sender<()>> = None;
            let mut events_abort: Option<AbortHandle> = None;
            let mut ai_task: Option<JoinHandle<Result<crate::ai::providers::AiReply, String>>> =
                None;
            let mut active_exec: Option<ActiveExec> = None;
            let monitor = Arc::new(Mutex::new(SystemMonitor::new()));

            loop {
                let Some(cmd) =
                    next_command_or_reap_ai(&mut command_rx, &mut ai_task, &event_tx).await
                else {
                    break;
                };
                match cmd {
                    Command::Shutdown => {
                        if let Some(h) = log_abort.take() {
                            h.abort();
                        }
                        if let Some(cancel) = transfer_cancel.take() {
                            let _ = cancel.send(());
                        }
                        if let Some(h) = events_abort.take() {
                            h.abort();
                        }
                        if let Some(task) = ai_task.take() {
                            stop_ai_prompt_task(task, &event_tx, false).await;
                        }
                        if let Some(ex) = active_exec.take() {
                            ex.abort.abort();
                        }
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
                    Command::ConnectDocker => {
                        emit(&event_tx, Event::EngineConnectionChanged(EngineStatus::Connecting));
                        let custom_ep = Settings::load().docker_endpoint;
                        let ep_opt = (!custom_ep.trim().is_empty()).then_some(custom_ep.as_str());
                        match DockerService::connect_with_health_endpoint(ep_opt).await {
                            Ok(service) => {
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
                                if let Some(h) = events_abort.take() {
                                    h.abort();
                                }
                                events_abort =
                                    Some(spawn_docker_events_stream(service.clone(), event_tx.clone()));

                                // Refresh inventories cleanly on connection.
                                spawn_refresh_inventories(service.clone(), event_tx.clone());
                                docker = Some(service);
                            }
                            Err(err) => {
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
                    Command::StopLogStream => {
                        if let Some(h) = log_abort.take() {
                            h.abort();
                        }
                        emit(&event_tx, Event::ContainerLogStreamState(false));
                    }
                    Command::StreamLogs(id) => {
                        if let Some(h) = log_abort.take() {
                            h.abort();
                        }
                        if let Some(service) = docker.clone() {
                            let tx = event_tx.clone();
                            emit(&tx, Event::ContainerLogStreamState(true));
                            let handle = tokio::spawn(async move {
                                let options = LogsOptionsBuilder::default()
                                    .stdout(true)
                                    .stderr(true)
                                    .timestamps(true)
                                    .follow(true)
                                    .tail("300")
                                    .build();
                                let mut stream = service.client().logs(&id, Some(options));
                                let mut batch = Vec::with_capacity(32);
                                let mut flush_tick =
                                    tokio::time::interval(std::time::Duration::from_millis(120));
                                loop {
                                    tokio::select! {
                                        maybe = stream.next() => {
                                            match maybe {
                                                Some(Ok(output)) => {
                                                    batch.extend(LogEntry::from_output(output));
                                                    if batch.len() >= 64 {
                                                        emit(&tx, Event::ContainerLogBatch(std::mem::take(&mut batch)));
                                                    }
                                                }
                                                Some(Err(e)) => {
                                                    emit_error(&tx, "Container log stream", &e.to_string());
                                                    break;
                                                }
                                                None => break,
                                            }
                                        }
                                        _ = flush_tick.tick() => {
                                            if !batch.is_empty() {
                                                emit(&tx, Event::ContainerLogBatch(std::mem::take(&mut batch)));
                                            }
                                        }
                                    }
                                }
                                if !batch.is_empty() {
                                    emit(&tx, Event::ContainerLogBatch(batch));
                                }
                                emit(&tx, Event::ContainerLogStreamState(false));
                            });
                            log_abort = Some(handle.abort_handle());
                        } else {
                            emit_error(&event_tx, "Stream logs", "Docker is not connected");
                        }
                    }
                    // --- Interactive Terminal / Exec ---
                    Command::StopExecSession => {
                        if let Some(ex) = active_exec.take() {
                            ex.abort.abort();
                        }
                    }
                    Command::StartExecSession {
                        container_id,
                        shell,
                        cols,
                        rows,
                    } => {
                        if let Some(ex) = active_exec.take() {
                            ex.abort.abort();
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
                                    let handle = tokio::spawn(async move {
                                        while let Some(chunk) = output.next().await {
                                            match chunk {
                                                Ok(bollard::container::LogOutput::StdOut { message })
                                                | Ok(bollard::container::LogOutput::StdErr { message })
                                                | Ok(bollard::container::LogOutput::Console { message }) => {
                                                    let text = String::from_utf8_lossy(&message);
                                                    let cleaned = exec::strip_ansi_codes(&text);
                                                    if !cleaned.is_empty() {
                                                        emit(&tx, Event::ExecOutput(cleaned));
                                                    }
                                                }
                                                Ok(_) => {}
                                                Err(e) => {
                                                    emit(
                                                        &tx,
                                                        Event::ExecExited {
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
                                                exit_code: code,
                                                error: None,
                                            },
                                        );
                                    });
                                    active_exec = Some(ActiveExec {
                                        exec_id,
                                        stdin_tx,
                                        abort: handle.abort_handle(),
                                    });
                                }
                                Err(e) => {
                                    emit(
                                        &event_tx,
                                        Event::ExecExited {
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
                        if let Some(ex) = &active_exec
                            && let Some(service) = docker.clone()
                        {
                            let exec_id = ex.exec_id.clone();
                            tokio::spawn(async move {
                                let _ = exec::resize_exec_session(
                                    service.client(),
                                    &exec_id,
                                    cols,
                                    rows,
                                )
                                .await;
                            });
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
                        if let Some(cancel) = transfer_cancel.take() {
                            let _ = cancel.send(());
                        }
                    }
                    Command::PullImage {
                        repository,
                        tag,
                        registry_id,
                    } => {
                        if let Some(cancel) = transfer_cancel.take() {
                            let _ = cancel.send(());
                        }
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
                            tokio::spawn(async move {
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
                            transfer_cancel = Some(cancel_tx);
                        } else {
                            emit_error(&event_tx, "Pull image", "Docker is not connected");
                        }
                    }
                    Command::PushImage {
                        reference,
                        registry_id,
                    } => {
                        if let Some(cancel) = transfer_cancel.take() {
                            let _ = cancel.send(());
                        }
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
                            tokio::spawn(async move {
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
                            transfer_cancel = Some(cancel_tx);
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

fn spawn_docker_events_stream(service: DockerService, tx: mpsc::Sender<Event>) -> AbortHandle {
    let handle = tokio::spawn(async move {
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
    });
    handle.abort_handle()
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
}
