//! Real Docker Engine integration tests.
//!
//! Tests skip explicitly with a printed reason only when Docker Engine is not
//! reachable in the current environment (e.g. hosted CI runners without Docker).

use futures_util::StreamExt;
use oxendock::docker::containers::CreateContainerSpec;
use oxendock::docker::networks::CreateNetworkSpec;
use oxendock::docker::volumes::CreateVolumeSpec;
use oxendock::docker::{
    DockerService, EngineKind, Transport, compose, containers, exec, images, networks, volumes,
};
use uuid::Uuid;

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
async fn real_docker_daemon_probe_skips_when_unavailable() {
    let service = match DockerService::connect_with_health().await {
        Ok(s) => s,
        Err(e) => {
            eprintln!("SKIPPED: Docker Engine is unavailable in this environment ({e}).");
            return;
        }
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
async fn real_docker_full_lifecycle_volume_network_exec() {
    let service = match DockerService::connect_with_health().await {
        Ok(s) => s,
        Err(e) => {
            eprintln!("SKIPPED: Docker Engine is unavailable in this environment ({e}).");
            return;
        }
    };
    let client = service.client();
    let suffix = Uuid::new_v4().simple().to_string();
    let short = &suffix[..8];
    let vol_name = format!("oxendock-it-vol-{short}");
    let net_name = format!("oxendock-it-net-{short}");
    let ctr_name = format!("oxendock-it-ctr-{short}");
    let ctr_renamed = format!("oxendock-it-ctr-ren-{short}");

    // Ensure tiny test image exists (pull only if missing).
    let test_image = "alpine:latest";
    if images::inspect(client, test_image).await.is_err() {
        let opts = bollard::query_parameters::CreateImageOptionsBuilder::default()
            .from_image("alpine")
            .tag("latest")
            .build();
        let mut pull = client.create_image(Some(opts), None, None);
        while let Some(item) = pull.next().await {
            if let Err(e) = item {
                panic!("failed to pull {test_image}: {e}");
            }
        }
    }
    let img_inspect = images::inspect(client, test_image)
        .await
        .expect("inspect alpine image");
    assert!(img_inspect.id.is_some());
    let history = images::history(client, test_image)
        .await
        .expect("image history");
    assert!(!history.is_empty());

    // Volume create + inspect
    let vol = volumes::create(
        client,
        &CreateVolumeSpec {
            name: vol_name.clone(),
            driver: "local".into(),
            ..Default::default()
        },
    )
    .await
    .expect("create volume");
    assert_eq!(vol.name, vol_name);
    let vol_insp = volumes::inspect(client, &vol_name)
        .await
        .expect("inspect volume");
    assert_eq!(vol_insp.name, vol_name);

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
    .expect("create network");
    let net_insp = networks::inspect(client, &net_id)
        .await
        .expect("inspect network");
    assert_eq!(net_insp.name.as_deref(), Some(net_name.as_str()));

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
    .expect("create and start container");

    // Inspect + logs + stats
    let insp = containers::inspect(client, &ctr_id)
        .await
        .expect("inspect container");
    assert_eq!(insp.id.as_deref(), Some(ctr_id.as_str()));

    // Attach & detach custom network
    networks::connect(client, &net_id, &ctr_id)
        .await
        .expect("connect container to network");
    networks::disconnect(client, &net_id, &ctr_id, false)
        .await
        .expect("disconnect container from network");

    // Stats snapshot
    let stats = containers::stats_once(client, &ctr_id)
        .await
        .expect("fetch container stats");
    assert_eq!(stats.container_id, ctr_id);

    // Fetch logs
    let log_opts = bollard::query_parameters::LogsOptionsBuilder::default()
        .stdout(true)
        .stderr(true)
        .timestamps(true)
        .tail("50")
        .build();
    let mut log_stream = client.logs(&ctr_id, Some(log_opts));
    let mut saw_marker = false;
    while let Some(Ok(out)) = log_stream.next().await {
        for entry in oxendock::docker::logs::LogEntry::from_output(out) {
            if entry.message.contains("oxendock-log-test") {
                saw_marker = true;
            }
        }
    }
    assert!(
        saw_marker,
        "expected log marker from running test container"
    );

    // Interactive exec
    let exec_res = exec::start_interactive_exec(client, &ctr_id, Some("/bin/sh"), 80, 24)
        .await
        .expect("start interactive exec");
    let (_exec_id, shell, stdin_tx, _exit_rx, mut output) = exec_res;
    assert_eq!(shell, "/bin/sh");
    stdin_tx
        .send(b"echo oxendock-exec-ok\nexit\n".to_vec())
        .await
        .expect("send exec input");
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
    assert!(
        combined.contains("oxendock-exec-ok"),
        "expected exec echo marker, got: {combined}"
    );

    // Rename, stop, remove container
    containers::rename(client, &ctr_id, &ctr_renamed)
        .await
        .expect("rename container");
    containers::stop(client, &ctr_id, 2)
        .await
        .expect("stop container");
    containers::remove(client, &ctr_id, false, false)
        .await
        .expect("remove container");

    // Cleanup network and volume
    networks::remove(client, &net_id)
        .await
        .expect("remove network");
    volumes::remove(client, &vol_name, false)
        .await
        .expect("remove volume");

    // Verify Compose CLI detection doesn't panic
    let compose_env = compose::detect_compose().await;
    eprintln!(
        "Compose detected: {} ({})",
        compose_env.available, compose_env.version
    );
}
