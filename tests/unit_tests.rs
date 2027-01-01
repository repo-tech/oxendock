// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Unit tests covering Docker models, parsing, validation, filtering, sorting,
//! bounded buffers, progress processing, ANSI stripping, and error classification.

use bollard::models::{
    ContainerCpuStats, ContainerCpuUsage, ContainerMemoryStats, ContainerStatsResponse,
    ContainerSummary, ContainerSummaryStateEnum, ImageSummary,
};
use oxendock::cloud::RegistryProfile;
use oxendock::docker::compose::discover_projects_from_containers;
use oxendock::docker::connection::{ConnectionConfig, StructuredError, Transport};
use oxendock::docker::containers::{
    ContainerSortKey, ContainerStateFilter, ContainerStatsSnapshot, CreateContainerSpec,
    ImageCommandConfig, filter_and_sort_containers, split_command_args,
};
use oxendock::docker::exec::strip_ansi_codes;
use oxendock::docker::images::{
    ImageLayerProgress, ImageTransferState, is_dangling, short_image_id, split_repo_tag,
};
use oxendock::docker::logs::{BoundedLogBuffer, LogEntry, LogStream, split_rfc3339_prefix};
use oxendock::docker::networks::CreateNetworkSpec;
use oxendock::state::{AppState, EngineStatus, Settings};
use std::collections::HashMap;

#[test]
fn endpoint_parsing_handles_named_pipe_unix_and_tcp() {
    let pipe = ConnectionConfig::parse_endpoint(r"\\.\pipe\docker_engine").unwrap();
    assert!(matches!(pipe.transport, Transport::NamedPipe(_)));

    let unix = ConnectionConfig::parse_endpoint("unix:///var/run/docker.sock").unwrap();
    assert!(matches!(unix.transport, Transport::UnixSocket(_)));

    let tcp = ConnectionConfig::parse_endpoint("tcp://127.0.0.1:2375").unwrap();
    assert!(matches!(
        tcp.transport,
        Transport::Tcp { ref host, port: 2375 } if host == "127.0.0.1"
    ));

    assert!(ConnectionConfig::parse_endpoint("").is_err());
    assert!(ConnectionConfig::parse_endpoint("ftp://invalid").is_err());
    assert!(ConnectionConfig::parse_endpoint("tcp://127.0.0.1:notaport").is_err());
}

#[test]
fn structured_error_classification_provides_actionable_guidance() {
    let pipe = StructuredError::classify("Connect", "failed to open named pipe");
    assert_eq!(pipe.title, "Docker Engine unavailable");
    assert!(pipe.retryable);
    assert!(!pipe.suggested_action.is_empty());

    let auth = StructuredError::classify("Pull", "pull access denied: unauthorized");
    assert_eq!(auth.title, "Registry authentication failed");
    assert!(!auth.retryable);

    let perm = StructuredError::classify("Connect", "Access is denied.");
    assert_eq!(perm.title, "Docker Engine access denied");
    assert!(!perm.retryable);

    let storage = StructuredError::classify(
        "Pull ai/smollm2:latest",
        "failed to unpack image on snapshotter overlayfs: mismatched image rootfs and manifest layers",
    );
    assert_eq!(storage.title, "Docker image storage failure");
    assert!(storage.raw_detail.contains("mismatched image rootfs"));
    assert!(storage.suggested_action.contains("Avoid pruning"));
}

