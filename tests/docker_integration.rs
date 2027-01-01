// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Real Docker Engine integration tests.
//!
//! Tests run against a real Docker Engine when available and skip explicitly
//! with a printed reason when Docker Engine (or Linux-container mode for Linux
//! image tests) is unavailable in the host environment.
//!
//! Set `OXENDOCK_REQUIRE_LIVE_DOCKER=1` to make an unavailable daemon fail the
//! live integration tests instead of taking the default offline-friendly skip.

use futures_util::StreamExt;
use oxendock::docker::containers::CreateContainerSpec;
use oxendock::docker::networks::CreateNetworkSpec;
use oxendock::docker::volumes::CreateVolumeSpec;
use oxendock::docker::{
    DockerService, EngineKind, Transport, compose, containers, exec, images, networks, volumes,
};
use uuid::Uuid;

async fn live_engine_or_skip(test_name: &str) -> Option<DockerService> {
    match DockerService::connect_with_health().await {
        Ok(service) => Some(service),
        Err(error) if std::env::var_os("OXENDOCK_REQUIRE_LIVE_DOCKER").is_some() => {
            panic!("{test_name} requires a live Docker Engine: {error}");
        }
        Err(error) => {
            eprintln!(
                "SKIPPED live Docker integration ({test_name}): set OXENDOCK_REQUIRE_LIVE_DOCKER=1 to require the daemon; current connection failed: {error}"
            );
            None
        }
    }
}

#[test]
fn default_connection_targets_platform_transport() {
    let config = oxendock::docker::ConnectionConfig::default();
    assert_eq!(config.kind, EngineKind::Docker);
    #[cfg(windows)]
    assert!(matches!(config.transport, Transport::NamedPipe(_)));
    #[cfg(unix)]
    assert!(matches!(config.transport, Transport::UnixSocket(_)));
}

#[tokio::test]
#[ignore = "requires a live Docker Engine; run with --ignored --nocapture"]
async fn real_docker_daemon_probe_and_inventory() {
    let Some(service) = live_engine_or_skip("daemon probe and inventory listing").await else {
        return;
    };

    let ping = service.health_check().await.expect("ping should succeed");
    assert!(!ping.is_empty());

    let meta = service
        .fetch_metadata()
        .await
        .expect("engine metadata should succeed");
    assert!(!meta.version.is_empty());
    assert!(!meta.api_version.is_empty());

    let df = service
        .fetch_storage_summary()
        .await
        .expect("docker /system/df should succeed");
    assert!(df.available);

    let _containers = containers::list_all(service.client())
        .await
        .expect("list containers");
    let _images = images::list_all(service.client())
        .await
        .expect("list images");
    let _volumes = volumes::list_all(service.client())
        .await
        .expect("list volumes");
    let _networks = networks::list_all(service.client())
        .await
        .expect("list networks");
}

