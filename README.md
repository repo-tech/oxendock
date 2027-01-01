<!--
Copyright © 2026-2027 OxenDock
Created by Himanshu Gupta (Repo-Tech).
Licensed under the MIT License. See LICENSE.
-->

# OxenDock

<p align="center">
  <img width="140" alt="OxenDock logo" src="https://github.com/user-attachments/assets/9f34cda5-f46d-49a4-a78d-e69e976b1392" />
</p>

### A native Windows container management platform

[![CI](https://github.com/repo-tech/oxendock/actions/workflows/ci.yml/badge.svg)](https://github.com/repo-tech/oxendock/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust 1.98](https://img.shields.io/badge/Rust-1.98-orange.svg)](https://www.rust-lang.org/)
[![Platform: Windows x64](https://img.shields.io/badge/platform-Windows%20x64-0078D4.svg)](docs/INSTALLATION.md)
[![Version](https://img.shields.io/badge/version-0.3.2-blueviolet.svg)](CHANGELOG.md)
[![GitHub release](https://img.shields.io/github/v/release/repo-tech/oxendock)](https://github.com/repo-tech/oxendock/releases)

Manage containers, images, networks, volumes, logs, and interactive terminals through a native Rust desktop experience. OxenDock is built for developers who want a focused, lightweight, and transparent way to work with Docker infrastructure.

**OxenDock is a Docker Engine client. It does not bundle or independently run Docker Engine.** On Windows it connects to an available Engine, commonly the one provided by Docker Desktop.

[Releases](https://github.com/repo-tech/oxendock/releases) · [Documentation](docs/ARCHITECTURE.md) · [Testing guide](docs/TESTING.md) · [Report a vulnerability](SECURITY.md)

OxenDock follows an Open-Core direction: essential local container operations are intended to remain free. Pro, Team, and Enterprise ideas and indicative pricing are proposals only, not available plans. See the [business model](docs/business-model.md) and [editions page](docs/pricing/index.html).

<p align="center">
  <img src="https://github.com/user-attachments/assets/fc5c164f-f493-48e8-9431-63fa8acd3896" alt="OxenDock native Docker management dashboard" width="100%" />
</p>

## About OxenDock

OxenDock brings common Docker workflows into a native Windows application. It uses Rust with egui and eframe for the desktop interface, Tokio for asynchronous work, and Bollard for Docker Engine API requests. This keeps the UI responsive while Docker operations run in the background.

The application also includes a separate local daemon and command-line client for OxenDock IPC features. That daemon is not the Docker backend and does not execute containers. The Docker Engine remains an external service.

## Created by Himanshu Gupta — Repo-Tech

OxenDock is an independent open-source project created by Himanshu Gupta under Repo-Tech. Its technical direction is a native Windows Docker management client with explicit runtime boundaries, visible errors, and no bundled browser runtime.

## Capabilities

| Area | Available functionality |
|---|---|
| Engine connection | Windows named-pipe discovery, custom endpoints, health checks, diagnostics, and bounded automatic reconnect requests |
| Containers | List, create, inspect, start, stop, restart, pause, unpause, kill, rename, remove, and prune |
| Logs | Live stdout/stderr, filtering, bounded local history, replay filtering after reattachment, and copy of visible logs |
| Terminal | Interactive Docker exec with PTY resize; a shell session is invalidated after an Engine connection change and must be started again |
| Images | List, inspect, history, pull with layer progress, push, tag, remove, and prune |
| Volumes and networks | List, inspect, create, remove, prune, and supported container mount or network operations |
| Compose | Detect Docker Compose, discover projects, validate files, and run supported Compose actions through the installed Compose command |
| Monitoring | Host metrics, Docker storage summary, and per-container resource statistics |
| Registries | Registry profiles with credentials stored in the operating system credential store where supported |
| Oxen AI (optional) | Streaming integrations for Ollama, OpenAI, Anthropic, and Gemini; credentials use OS storage where supported |
| CLI and daemon | `oxendock` CLI and `oxendockd` local IPC service for daemon health, version, info, and shutdown operations |

Docker workflows require a reachable Docker Engine. The current release does not provide an independent OCI runtime, WSL2-hosted OxenDock Engine, or Docker-compatible server.

## Architecture

```mermaid
flowchart LR
    subgraph Desktop[OxenDock on Windows]
        UI[egui / eframe UI]
        Actor[Tokio runtime actor]
        Bollard[Bollard Docker client]
        CLI[oxendock CLI]
        IPC[OxenDock IPC client]
        UI --> Actor --> Bollard
        UI --> IPC
        CLI --> IPC
    end
    Engine[Existing Docker Engine<br/>Docker Desktop or another endpoint]
    Daemon[oxendockd local IPC service]
    Bollard -->|named pipe or configured endpoint| Engine
    IPC -->|named pipe or Unix socket| Daemon
```

The runtime actor owns Docker client creation and replacement. Automatic reconnect requests share its bounded 2, 4, 8, 16, then 30 second backoff; an explicit user Connect request bypasses that gate. Log subscriptions use the actor's published Engine generation, discard stale output, and are capped at eight active subscriptions. A subscription stops when its container is stopped or removed. The details and current live-test limitation are in the [testing guide](docs/TESTING.md).

The `oxendockd` process is a distinct local IPC service. It is not in the Docker request path and does not host the Docker Engine.

## System requirements

- Windows 10 or Windows 11, 64-bit.
- A reachable Docker Engine for container, image, volume, and network operations. Docker Desktop with Linux containers is the primary Windows workflow.
- For source builds, Rust `1.98.0` from the repository toolchain pin.
- For the verified local GNU Windows build, `x86_64-pc-windows-gnu` and MinGW-w64 GCC/linker are required.
- OxenDock does not bundle a VM, WSL2 distribution, Docker Engine, Electron, or WebView runtime.

## Install

Download the Windows installer or executable from [GitHub Releases](https://github.com/repo-tech/oxendock/releases). The release workflow names the artifacts `OxenDock-Setup-v<version>-x64.msi` and `OxenDock-v<version>-windows-x86_64.exe`; verify the published checksum when provided.

After installation, start Docker Desktop or another supported Engine endpoint, wait for it to become ready, and open OxenDock. If the Engine is unavailable, the Engine diagnostics panel shows the connection result and available actions. See [installation instructions](docs/INSTALLATION.md) and [troubleshooting](docs/troubleshooting.md).

## Build from source

```powershell
git clone https://github.com/repo-tech/oxendock.git
cd oxendock

# Use the pinned GNU toolchain and target explicitly.
cargo +1.98.0-x86_64-pc-windows-gnu check --target x86_64-pc-windows-gnu
cargo +1.98.0-x86_64-pc-windows-gnu run --release --target x86_64-pc-windows-gnu --bin oxendock-desktop
```

For the full test, Clippy, and release commands, see [docs/TESTING.md](docs/TESTING.md). The GNU target requires a working MinGW-w64 toolchain; Rust compilation alone does not establish Docker Desktop integration.

## Performance and transparency

Measurements below describe the OxenDock GUI process only. The Docker Engine and any Docker Desktop / WSL2 backend run separately and use their own memory allocation.

| Measurement | Recorded value | Scope |
|---|---:|---|
| GUI executable | 8,687,104 bytes (about 8.29 MiB) | GNU release artifact built from the current working tree on 2027-01-01 |
| GUI private bytes at idle | 36.7 MiB | Single 20-second sample of the current GNU release executable with Docker Engine unavailable |
| GUI CPU while idle | 0.75 CPU seconds over 20 seconds (3.75% of one logical core) | Same single process sample; not a repeatable benchmark |
| GUI startup | 1.27 seconds | Earlier single launch to a nonzero window handle; not a repeatable benchmark |
| GUI active-stream memory | Not established | No repeatable current-source streaming benchmark is recorded |
| Docker Engine / WSL2 memory | Separate | Owned by the Engine/backend, not OxenDock.exe |

These figures are single-process observations, not a performance comparison or a benchmark guarantee. No active-stream memory or CPU sample was possible because Docker Engine was unavailable. OxenDock does not bundle a VM or Electron.

## Security and privacy

Registry and AI credentials use operating-system credential storage on supported platforms; profile metadata is stored separately. Docker Engine authentication remains under Docker Desktop or the configured Engine endpoint. OxenDock redacts credential material from supported diagnostics and does not claim that every external Docker or AI provider is private by default.

For vulnerability reports, follow [SECURITY.md](SECURITY.md). Do not include credentials or unredacted sensitive logs in public issues.

## Roadmap

**Current:** native Windows Docker Engine management client, local OxenDock IPC daemon and CLI, and the documented container, image, network, volume, Compose, terminal, and monitoring workflows.

**Under validation:** reliable live recovery against Docker Desktop restarts, broader Windows runtime lifecycle testing, and repeatable performance measurements.

**Longer term:** explore WSL2 integration and independent Linux/OCI infrastructure. These are future directions; OxenDock does not currently replace Docker Engine.

See [docs/ROADMAP.md](docs/ROADMAP.md) for project planning.

## Editions

Community remains free for essential local container workflows. Proposed Pro, Team, and Enterprise features are not implemented or available for purchase. OxenDock has no billing or subscription system. See [docs/business-model.md](docs/business-model.md) for boundaries and indicative pricing.

## Contributing

Bug reports, focused pull requests, and documentation improvements are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md), and run the quality gates in the [testing guide](docs/TESTING.md). Please preserve unrelated work and never commit credentials, private configuration, or generated build output.

## License and attribution

OxenDock is distributed under the [MIT License](LICENSE).

**OxenDock is an independent open-source project created by Himanshu Gupta under Repo-Tech.**