#[test]
fn docker_connection_errors_keep_pipe_permission_timeout_restart_and_api_context() {
    use oxendock::docker::connection::StructuredError;

    let missing_pipe = StructuredError::classify(
        "Docker Engine connection",
        "npipe:////./pipe/docker_engine: The system cannot find the file specified (os error 2)",
    );
    assert_eq!(missing_pipe.title, "Docker named pipe unavailable");
    assert!(missing_pipe.retryable);
    assert!(
        missing_pipe
            .suggested_action
            .contains("Start Docker Desktop")
    );
    let generic_pipe_connect_error = StructuredError::classify(
        "Docker Engine connection",
        "npipe://./pipe/custom-engine: Error in the hyper legacy client: client error (Connect)",
    );
    assert_eq!(
        generic_pipe_connect_error.title,
        "Docker named pipe unavailable"
    );

    let denied = StructuredError::classify(
        "Docker Engine connection",
        "npipe:////./pipe/docker_engine: Access is denied (os error 5)",
    );
    assert_eq!(denied.title, "Docker Engine access denied");
    assert!(!denied.retryable);

    let timeout =
        StructuredError::classify("Docker Engine connection", "Docker health check timed out");
    assert_eq!(timeout.title, "Docker Engine connection timed out");
    assert!(timeout.retryable);

    let restarting = StructuredError::classify(
        "Docker Engine connection",
        "connection reset by peer while reading named pipe",
    );
    assert_eq!(restarting.title, "Docker Engine connection interrupted");
    assert!(restarting.likely_cause.contains("restarting"));

    let incompatible = StructuredError::classify(
        "Docker Engine connection",
        "client version 1.41 is too old. Minimum supported API version is 1.44",
    );
    assert_eq!(incompatible.title, "API version mismatch");
    assert!(!incompatible.retryable);

    let missing_desktop = StructuredError::classify(
        "Docker Engine connection",
        "Docker Desktop not installed. Install Docker Desktop or configure a reachable Docker Engine endpoint.",
    );
    assert_eq!(missing_desktop.title, "Docker Desktop not installed");
    assert!(missing_desktop.suggested_action.contains("configure"));

    let desktop_stopped = StructuredError::classify(
        "Docker Engine connection",
        "Docker Desktop is installed but the Engine is unavailable (named pipe missing or not responding).",
    );
    assert_eq!(
        desktop_stopped.title,
        "Docker Desktop installed but Engine unavailable"
    );
    assert!(desktop_stopped.retryable);
}

#[test]
fn container_create_spec_validation_and_command_splitting() {
    let mut spec = CreateContainerSpec::default();
    assert!(spec.validate().is_err());

    spec.image = "nginx:alpine".into();
    spec.ports = vec!["8080:80".into()];
    spec.env = vec!["APP_ENV=prod".into()];
    spec.command = r#"sh -c "echo hello world""#.into();
    assert!(spec.validate().is_ok());

    let args = split_command_args(&spec.command);
    assert_eq!(args, vec!["sh", "-c", "echo hello world"]);

    spec.ports = vec!["badport".into()];
    assert!(spec.validate().is_err());

    spec.ports = vec!["8080:80".into()];
    spec.env = vec!["MISSING_EQUALS".into()];
    assert!(spec.validate().is_err());
}

#[test]
fn container_command_resolution_preserves_docker_image_defaults() {
    let spec = CreateContainerSpec {
        image: "example:latest".into(),
        ..Default::default()
    };
    let config = ImageCommandConfig {
        entrypoint: Some(vec!["/usr/local/bin/entrypoint".into()]),
        cmd: Some(vec!["serve".into(), "--port=80".into()]),
    };
    let (_, body) = spec
        .build_body_for_daemon_with_image_config("linux", &config)
        .unwrap();
    assert_eq!(body.entrypoint, None);
    assert_eq!(body.cmd, None);

    let entrypoint_only = ImageCommandConfig {
        entrypoint: Some(vec!["/entrypoint".into()]),
        cmd: None,
    };
    assert!(
        spec.build_body_for_daemon_with_image_config("linux", &entrypoint_only)
            .is_ok()
    );

    let cmd_only = ImageCommandConfig {
        entrypoint: None,
        cmd: Some(vec!["/bin/server".into()]),
    };
    assert!(
        spec.build_body_for_daemon_with_image_config("linux", &cmd_only)
            .is_ok()
    );
}

#[test]
fn container_command_override_and_arguments_use_cmd_without_replacing_entrypoint() {
    let spec = CreateContainerSpec {
        image: "example:latest".into(),
        command: "python3".into(),
        arguments: "-m http.server 8080".into(),
        ..Default::default()
    };
    let config = ImageCommandConfig {
        entrypoint: Some(vec!["/docker-entrypoint.sh".into()]),
        cmd: Some(vec!["old-default".into()]),
    };
    let (_, body) = spec
        .build_body_for_daemon_with_image_config("linux", &config)
        .unwrap();
    assert_eq!(body.entrypoint, None);
    assert_eq!(
        body.cmd,
        Some(vec![
            "python3".into(),
            "-m".into(),
            "http.server".into(),
            "8080".into()
        ])
    );

    let command_without_args = CreateContainerSpec {
        command: "nginx -g 'daemon off;'".into(),
        arguments: String::new(),
        ..spec.clone()
    };
    let (_, body) = command_without_args
        .build_body_for_daemon_with_image_config("linux", &config)
        .unwrap();
    assert_eq!(
        body.cmd,
        Some(vec!["nginx".into(), "-g".into(), "daemon off;".into()])
    );
}