#[tokio::test]
#[ignore = "creates uniquely named disposable resources on a live Docker Engine"]
async fn real_docker_full_lifecycle_volume_network_exec() {
    let Some(service) =
        live_engine_or_skip("container, volume, network, logs, stats, and exec lifecycle").await
    else {
        return;
    };

    let meta = service
        .fetch_metadata()
        .await
        .expect("fetch Docker Engine metadata");
    let client = service.client();
    let suffix = Uuid::new_v4().simple().to_string();
    let short = &suffix[..8];
    let vol_name = format!("oxendock-it-vol-{short}");
    let net_name = format!("oxendock-it-net-{short}");
    let ctr_name = format!("oxendock-it-ctr-{short}");
    let ctr_renamed = format!("oxendock-it-ctr-ren-{short}");

    let mut created_ctr_id: Option<String> = None;
    let mut created_net_id: Option<String> = None;

    let outcome: Result<(), String> = async {
        // Volume create + inspect works on both Linux and Windows Docker Engines.
        let vol = volumes::create(
            client,
            &CreateVolumeSpec {
                name: vol_name.clone(),
                driver: "local".into(),
                ..Default::default()
            },
        )
        .await
        .map_err(|error| format!("create volume: {error}"))?;
        if vol.name != vol_name {
            return Err("volume name mismatch".into());
        }
        let vol_insp = volumes::inspect(client, &vol_name)
            .await
            .map_err(|error| format!("inspect volume: {error}"))?;
        if vol_insp.name != vol_name {
            return Err("volume inspect name mismatch".into());
        }

        // On Windows-container-only runners, Linux images and bridge networks
        // are unsupported. The volume is still cleaned up below.
        if meta.os_type.eq_ignore_ascii_case("windows") {
            eprintln!(
                "SKIPPED Linux-container lifecycle operations: Engine is in Windows-container mode; volume lifecycle was verified."
            );
            return Ok(());
        }

        // Ensure tiny test image exists (pull only if missing).
        let test_image = "alpine:latest";
        if images::inspect(client, test_image).await.is_err() {
            let opts = bollard::query_parameters::CreateImageOptionsBuilder::default()
                .from_image("alpine")
                .tag("latest")
                .build();
            let mut pull = client.create_image(Some(opts), None, None);
            while let Some(item) = pull.next().await {
                match item {
                    Ok(info) => {
                        if let Some(error) = images::pull_stream_error(&info) {
                            return Err(format!("failed to pull {test_image}: {error}"));
                        }
                    }
                    Err(error) => {
                        return Err(format!("failed to pull {test_image}: {error}"));
                    }
                }
            }
        }
        let img_inspect = images::inspect(client, test_image)
            .await
            .map_err(|e| format!("inspect alpine image: {e}"))?;
        if img_inspect.id.is_none() {
            return Err("alpine image inspect returned no id".into());
        }
        let history = images::history(client, test_image)
            .await
            .map_err(|e| format!("image history: {e}"))?;
        if history.is_empty() {
            return Err("alpine image history was empty".into());
        }

        // Network create + inspect
        let net_id = networks::create(
            client,
            &CreateNetworkSpec {
                name: net_name.clone(),
                driver: "bridge".into(),
                attachable: true,
                ..Default::default()
            },
        )
        .await
        .map_err(|e| format!("create network: {e}"))?;
        created_net_id = Some(net_id.clone());
        let net_insp = networks::inspect(client, &net_id)
            .await
            .map_err(|e| format!("inspect network: {e}"))?;
        if net_insp.name.as_deref() != Some(net_name.as_str()) {
            return Err("network name mismatch".into());
        }

        // Container create + start
        let ctr_id = containers::create(
            client,
            &CreateContainerSpec {
                name: ctr_name.clone(),
                image: test_image.into(),
                command: r#"sh -c "echo oxendock-log-test && sleep 30""#.into(),
                mounts: vec![format!("{vol_name}:/data")],
                auto_start: true,
                ..Default::default()
            },
        )
        .await
        .map_err(|e| format!("create and start container: {e}"))?;
        created_ctr_id = Some(ctr_id.clone());

        // Inspect
        let insp = containers::inspect(client, &ctr_id)
            .await
            .map_err(|e| format!("inspect container: {e}"))?;
        if insp.id.as_deref() != Some(ctr_id.as_str()) {
            return Err("container inspect ID mismatch".into());
        }

        // Attach & detach custom network
        networks::connect(client, &net_id, &ctr_id)
            .await
            .map_err(|e| format!("connect container to network: {e}"))?;
        networks::disconnect(client, &net_id, &ctr_id, false)
            .await
            .map_err(|e| format!("disconnect container from network: {e}"))?;

        // Stats snapshot
        let stats = containers::stats_once(client, &ctr_id)
            .await
            .map_err(|e| format!("fetch container stats: {e}"))?;
        if stats.container_id != ctr_id {
            return Err("stats container_id mismatch".into());
        }

        // Fetch logs (wait briefly via stream until marker arrives or timeout)
        let log_opts = bollard::query_parameters::LogsOptionsBuilder::default()
            .stdout(true)
            .stderr(true)
            .timestamps(true)
            .follow(true)
            .tail("50")
            .build();
        let mut log_stream = client.logs(&ctr_id, Some(log_opts));
        let mut saw_marker = false;
        let log_deadline = tokio::time::sleep(std::time::Duration::from_secs(5));
        tokio::pin!(log_deadline);
        loop {
            tokio::select! {
                _ = &mut log_deadline => break,
                chunk = log_stream.next() => {
                    match chunk {
                        Some(Ok(out)) => {
                            for entry in oxendock::docker::logs::LogEntry::from_output(out) {
                                if entry.message.contains("oxendock-log-test") {
                                    saw_marker = true;
                                }
                            }
                            if saw_marker {
                                break;
                            }
                        }
                        _ => break,
                    }
                }
            }
        }
        if !saw_marker {
            return Err("expected log marker from running test container".into());
        }

        // Pause, resume, and restart are checked against a live Engine.
        containers::pause(client, &ctr_id)
            .await
            .map_err(|e| format!("pause container: {e}"))?;
        let paused = containers::inspect(client, &ctr_id)
            .await
            .map_err(|e| format!("inspect paused container: {e}"))?;
        if paused.state.as_ref().and_then(|state| state.paused) != Some(true) {
            return Err("container did not report paused state".into());
        }
        containers::unpause(client, &ctr_id)
            .await
            .map_err(|e| format!("unpause container: {e}"))?;
        containers::restart(client, &ctr_id, 2)
            .await
            .map_err(|e| format!("restart container: {e}"))?;

        // Interactive exec
        let (exec_id, shell, stdin_tx, _exit_rx, mut output) =
            exec::start_interactive_exec(client, &ctr_id, Some("/bin/sh"), 80, 24)
                .await
                .map_err(|e| format!("start interactive exec: {e}"))?;
        if shell != "/bin/sh" {
            return Err(format!("unexpected shell: {shell}"));
        }
        exec::resize_exec_session(client, &exec_id, 132, 43)
            .await
            .map_err(|error| format!("resize interactive exec PTY: {error}"))?;
        stdin_tx
            .send(b"echo oxendock-exec-ok\nexit\n".to_vec())
            .await
            .map_err(|e| format!("send exec input: {e}"))?;
        let mut combined = String::new();
        let deadline = tokio::time::sleep(std::time::Duration::from_secs(5));
        tokio::pin!(deadline);
        loop {
            tokio::select! {
                _ = &mut deadline => break,
                chunk = output.next() => {
                    match chunk {
                        Some(Ok(bollard::container::LogOutput::StdOut { message }))
                        | Some(Ok(bollard::container::LogOutput::StdErr { message }))
                        | Some(Ok(bollard::container::LogOutput::Console { message })) => {
                            combined.push_str(&exec::strip_ansi_codes(&String::from_utf8_lossy(&message)));
                            if combined.contains("oxendock-exec-ok") {
                                break;
                            }
                        }
                        _ => break,
                    }
                }
            }
        }
        if !combined.contains("oxendock-exec-ok") {
            return Err(format!("expected exec echo marker, got: {combined}"));
        }

        // Rename, stop, remove
        containers::rename(client, &ctr_id, &ctr_renamed)
            .await
            .map_err(|e| format!("rename container: {e}"))?;
        containers::stop(client, &ctr_id, 2)
            .await
            .map_err(|e| format!("stop container: {e}"))?;
        containers::start(client, &ctr_id)
            .await
            .map_err(|e| format!("start stopped container: {e}"))?;
        containers::stop(client, &ctr_id, 2)
            .await
            .map_err(|e| format!("stop restarted container: {e}"))?;
        containers::remove(client, &ctr_id, false, false)
            .await
            .map_err(|e| format!("remove container: {e}"))?;
        created_ctr_id = None;

        networks::remove(client, &net_id)
            .await
            .map_err(|e| format!("remove network: {e}"))?;
        created_net_id = None;

        Ok(())
    }
    .await;

    // Guaranteed cleanup even if an assertion failed mid-test.
    if let Some(cid) = created_ctr_id {
        let _ = containers::remove(client, &cid, true, true).await;
    } else {
        // A lost create response can leave a uniquely named resource behind.
        let _ = containers::remove(client, &ctr_name, true, true).await;
    }
    if let Some(nid) = created_net_id {
        let _ = networks::remove(client, &nid).await;
    } else {
        let _ = networks::remove(client, &net_name).await;
    }
    // Names include a fresh UUID suffix, so this also cleans up an ambiguous
    // create result without touching any user-owned volume.
    let _ = volumes::remove(client, &vol_name, true).await;

    outcome.expect("real Docker lifecycle integration test failed");

    let compose_env = compose::detect_compose().await;
    eprintln!(
        "Compose detected: {} ({})",
        compose_env.available, compose_env.version
    );
}
