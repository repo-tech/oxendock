// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

use oxendock::daemon::transport;
use oxendock::daemon::{DaemonClient, DaemonConfig, IpcTransport};

#[test]
fn daemon_config_defaults_are_valid() {
    let config = DaemonConfig::default();
    assert!(config.validate().is_ok());
    assert!(!config.endpoint.is_empty());
}

#[tokio::test]
async fn daemon_protocol_round_trip() {
    let mut config = DaemonConfig::default();
    #[cfg(windows)]
    {
        config.transport = IpcTransport::NamedPipe;
        config.endpoint = format!(r"\\.\pipe\oxendock-test-{}", std::process::id());
    }
    #[cfg(unix)]
    {
        config.transport = IpcTransport::UnixSocket;
        config.endpoint = std::env::temp_dir()
            .join(format!("oxendock-test-{}.sock", std::process::id()))
            .to_string_lossy()
            .into_owned();
    }
    config.request_timeout_ms = 2_000;
    config.ensure_directories().expect("data directory");

    let server_config = config.clone();
    let server = tokio::spawn(async move { transport::serve(server_config).await });
    for _ in 0..50 {
        let client = DaemonClient::new(config.clone());
        if client.request("health").await.is_ok() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }

    let client = DaemonClient::new(config);
    let health = client.request("health").await.expect("health request");
    assert!(health.success);
    let version = client.request("version").await.expect("version request");
    assert!(version.success);
    let info = client.request("info").await.expect("info request");
    assert!(info.success);
    let shutdown = client.request("shutdown").await.expect("shutdown request");
    assert!(shutdown.success);
    let _ = tokio::time::timeout(std::time::Duration::from_secs(3), server).await;
}