#[test]
fn container_creation_rejects_missing_or_invalid_executables() {
    let spec = CreateContainerSpec {
        image: "empty:latest".into(),
        ..Default::default()
    };
    let empty = ImageCommandConfig::default();
    assert!(
        spec.build_body_for_daemon_with_image_config("linux", &empty)
            .unwrap_err()
            .contains("no executable")
    );

    let invalid = ImageCommandConfig {
        entrypoint: Some(vec!["".into()]),
        cmd: Some(Vec::new()),
    };
    assert!(
        spec.build_body_for_daemon_with_image_config("linux", &invalid)
            .unwrap_err()
            .contains("no executable")
    );

    let malformed = CreateContainerSpec {
        command: "unterminated 'quote".into(),
        ..spec
    };
    assert!(
        malformed
            .build_body_for_daemon_with_image_config("linux", &empty)
            .unwrap_err()
            .contains("unmatched quote")
    );
}

#[tokio::test]
async fn failed_docker_create_request_returns_the_engine_error() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        for (status, body) in [
            (
                "200 OK",
                r#"{"Id":"sha256:test","Config":{"Entrypoint":["/bin/sh"],"Cmd":["-c","true"]}}"#,
            ),
            ("400 Bad Request", r#"{"message":"no command specified"}"#),
        ] {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut chunk = [0_u8; 1024];
            loop {
                let read = stream.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&chunk[..read]);
                if request.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).await.unwrap();
        }
    });

    let docker = bollard::Docker::connect_with_http(
        &format!("http://{address}"),
        5,
        &bollard::ClientVersion {
            major_version: 1,
            minor_version: 41,
        },
    )
    .unwrap();
    let error = oxendock::docker::containers::create(
        &docker,
        &CreateContainerSpec {
            image: "test:latest".into(),
            auto_start: false,
            ..Default::default()
        },
    )
    .await
    .unwrap_err();
    assert!(error.contains("no command specified"), "{error}");
    server.await.unwrap();
}

#[test]
fn container_filtering_and_sorting() {
    let c1 = ContainerSummary {
        id: Some("111111111111".into()),
        names: Some(vec!["/zebra".into()]),
        image: Some("nginx:alpine".into()),
        state: Some(ContainerSummaryStateEnum::RUNNING),
        created: Some(200),
        ..Default::default()
    };
    let c2 = ContainerSummary {
        id: Some("222222222222".into()),
        names: Some(vec!["/alpha".into()]),
        image: Some("redis:7".into()),
        state: Some(ContainerSummaryStateEnum::EXITED),
        created: Some(100),
        ..Default::default()
    };
    let list = vec![c1, c2];

    let all_sorted = filter_and_sort_containers(
        &list,
        "",
        ContainerStateFilter::All,
        ContainerSortKey::Name,
        true,
    );
    assert_eq!(all_sorted.len(), 2);
    assert_eq!(all_sorted[0].id.as_deref(), Some("222222222222"));

    let running = filter_and_sort_containers(
        &list,
        "",
        ContainerStateFilter::Running,
        ContainerSortKey::Name,
        true,
    );
    assert_eq!(running.len(), 1);
    assert_eq!(running[0].id.as_deref(), Some("111111111111"));

    let search = filter_and_sort_containers(
        &list,
        "redis",
        ContainerStateFilter::All,
        ContainerSortKey::Created,
        false,
    );
    assert_eq!(search.len(), 1);
    assert_eq!(search[0].id.as_deref(), Some("222222222222"));
}

#[test]
fn image_helpers_handle_ports_and_untagged_images() {
    assert_eq!(split_repo_tag("nginx:1.25"), ("nginx", "1.25"));
    assert_eq!(
        split_repo_tag("localhost:5000/myorg/app:v2"),
        ("localhost:5000/myorg/app", "v2")
    );
    assert_eq!(
        split_repo_tag("localhost:5000/myorg/app"),
        ("localhost:5000/myorg/app", "latest")
    );
    assert_eq!(short_image_id("sha256:abcdef0123456789"), "abcdef012345");

    let dangling = ImageSummary {
        id: "sha256:1234".into(),
        repo_tags: vec!["<none>:<none>".into()],
        ..Default::default()
    };
    assert!(is_dangling(&dangling));
}

