//! Docker integration tests.

use oxendock::docker::{DockerService, EngineKind, Transport};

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
    let Ok(service) = DockerService::connect() else {
        return;
    };

    let Ok(ping) = service.health_check().await else {
        return;
    };
    assert!(!ping.is_empty());

    let containers = service
        .client()
        .list_containers(None)
        .await
        .expect("Docker container list should succeed after ping");
    let _ = containers;

    let images = service
        .client()
        .list_images(None::<bollard::query_parameters::ListImagesOptions>)
        .await
        .expect("Docker image list should succeed after ping");
    let _ = images;

    let networks = service
        .client()
        .list_networks(None)
        .await
        .expect("Docker network list should succeed after ping");
    let _ = networks;
}
