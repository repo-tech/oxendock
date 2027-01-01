// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

use oxendock::daemon::{DaemonConfig, transport};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let config = DaemonConfig::from_environment()
        .map_err(|error| anyhow::anyhow!("configuration error: {error}"))?;
    tracing::info!(
        daemon = %config.name,
        version = %config.version,
        transport = config.transport.label(),
        endpoint = %config.endpoint,
        "starting oxendockd"
    );
    transport::serve(config)
        .await
        .map_err(|error| anyhow::anyhow!(error))
}