#[test]
fn image_transfer_never_fabricates_progress() {
    let mut state = ImageTransferState::new_with_registry(
        "transfer-a".into(),
        "alpine:latest".into(),
        "Pull",
        Some("hub-profile".into()),
    );
    assert!(state.matches_transfer("transfer-a"));
    assert!(!state.matches_transfer("transfer-b"));
    assert_eq!(state.registry_id.as_deref(), Some("hub-profile"));
    assert_eq!(state.aggregate_real_bytes(), None);

    state.update_layer(ImageLayerProgress {
        id: "layer1".into(),
        status: "Pulling fs layer".into(),
        current: None,
        total: None,
    });
    assert_eq!(state.aggregate_real_bytes(), None);

    state.update_layer(ImageLayerProgress {
        id: "layer1".into(),
        status: "Downloading".into(),
        current: Some(50),
        total: Some(200),
    });
    assert_eq!(state.aggregate_real_bytes(), Some((50, 200)));
}

#[test]
fn docker_pull_stream_error_detail_is_not_mistaken_for_success() {
    let info: bollard::models::CreateImageInfo = serde_json::from_str(
        r#"{"status":"Downloading","error":"pull failed","errorDetail":{"message":"failed to unpack image on snapshotter overlayfs: mismatched image rootfs and manifest layers"}}"#,
    )
    .unwrap();
    assert_eq!(
        oxendock::docker::images::pull_stream_error(&info).as_deref(),
        Some(
            "failed to unpack image on snapshotter overlayfs: mismatched image rootfs and manifest layers"
        )
    );

    let progress: bollard::models::CreateImageInfo =
        serde_json::from_str(r#"{"status":"Pulling fs layer"}"#).unwrap();
    assert_eq!(oxendock::docker::images::pull_stream_error(&progress), None);
}

#[tokio::test]
async fn interrupted_docker_pull_stream_surfaces_transport_error() {
    use futures_util::StreamExt;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        let mut chunk = [0_u8; 1024];
        loop {
            let read = stream.read(&mut chunk).await.unwrap();
            if read == 0 {
                return;
            }
            request.extend_from_slice(&chunk[..read]);
            if request.windows(4).any(|window| window == b"\r\n\r\n") {
                break;
            }
        }
        let body = "{\"status\":\"Downloading\"}\n";
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 200\r\nConnection: close\r\n\r\n{body}"
        );
        stream.write_all(response.as_bytes()).await.unwrap();
        stream.shutdown().await.unwrap();
    });

    let docker = bollard::Docker::connect_with_http(
        &format!("http://{address}"),
        5,
        &bollard::ClientVersion {
            major_version: 1,
            minor_version: 41,
        },
    )
    .unwrap();
    let options = bollard::query_parameters::CreateImageOptionsBuilder::default()
        .from_image("example")
        .tag("latest")
        .build();
    let mut stream = docker.create_image(Some(options), None, None);
    let mut saw_transport_error = false;
    while let Some(item) = stream.next().await {
        if item.is_err() {
            saw_transport_error = true;
            break;
        }
    }
    assert!(saw_transport_error);
    server.await.unwrap();
}

#[tokio::test]
async fn image_inspect_configuration_and_api_error_are_preserved() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn mock_response(status: &str, body: &str) -> bollard::Docker {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let status = status.to_owned();
        let body = body.to_owned();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut chunk = [0_u8; 1024];
            loop {
                let read = stream.read(&mut chunk).await.unwrap();
                if read == 0 {
                    return;
                }
                request.extend_from_slice(&chunk[..read]);
                if request.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).await.unwrap();
        });
        bollard::Docker::connect_with_http(
            &format!("http://{address}"),
            5,
            &bollard::ClientVersion {
                major_version: 1,
                minor_version: 41,
            },
        )
        .unwrap()
    }

    let docker = mock_response(
        "200 OK",
        r#"{"Id":"sha256:abc","Config":{"Entrypoint":["/entrypoint"],"Cmd":["serve","--port=80"]},"Architecture":"amd64","Os":"linux"}"#,
    )
    .await;
    let image = oxendock::docker::images::inspect(&docker, "example:latest")
        .await
        .unwrap();
    let config = image.config.unwrap();
    assert_eq!(config.entrypoint, Some(vec!["/entrypoint".into()]));
    assert_eq!(config.cmd, Some(vec!["serve".into(), "--port=80".into()]));

    let docker = mock_response(
        "400 Bad Request",
        r#"{"message":"invalid image metadata: missing field Type"}"#,
    )
    .await;
    let error = oxendock::docker::images::inspect(&docker, "example:broken")
        .await
        .unwrap_err();
    assert!(error.contains("missing field Type"), "{error}");
}

