// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

use clap::{Parser, Subcommand};
use oxendock::daemon::{DaemonClient, DaemonConfig};

#[derive(Parser)]
#[command(name = "oxendock", version, about = "OxenDock command-line interface")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Manage the OxenDock daemon
    Daemon {
        #[command(subcommand)]
        action: DaemonAction,
    },
    /// Print OxenDock version information
    Version,
    /// Print daemon information
    Info,
}

#[derive(Subcommand)]
enum DaemonAction {
    /// Start the daemon in the foreground or from this process
    Start,
    /// Stop the running daemon
    Stop,
    /// Query daemon health
    Status,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let config = DaemonConfig::from_environment()
        .map_err(|error| anyhow::anyhow!("configuration error: {error}"))?;
    let client = DaemonClient::new(config.clone());

    match cli.command {
        Commands::Daemon { action } => match action {
            DaemonAction::Start => match client.request("health").await {
                Ok(response) if response.success => {
                    println!("OxenDock daemon is already running");
                    Ok(())
                }
                _ => start_daemon(&config).await,
            },
            DaemonAction::Stop => match client.request("shutdown").await {
                Ok(response) if response.success => {
                    println!("OxenDock daemon shutdown accepted");
                    Ok(())
                }
                Ok(response) => Err(anyhow::anyhow!(response_error(&response))),
                Err(error) => Err(anyhow::anyhow!(error)),
            },
            DaemonAction::Status => match client.request("health").await {
                Ok(response) if response.success => {
                    println!("{}", serde_json::to_string_pretty(&response.result)?);
                    Ok(())
                }
                Ok(response) => Err(anyhow::anyhow!(response_error(&response))),
                Err(error) => Err(anyhow::anyhow!(error)),
            },
        },
        Commands::Version => match client.request("version").await {
            Ok(response) if response.success => {
                println!("{}", serde_json::to_string_pretty(&response.result)?);
                Ok(())
            }
            Ok(response) => Err(anyhow::anyhow!(response_error(&response))),
            Err(error) => Err(anyhow::anyhow!(error)),
        },
        Commands::Info => match client.request("info").await {
            Ok(response) if response.success => {
                println!("{}", serde_json::to_string_pretty(&response.result)?);
                Ok(())
            }
            Ok(response) => Err(anyhow::anyhow!(response_error(&response))),
            Err(error) => Err(anyhow::anyhow!(error)),
        },
    }
}

async fn start_daemon(config: &DaemonConfig) -> anyhow::Result<()> {
    let daemon_path = daemon_executable_path();
    let mut command = std::process::Command::new(&daemon_path);
    command.env(
        "OXENDOCK_IPC_TRANSPORT",
        ipc_transport_name(config.transport),
    );
    command.env("OXENDOCK_IPC_ENDPOINT", &config.endpoint);
    command.env("OXENDOCK_DATA_DIR", &config.data_dir);
    command.env("OXENDOCK_LOG_LEVEL", &config.log_level);
    command.env(
        "OXENDOCK_REQUEST_TIMEOUT_MS",
        config.request_timeout_ms.to_string(),
    );
    command.env(
        "OXENDOCK_SHUTDOWN_TIMEOUT_MS",
        config.shutdown_timeout_ms.to_string(),
    );
    command.stdin(std::process::Stdio::null());
    command.stdout(std::process::Stdio::null());
    command.stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
        .spawn()
        .map_err(|error| anyhow::anyhow!("could not start {}: {error}", daemon_path.display()))?;

    let client = DaemonClient::new(config.clone());
    for _ in 0..30 {
        if let Ok(response) = client.request("health").await
            && response.success
        {
            println!("OxenDock daemon started");
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err(anyhow::anyhow!(
        "daemon process started but did not become healthy"
    ))
}

fn daemon_executable_path() -> std::path::PathBuf {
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

fn ipc_transport_name(transport: oxendock::daemon::IpcTransport) -> &'static str {
    match transport {
        oxendock::daemon::IpcTransport::NamedPipe => "named-pipe",
        oxendock::daemon::IpcTransport::UnixSocket => "unix-socket",
    }
}

fn response_error(response: &oxendock::daemon::DaemonResponse) -> String {
    response
        .error
        .as_ref()
        .map(|error| format!("{}: {}", error.code, error.message))
        .unwrap_or_else(|| "daemon request failed".into())
}
