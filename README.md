<div align="center">

<!-- Replace this path with the actual logo path in your repository -->
<img width="140" alt="oxendock-logo" src="https://github.com/user-attachments/assets/9f34cda5-f46d-49a4-a78d-e69e976b1392" />

# OxenDock

### Docker management. Reimagined in Rust.


A lightweight, native Docker management experience for Windows.

Built with **Rust · egui · Tokio · Bollard**

[![CI](https://github.com/repo-tech/oxendock/actions/workflows/ci.yml/badge.svg)](https://github.com/repo-tech/oxendock/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2024-orange.svg)](https://www.rust-lang.org/)
[![Version](https://img.shields.io/badge/version-0.3.2-blueviolet.svg)](CHANGELOG.md)
[![Platform](https://img.shields.io/badge/platform-Windows-0078D4.svg)](docs/DEVELOPMENT.md)
[![Release](https://img.shields.io/github/v/release/repo-tech/oxendock?include_prereleases)](https://github.com/repo-tech/oxendock/releases/latest)

[Download](https://github.com/repo-tech/oxendock/releases/latest) ·
[Features](#features) ·
[Architecture](#architecture) ·
[Roadmap](docs/ROADMAP.md) ·
[Report Bug](https://github.com/repo-tech/oxendock/issues)

<br/>

<img src="https://github.com/user-attachments/assets/fc5c164f-f493-48e8-9431-63fa8acd3896" alt="OxenDock Native Docker Management Dashboard" width="100%"/>

<br/>

**Native desktop. Asynchronous engine. Developer-first tooling.**

</div>

---

## What is OxenDock?

OxenDock is an open-source, native Docker management application for Windows, written in Rust.

It provides a graphical interface for managing Docker containers, images, networks, volumes, Compose projects and resource consumption without relying on Electron or WebView2.

Its architecture separates native UI rendering from asynchronous Docker operations, enabling responsive management workflows while background tasks execute independently.

OxenDock also integrates an optional AI assistant for container troubleshooting and debugging.

> **OxenDock is a Docker management client.**
> It connects to an existing Docker Engine rather than replacing the container runtime.

---

## Why OxenDock?

<table>
<tr>
<td width="50%">

### Native by design

Built directly in Rust with egui.

- No Electron
- No WebView2
- Native Windows executable
- GPU-accelerated rendering
- Immediate-mode GUI

</td>
<td width="50%">

### Asynchronous architecture

Powered by Tokio and Bollard.

- Non-blocking Docker operations
- Background worker execution
- Typed runtime commands
- Independent UI rendering
- Streaming events

</td>
</tr>
<tr>
<td width="50%">

### Developer-first workflows

Manage your infrastructure from one application.

- Containers
- Docker Compose
- Interactive terminal
- Live logs
- Resource monitoring
- Command palette

</td>
<td width="50%">

### Built-in intelligence

Optional AI-powered debugging.

- Local Ollama models
- OpenAI
- Anthropic
- Gemini
- Native SSE streaming
- Explicit action confirmations

</td>
</tr>
</table>

---

## Performance

OxenDock focuses on maintaining a small native application footprint without sacrificing functionality.

### v0.3.2 — Windows x64

| Metric | Measurement |
|:---|---:|
| Release executable | **8.13 MiB** |
| Executable size | 8,526,336 bytes |
| Private idle memory | **37.3 MiB** |
| Idle working set | 87.0 MiB |
| Cold window startup | **1.27 seconds** |
| Settled idle CPU | **0.56%** |
| Automated tests passing | **55** |
| Embedded WebView runtime | None |

### Measurement environment

- Native Windows x64 release executable
- Memory measured after 30 seconds of warm-up
- CPU sampled across five-second intervals
- Startup measured from process launch to main window handle
- Windows GNU x86-64 compilation target

> These figures represent the initial OxenDock v0.3.2 measurements in the tested environment. Actual resource consumption varies by hardware, active workloads, Docker connectivity and application usage.

---

## Features

### Container management

Manage the complete container lifecycle through a native interface.

- Create, start, stop and restart containers
- Pause and unpause execution
- Rename, remove, kill and prune containers
- Search, filter and sort
- Multi-selection and context menus
- Container state inspection
- Real-time operational feedback

### Deep container inspector

A dedicated nine-tab container inspection experience.

| Inspector | Functionality |
|---|---|
| Overview | Container metadata and runtime state |
| Logs | Live container log streaming |
| Inspect | Searchable JSON inspection |
| Terminal | Interactive Docker exec session |
| Statistics | CPU and memory sparklines |
| Environment | Environment variables |
| Ports | Port mappings |
| Mounts | Filesystem mounts |
| Networks | Network configuration |

### Docker Compose

Manage multi-container applications without leaving the desktop.

- Automatic Compose project detection
- YAML validation
- Start and stop services
- Rebuild services
- Pull project images
- Aggregated project logs
- Support for `docker compose` and `docker-compose`

### Images, volumes and networks

#### Images

- Docker Hub image search
- Layer-by-layer download progress
- Pull cancellation
- Image management and inspection

#### Volumes

- Volume inspection
- Volume management
- Unused volume cleanup

#### Networks

- Network inspection
- Network creation
- Custom IPAM subnet configuration
- Container network visibility

### Resource monitoring

OxenDock provides a dedicated native resource monitoring workspace.

- Live host CPU utilization
- Host memory consumption
- Disk usage
- OxenDock process footprint
- CPU and memory history
- Docker-managed storage statistics
- Per-container resource consumption
- Hardware information

Host monitoring is powered by `sysinfo`.

Docker-specific storage information is retrieved from the Docker Engine's `/system/df` endpoint.

### Oxen AI

**Optional AI-powered Docker troubleshooting.**

Oxen AI brings container debugging and operational assistance directly into the application.

Supported providers:

| Provider | Mode |
|---|---|
| Ollama | Local inference |
| OpenAI | Cloud API |
| Anthropic | Cloud API |
| Google Gemini | Cloud API |

Capabilities include:

- Container log analysis
- Error explanation
- Docker troubleshooting assistance
- Native server-sent event streaming
- Provider credential management
- Credential redaction
- Explicit confirmation before supported actions

AI functionality is optional and independent of core container management.

### Command center and navigation

- Keyboard-first navigation
- Global command palette
- Searchable application actions
- Quick access to management workflows
- Context-aware commands

### Native themes

Choose between four application themes:

- Midnight Slate
- Daylight Paper
- Slack Aubergine
- Pacific Ocean

---

## Architecture

OxenDock follows an event-driven architecture that separates native rendering from Docker Engine communication.

```text
 ┌─────────────────────────────────────┐
 │          Native Desktop GUI         │
 │                                     │
 │          Rust + egui                │
 │                                     │
 │    Immediate-mode rendering loop    │
 └──────────────────┬──────────────────┘
                    │
             Typed commands
                    │
                    ▼
 ┌─────────────────────────────────────┐
 │        Tokio Async Runtime          │
 │                                     │
 │       Background worker pool        │
 │                                     │
 │   Docker operations · Monitoring    │
 │   Event streaming · AI requests     │
 └───────────────┬─────────────────────┘
                 │
          Runtime events
                 │
                 └──────────────► Native GUI
```

### Engine integrations

```text
              Tokio Async Workers
                       │
        ┌──────────────┼──────────────┐
        │              │              │
        ▼              ▼              ▼
     Bollard         sysinfo       Oxen AI
        │              │              │
        ▼              ▼              ▼
 Docker Engine    Host Metrics    AI Providers
 Named Pipes      CPU/RAM/Disk    SSE Streaming
```

### Technology stack

| Component | Technology |
|---|---|
| Programming language | Rust |
| Native GUI | egui |
| Async runtime | Tokio |
| Docker Engine API | Bollard |
| System monitoring | sysinfo |
| Windows integration | Win32 APIs |
| Credential storage | Windows Credential Manager |
| IPC | Named pipes / Unix sockets |
| AI streaming | Server-Sent Events |
| Container runtime | Existing Docker Engine |

### Design principles

- Separate rendering from blocking operations.
- Communicate through typed commands and events.
- Keep Docker Engine interactions asynchronous.
- Avoid embedded browser runtimes.
- Preserve native platform integration.
- Keep optional integrations independent from core workflows.

> The architecture is designed to keep Docker Engine I/O outside the GUI rendering path. Individual operating-system or graphics operations can still affect responsiveness.

---

## OxenDock daemon and CLI

OxenDock includes an independent daemon foundation through `oxendockd`.

The daemon provides a local IPC-based service architecture for communicating through Windows named pipes or Unix sockets.

```text
 ┌──────────────┐      ┌──────────────┐
 │ OxenDock GUI │      │ OxenDock CLI │
 └──────┬───────┘      └──────┬───────┘
        │                    │
        └─────────┬──────────┘
                  │
             Local IPC
                  │
                  ▼
          ┌───────────────┐
          │   oxendockd   │
          │ Local Daemon  │
          └───────────────┘
```

The daemon architecture establishes a foundation for independent local service execution and future management workflows.

For available CLI commands, consult the current CLI help and project documentation.

---

## Installation

### Requirements

- Windows x64
- A running Docker Engine or Docker Desktop
- Access to the configured Docker endpoint

OxenDock automatically attempts to connect through the Windows Docker named pipe:

```text
//./pipe/docker_engine
```

Additional endpoint configurations are available for supported environments.

### Option 1 — Windows installer

**Recommended for most users.**

1. Open the [latest GitHub release](https://github.com/repo-tech/oxendock/releases/latest).
2. Download the Windows installer:

   ```text
   OxenDock-Setup-v0.3.2-x64.msi
   ```

   Or download the standalone executable:

   ```text
   OxenDock-v0.3.2-windows-x86_64.exe
   ```

3. Verify the accompanying SHA-256 checksum.
4. Ensure your Docker Engine is running.
5. Launch OxenDock.

> Windows SmartScreen may display a warning for unsigned or newly distributed open-source binaries. Always verify release checksums before installation.

### Option 2 — Build from source

Install Rust and the required Windows build dependencies.

```powershell
git clone https://github.com/repo-tech/oxendock.git

cd oxendock

cargo run --release
```

### Option 3 — Winget

A Winget manifest is prepared for future distribution.

Once the package is published and available in the Winget repository, installation can use:

```powershell
winget install --exact --id RepoTech.OxenDock --source winget
```

> Winget availability depends on package publication and approval. Use GitHub Releases until the package is publicly available.

---

## Development

Clone the repository:

```powershell
git clone https://github.com/repo-tech/oxendock.git

cd oxendock
```

Run the application:

```powershell
cargo run
```

Build an optimized release:

```powershell
cargo build --release
```

### Quality checks

```powershell
# Formatting
cargo fmt --all -- --check

# Compilation
cargo check

# Automated tests
cargo test

# Linting
cargo clippy --all-targets --all-features -- -D warnings

# Release build
cargo build --release
```

OxenDock's reported v0.3.2 test suite includes **55 passing automated tests** covering areas such as application logic, daemon IPC, credential storage and Docker-related probes.

See the following documentation:

- [Development Guide](docs/DEVELOPMENT.md)
- [Testing Guide](docs/TESTING.md)
- [Troubleshooting](docs/troubleshooting.md)
- [Roadmap](docs/ROADMAP.md)
- [Contributing Guide](CONTRIBUTING.md)

---

## Security and privacy

OxenDock uses native Windows credential management for sensitive provider and registry credentials.

### Security model

- Windows Credential Manager integration through `advapi32`
- Registry credential protection
- AI provider key protection
- Credential redaction
- Explicit action confirmation
- Local UI preference storage
- Optional external AI provider integration

Registry passwords and AI provider keys are stored through the operating-system credential store rather than ordinary plaintext application configuration.

When using cloud AI providers, relevant requests may be transmitted to the selected provider. Local Ollama integration provides an alternative for supported local workflows.

Docker Engine access remains subject to the permissions of the configured Docker endpoint.

To report a vulnerability, follow [SECURITY.md](SECURITY.md).

---

## Roadmap

OxenDock is under active development.

Areas of continued development include:

- Standalone WSL2 runtime support
- OCI runtime integration
- Extended daemon capabilities
- Native Windows distribution improvements
- Additional performance optimizations
- Expanded container management workflows

Standalone runtime functionality is not currently a replacement for an active Docker Engine.

See the [official roadmap](docs/ROADMAP.md) for current development plans.

---

## Contributing

Contributions, bug reports, feature requests and architecture discussions are welcome.

If you are interested in:

- Rust systems programming
- Native desktop applications
- Docker Engine integration
- Asynchronous runtime architecture
- Developer tooling
- Windows platform integration

consider opening an issue or submitting a pull request.

Please read [CONTRIBUTING.md](CONTRIBUTING.md) before contributing.

---

## License

OxenDock is licensed under the [MIT License](LICENSE).

Copyright © 2026 [Himanshu Gupta](https://github.com/repo-tech).

---

<div align="center">

<img src="assets/oxendock-logo.png" alt="OxenDock" width="72"/>

### Built in Rust. Designed for developers.

**OxenDock — Docker management, without the browser.**

[GitHub](https://github.com/repo-tech/oxendock) ·
[Releases](https://github.com/repo-tech/oxendock/releases) ·
[Issues](https://github.com/repo-tech/oxendock/issues)

</div>