#[test]
fn bounded_log_buffer_and_timestamp_splitting() {
    let (ts, msg) = split_rfc3339_prefix("2026-12-28T04:10:00.123456789Z hello world");
    assert_eq!(ts.as_deref(), Some("2026-12-28T04:10:00.123456789Z"));
    assert_eq!(msg, "hello world");

    let (ts2, msg2) = split_rfc3339_prefix("plain message");
    assert!(ts2.is_none());
    assert_eq!(msg2, "plain message");

    let mut buf = BoundedLogBuffer::new(2);
    for i in 0..5 {
        buf.push(LogEntry {
            stream: LogStream::StdOut,
            timestamp: None,
            message: format!("line-{i}"),
        });
    }
    assert_eq!(buf.len(), 2);
    let collected: Vec<_> = buf.iter().map(|e| e.message.as_str()).collect();
    assert_eq!(collected, vec!["line-3", "line-4"]);
}

#[test]
fn log_buffer_enforces_line_and_byte_caps_and_shows_truncation_state() {
    use oxendock::docker::logs::LOG_TRUNCATION_BANNER;

    let mut by_lines = BoundedLogBuffer::with_limits(5_000, 8 * 1024 * 1024);
    for i in 0..5_001 {
        by_lines.push(LogEntry {
            stream: LogStream::StdOut,
            timestamp: None,
            message: format!("{i}"),
        });
    }
    assert_eq!(by_lines.len(), 5_000);
    assert!(by_lines.is_truncated());
    assert_eq!(by_lines.iter().next().unwrap().message, "1");
    assert!(LOG_TRUNCATION_BANNER.contains("older logs truncated"));

    let mut by_bytes = BoundedLogBuffer::with_limits(5_000, 2 * 1024 * 1024);
    let message = "x".repeat(1024 * 1024);
    for _ in 0..3 {
        by_bytes.push(LogEntry {
            stream: LogStream::StdErr,
            timestamp: Some("2026-12-28T04:10:00Z".into()),
            message: message.clone(),
        });
    }
    assert_eq!(by_bytes.len(), 1);
    assert!(by_bytes.is_truncated());

    let mut oversized = BoundedLogBuffer::with_limits(5_000, 8);
    oversized.push(LogEntry {
        stream: LogStream::Console,
        timestamp: None,
        message: "kept".into(),
    });
    oversized.push(LogEntry {
        stream: LogStream::Console,
        timestamp: None,
        message: "message exceeds cap".into(),
    });
    assert_eq!(oversized.len(), 1);
    assert_eq!(oversized.iter().next().unwrap().message, "kept");
    assert!(oversized.is_truncated());
    oversized.clear();
    assert!(!oversized.is_truncated());
}

#[test]
fn log_reconnect_policy_backoff_exhaustion_and_resume_reset_are_deterministic() {
    use oxendock::docker::logs::{LogReconnectPolicy, LogRecoveryOutcome};
    use std::time::Duration;

    let mut policy = LogReconnectPolicy::default();
    assert_eq!(
        (0..5).map(|_| policy.next_delay()).collect::<Vec<_>>(),
        vec![
            Some(Duration::from_secs(2)),
            Some(Duration::from_secs(4)),
            Some(Duration::from_secs(8)),
            Some(Duration::from_secs(16)),
            Some(Duration::from_secs(30)),
        ]
    );
    assert_eq!(policy.next_delay(), None);
    assert_eq!(
        LogRecoveryOutcome::ManualRefreshRequired.diagnostic_fields(),
        (false, true)
    );
    policy.stream_resumed();
    assert_eq!(policy.next_delay(), Some(Duration::from_secs(2)));
    assert_eq!(
        LogRecoveryOutcome::AutoResumed.diagnostic_fields(),
        (true, false)
    );
}

#[test]
fn rfc3339_log_cursor_handles_fractional_seconds_and_offsets() {
    use oxendock::docker::logs::rfc3339_unix_seconds;

    let utc = rfc3339_unix_seconds("2026-12-28T04:10:00.123456789Z").unwrap();
    assert_eq!(
        utc,
        rfc3339_unix_seconds("2026-12-28T06:10:00+02:00").unwrap()
    );
    assert_eq!(
        utc,
        rfc3339_unix_seconds("2026-12-28T02:10:00-02:00").unwrap()
    );
    assert!(rfc3339_unix_seconds("not-a-timestamp").is_none());
}

#[test]
fn resumed_log_stream_filters_entries_replayed_from_timestamp_cursor() {
    use oxendock::docker::logs::LogResumeDeduplicator;

    let previous = LogEntry {
        stream: LogStream::StdOut,
        timestamp: Some("2026-12-28T04:10:00.123Z".into()),
        message: "already shown".into(),
    };
    let fresh = LogEntry {
        stream: LogStream::StdOut,
        timestamp: Some("2026-12-28T04:10:01.123Z".into()),
        message: "new output".into(),
    };
    let mut dedupe = LogResumeDeduplicator::default();
    dedupe.observe([previous.clone()]);
    dedupe.begin_resume();
    let replay_chunk = dedupe.filter_resumed([previous]);
    assert!(replay_chunk.is_empty());
    assert!(dedupe.is_resuming());
    let visible = dedupe.filter_resumed([fresh.clone()]);
    assert_eq!(visible, vec![fresh]);
    assert!(!dedupe.is_resuming());
}

#[test]
fn terminal_resize_dimensions_are_clamped_for_bollard_resize_exec() {
    let options = oxendock::docker::exec::resize_options(132, 43);
    assert_eq!(options.width, 132);
    assert_eq!(options.height, 43);

    let minimum = oxendock::docker::exec::resize_options(0, 0);
    assert_eq!(minimum.width, 20);
    assert_eq!(minimum.height, 10);
}

#[test]
fn ansi_escape_sequences_are_stripped() {
    let raw = "\x1b[32mroot@container\x1b[0m:~# echo hi\r\n";
    assert_eq!(strip_ansi_codes(raw), "root@container:~# echo hi\n");
}

#[test]
fn docker_stats_cpu_and_memory_calculation() {
    let resp = ContainerStatsResponse {
        cpu_stats: Some(ContainerCpuStats {
            cpu_usage: Some(ContainerCpuUsage {
                total_usage: Some(200_000_000),
                ..Default::default()
            }),
            system_cpu_usage: Some(2_000_000_000),
            online_cpus: Some(4),
            ..Default::default()
        }),
        precpu_stats: Some(ContainerCpuStats {
            cpu_usage: Some(ContainerCpuUsage {
                total_usage: Some(100_000_000),
                ..Default::default()
            }),
            system_cpu_usage: Some(1_000_000_000),
            online_cpus: Some(4),
            ..Default::default()
        }),
        memory_stats: Some(ContainerMemoryStats {
            usage: Some(100 * 1024 * 1024),
            limit: Some(500 * 1024 * 1024),
            ..Default::default()
        }),
        ..Default::default()
    };
    let snap = ContainerStatsSnapshot::from_response("abc".into(), &resp);
    let cpu = snap.cpu_percent.unwrap();
    assert!((cpu - 40.0).abs() < 0.01);
    let mem = snap.memory_percent().unwrap();
    assert!((mem - 20.0).abs() < 0.01);
}

#[test]
fn compose_discovery_from_container_labels() {
    let mut labels = HashMap::new();
    labels.insert("com.docker.compose.project".into(), "demo".into());
    labels.insert("com.docker.compose.service".into(), "web".into());
    let c = ContainerSummary {
        id: Some("cid1".into()),
        names: Some(vec!["/demo-web-1".into()]),
        image: Some("nginx:alpine".into()),
        state: Some(ContainerSummaryStateEnum::RUNNING),
        status: Some("Up 2 minutes".into()),
        labels: Some(labels),
        ..Default::default()
    };
    let projects = discover_projects_from_containers(&[c]);
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].name, "demo");
    assert_eq!(projects[0].services.len(), 1);
    assert_eq!(projects[0].services[0].name, "web");
}

#[test]
fn network_spec_and_registry_profile_helpers() {
    let mut net = CreateNetworkSpec::default();
    assert!(net.validate().is_err());
    net.name = "app-net".into();
    net.subnet = "172.30.0.0/16".into();
    net.gateway = "172.30.0.1".into();
    assert!(net.validate().is_ok());
    let req = net.build_request();
    assert!(req.ipam.is_some());

    let profile = RegistryProfile {
        id: "1".into(),
        label: "Hub".into(),
        server_address: "docker.io".into(),
        username: "dev".into(),
        has_saved_credential: false,
    };
    assert!(profile.is_docker_hub());
    assert_eq!(profile.canonical_server(), "https://index.docker.io/v1/");
}

#[test]
fn app_state_tracks_reconnect_failures_and_bounded_notifications() {
    let mut state = AppState::new(Settings::default());
    state.set_engine_status(EngineStatus::Disconnected("down".into()));
    state.set_engine_status(EngineStatus::Disconnected("still down".into()));
    assert_eq!(state.reconnect_failures, 2);
    state.set_engine_status(EngineStatus::Connected);
    assert_eq!(state.reconnect_failures, 0);

    for i in 0..40 {
        state.push_notification(
            oxendock::state::app_state::NotificationLevel::Info,
            "t",
            format!("m-{i}"),
        );
    }
    assert!(state.notifications.len() <= oxendock::constants::MAX_NOTIFICATIONS);
}

#[test]
fn windows_and_named_volume_mount_resolution() {
    use oxendock::docker::containers::resolve_mount_spec;

    assert_eq!(
        resolve_mount_spec("pg_data:/var/lib/postgresql/data", "linux").unwrap(),
        "pg_data:/var/lib/postgresql/data"
    );
    assert_eq!(
        resolve_mount_spec(r"C:\Users\dev\app:/app:ro", "linux").unwrap(),
        r"C:\Users\dev\app:/app:ro"
    );
    assert!(resolve_mount_spec("/app/src:/app", "windows").is_err());
    assert!(resolve_mount_spec("missing_dest_only", "linux").is_err());
}

#[test]
fn dotenv_parser_and_ai_redaction_and_action_extraction() {
    use oxendock::ai::context::redact_sensitive_line;
    use oxendock::ai::providers::extract_proposed_action;
    use oxendock::system::dialogs::parse_dotenv;

    let parsed = parse_dotenv("# comment\nexport PORT=8080\nDB_PASS=\"s3cr3t\"\n\nEMPTY=\n");
    assert_eq!(
        parsed,
        vec![
            ("PORT".into(), "8080".into()),
            ("DB_PASS".into(), "s3cr3t".into()),
            ("EMPTY".into(), "".into()),
        ]
    );

    assert_eq!(
        redact_sensitive_line("API_SECRET_KEY=supersecret"),
        "API_SECRET_KEY=[REDACTED]"
    );
    assert_eq!(
        redact_sensitive_line("X-API-Key: bearer-secret"),
        "X-API-Key=[REDACTED]"
    );
    assert_eq!(
        redact_sensitive_line("Authorization: Bearer bearer-secret"),
        "Authorization=[REDACTED]"
    );
    assert_eq!(
        redact_sensitive_line("NODE_ENV=production"),
        "NODE_ENV=production"
    );

    let raw = "You can restart the container.\n[OXENDOCK_ACTION]{\"title\":\"Restart web\",\"impact\":\"Brief downtime\",\"api_operation\":\"POST /containers/web/restart\",\"kind\":\"restart_container\",\"target\":\"web\"}[/OXENDOCK_ACTION]";
    let (cleaned, action) = extract_proposed_action(raw);
    assert_eq!(cleaned, "You can restart the container.");
    let act = action.expect("proposed action should parse");
    assert_eq!(act.kind, "restart_container");
    assert_eq!(act.target, "web");

    let invalid_kind = raw.replace("restart_container", "start_container|stop_container");
    assert!(extract_proposed_action(&invalid_kind).1.is_none());
    let invalid_target = raw.replace("\"target\":\"web\"", "\"target\":\"bad target\"");
    assert!(extract_proposed_action(&invalid_target).1.is_none());
    let extra_field = raw.replace("\"target\":\"web\"", "\"target\":\"web\",\"extra\":true");
    assert!(extract_proposed_action(&extra_field).1.is_none());
}

#[test]
fn ai_streaming_parsers_handle_all_four_providers_and_malformed_lines() {
    use oxendock::ai::providers::{
        parse_anthropic_sse_line, parse_gemini_sse_line, parse_ollama_ndjson_line,
        parse_openai_sse_line,
    };

    // Ollama NDJSON
    let (d, t, done) =
        parse_ollama_ndjson_line(r#"{"message":{"content":"hello "},"eval_count":42}"#).unwrap();
    assert_eq!(d.as_deref(), Some("hello "));
    assert_eq!(t.as_deref(), Some("42 output tokens"));
    assert!(!done);
    assert!(parse_ollama_ndjson_line("not json").is_err());
    assert_eq!(
        parse_ollama_ndjson_line("   ").unwrap(),
        (None, None, false)
    );
    assert_eq!(
        parse_ollama_ndjson_line(r#"{"done":true,"eval_count":42}"#).unwrap(),
        (None, Some("42 output tokens".into()), true)
    );
    assert!(
        parse_ollama_ndjson_line(r#"{"error":"model unavailable"}"#)
            .unwrap_err()
            .contains("model unavailable")
    );
    assert!(parse_ollama_ndjson_line(r#"{"message":42}"#).is_err());

    // OpenAI SSE
    let (d, t, done) = parse_openai_sse_line(
        r#"data: {"choices":[{"delta":{"content":"world"}}],"usage":{"total_tokens":10}}"#,
    )
    .unwrap();
    assert_eq!(d.as_deref(), Some("world"));
    assert_eq!(t.as_deref(), Some("10 tokens"));
    assert!(!done);
    assert_eq!(
        parse_openai_sse_line("data: [DONE]").unwrap(),
        (None, None, true)
    );
    assert_eq!(
        parse_openai_sse_line("event: ping").unwrap(),
        (None, None, false)
    );
    assert!(parse_openai_sse_line("data: {broken").is_err());
    assert!(
        parse_openai_sse_line(r#"data: {"error":{"message":"quota exceeded"}}"#)
            .unwrap_err()
            .contains("quota exceeded")
    );
    assert!(parse_openai_sse_line(r#"data: {"choices":"invalid"}"#).is_err());
    assert!(
        parse_openai_sse_line(
            r#"data: {"choices":[{"delta":{"content":"streaming"}}],"usage":null}"#
        )
        .is_ok()
    );

    // Anthropic SSE
    let (d, t, done) = parse_anthropic_sse_line(
        r#"data: {"type":"content_block_delta","delta":{"text":"claude "},"usage":{"output_tokens":7}}"#,
    )
    .unwrap();
    assert_eq!(d.as_deref(), Some("claude "));
    assert_eq!(t.as_deref(), Some("7 output tokens"));
    assert!(!done);
    assert_eq!(
        parse_anthropic_sse_line(r#"data: {"type":"message_stop"}"#).unwrap(),
        (None, None, true)
    );
    assert!(parse_anthropic_sse_line("data: {bad").is_err());
    assert!(
        parse_anthropic_sse_line(
            r#"data: {"type":"error","error":{"message":"request overloaded"}}"#
        )
        .unwrap_err()
        .contains("request overloaded")
    );
    assert!(parse_anthropic_sse_line(r#"data: {"type":"content_block_delta","delta":3}"#).is_err());

    // Gemini SSE
    let (d, t, done) = parse_gemini_sse_line(
        r#"data: {"candidates":[{"content":{"parts":[{"text":"gemini"}]},"finishReason":"STOP"}],"usageMetadata":{"totalTokenCount":15}}"#,
    )
    .unwrap();
    assert_eq!(d.as_deref(), Some("gemini"));
    assert_eq!(t.as_deref(), Some("15 tokens"));
    assert!(done);
    assert!(parse_gemini_sse_line("data: {bad").is_err());
    assert!(
        parse_gemini_sse_line(r#"data: {"promptFeedback":{"blockReason":"SAFETY"}}"#)
            .unwrap_err()
            .contains("SAFETY")
    );
    assert!(parse_gemini_sse_line(r#"data: {"candidates":{}}"#).is_err());
}
