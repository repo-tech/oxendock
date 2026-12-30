# OxenDock

[![CI](https://github.com/repo-tech/oxendock/actions/workflows/ci.yml/badge.svg)](https://github.com/repo-tech/oxendock/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2024-orange.svg)](https://www.rust-lang.org/)
[![Version](https://img.shields.io/badge/version-0.3.0-blueviolet.svg)](CHANGELOG.md)
[![Platform](https://img.shields.io/badge/platform-Windows-0078D4.svg)](docs/DEVELOPMENT.md)
[![GitHub Release](https://img.shields.io/github/v/release/repo-tech/oxendock?include_prereleases&sort=semver)](https://github.com/repo-tech/oxendock/releases/latest)

**OxenDock** is a lightweight, native Windows desktop application for Docker container management. It is built with Rust, egui, and Tokio to provide a fast, minimal-footprint alternative to browser-heavy container-management tools.

> Release version: **0.3.0**
>
> OxenDock is under active development. Docker Desktop is recommended on Windows;
> live Engine compatibility is verified against the Docker Engine API.

## Download OxenDock

| Channel | Version | Download |
|---|---|---|
| Latest release | `v0.3.0` | [GitHub Releases](https://github.com/repo-tech/oxendock/releases/latest) |
| Windows Package Manager | `v0.2.0` | Manifest prepared; submission to the Winget community repository is pending |
| Source | `main` | [Download ZIP](https://github.com/repo-tech/oxendock/archive/refs/heads/main.zip) |

### Winget

The Winget manifest is prepared and validated. It becomes available only after the
manifest pull request is submitted to and merged in the Microsoft `winget-pkgs` repository.

```powershell
winget install --exact --id RepoTech.OxenDock --source winget
```

Upgrade an existing installation:

```powershell
winget upgrade --exact --id RepoTech.OxenDock --source winget
```

### Direct download

1. Open the latest GitHub release.
2. Download `OxenDock-Setup-v0.3.0-x64.msi` (or `OxenDock-v0.3.0-windows-x86_64.exe`).
3. Verify the accompanying `.sha256` file.
4. Run OxenDock on Windows 10 or Windows 11 (64-bit).
5. Install or start Docker Desktop, then click **Retry connection** in OxenDock.

> Windows SmartScreen may show an unsigned-binary warning until OxenDock is digitally signed.

## What OxenDock Provides

| Dashboard | Containers | Images & Networks |
|---|---|---|
| Live engine and host metrics | Lifecycle controls and logs | Local inventory and pull operations |
| Real Docker connection state | Container inspect and status | Network attach and detach |

## Highlights

- Native Rust desktop application with egui
- Docker Desktop integration through Bollard 0.22
- Windows named-pipe and HTTP/TCP engine discovery
- Automatic Docker connection and engine health checks
- Container list with start, stop, restart, pause, unpause, inspect, logs, and remove actions
- Local image list and Docker image pull progress
- Docker network list plus container connect/disconnect operations
- Container details and recent log viewer
- Dashboard engine, container, image, storage, and host metrics
- Real host disk usage from sysinfo
- Async Tokio runtime; UI remains responsive
- JSON application settings
- Friendly loading, disconnected, and error states
- No simulated containers, images, networks, or disk metrics
- Independent `oxendockd` daemon with health/version/info/shutdown protocol
- Platform-native named-pipe and Unix socket IPC foundation
- `oxendock` CLI for daemon start, status, stop, version, and info

## Docker Requirements

OxenDock uses the Docker Engine API. Docker Desktop is recommended on Windows.

- Install Docker Desktop, or start an existing installation.
- Enable the Docker Engine and wait until Docker Desktop reports it is running.
- OxenDock connects using Docker's Windows named pipe.
- Docker Engine must be running before container or image operations can succeed.

OxenDock includes UI actions to start Docker Desktop or launch Docker Desktop installation through `winget` when Docker Desktop is missing.

```powershell
winget install --exact --id Docker.DockerDesktop
```

## Getting Started

### Prerequisites

- Windows 10 or Windows 11
- Docker Desktop for Windows
- Rust 1.85 or newer
- Git

### Run from Source

```powershell
git clone https://github.com/repo-tech/oxendock.git
cd oxendock
cargo run --release
```

### Build Release Binary

```powershell
cargo build --release
.\target\release\oxendock.exe
```

The release profile is configured for a small native binary; it does not require a WebView or browser runtime.

## Features

| Area | Status | Details |
|---|---|---|
| Docker connection | Implemented | Active Docker context, Windows named pipe (`//./pipe/...`), Unix socket, HTTP/TCP, custom endpoint, latency, auto-reconnect backoff |
| Engine health & Diagnostics | Implemented | Independent Engine & Daemon probes, Compose detection, credential store status, structured error diagnostics, report copy |
| Containers | Implemented | List, create, start, stop, restart, pause, unpause, kill, rename, remove, prune, search/filter/sort, multi-select, context menus |
| Container details | Implemented | 9 tabs: Overview, Live Logs, Inspect (searchable JSON), Interactive Terminal (Docker Exec), Stats + sparklines, Environment, Ports, Mounts, Networks |
| Images | Implemented | List, filter, multi-tag display, pull with real per-layer progress & cancel, push, tag, inspect, layers/history, remove, prune |
| Volumes | Implemented | List, search, unused filter, create, inspect, remove, prune, container mount cross-referencing |
| Networks | Implemented | List, search, create with IPAM subnet/gateway, inspect, connect/disconnect container picker, remove, prune |
| Docker Compose | Implemented | Auto-detect `docker compose` / `docker-compose`, project discovery, YAML validate/up/start/stop/restart/rebuild/pull/down/logs |
| Registries | Implemented | Docker Hub & custom registry profiles; Windows Credential Manager secure storage via native `advapi32` (never plaintext/logged) |
| Cloud Hub | Implemented | Real Docker Hub search via Docker Engine `/images/search` API with one-click pull |
| Resource Monitor | Implemented | Persistent `sysinfo` host CPU/RAM/Disk, OxenDock process footprint, Docker `/system/df` storage (strictly separated), per-container live stats |
| Oxen AI (optional) | Implemented | Local Ollama, OpenAI, Anthropic, Gemini native SSE, custom endpoints; OS credential storage with key redaction; hardened streaming; atomic `v1` conversation history with stream-locked switching; explicit confirmation for proposed actions |
| Settings | Implemented | Midnight Slate (Dark), Daylight Paper (Light), Slack Aubergine, and Pacific Ocean themes, custom Docker endpoint, default shell, polling interval, auto-reconnect, collapsible sidebar |

### Runtime Boundary

OxenDock 0.3.0 manages an existing Docker Engine through Bollard; it is not a
replacement Docker Engine or an independent OCI runtime. The `oxendockd` process
provides a separate local IPC service, not an OCI runtime. A WSL2 backend,
Linux-native kernel runtime, OCI image engine, and Docker-compatible API server
remain future work documented in [ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Project Structure

```text
src/
  app.rs                 egui application shell
  docker/                Docker service and engine transport
  runtime/               Tokio command/event executor
  state/                 Navigation, settings, and live data state
  system/                Host disk and system information
  ui/                    Native pages and theme
tests/
  architecture_tests.rs   Architecture and state coverage
  docker_integration.rs   Docker probe and graceful daemon skip
  state_tests.rs          Settings and state coverage
docs/                     Development, testing, roadmap, and release docs
```

## How OxenDock Works

OxenDock keeps the egui render thread independent from engine operations:

1. The UI sends typed commands through a Tokio channel.
2. The background runtime initializes a Bollard Docker client.
3. Windows named-pipe discovery prefers Docker Desktop's local engine.
4. Docker operations execute asynchronously and return typed events.
5. The UI state updates only from runtime events.
6. Loading, disconnected, success, and error states remain visible in the interface.

This architecture avoids UI freezing and keeps Docker API failures explicit.

## Performance and test snapshot

The following Windows x86-64 measurements are a development snapshot, not a
before/after comparison. The executable size is from the latest build; the
startup and resource samples predate the latest AI stream-parser changes.
The earlier 5.13 MB / 14-test figures were not measured on the same source
revision and are not comparable.

| Metric | Measurement | Method and limitations |
|---|---:|---|
| Release executable | 8,526,336 bytes (8.13 MiB) | Windows GNU x86-64 binary |
| Workspace tests | 55 passed | `cargo test` on Windows (unit, architecture, credential store, daemon IPC, state, Docker integration) |
| Startup to window | 1.27 s | Single process launch to a nonzero main-window handle |
| Settled idle CPU | 0.56% | Six 5 s intervals after 30 s warm-up; one separate sample measured 18.71%, so this is not yet stable |
| Working set / private bytes | 87.0 / 37.3 MiB | Point-in-time at the end of the repeated 30 s idle sample |
| UI responsiveness / streaming memory | Not measured | No repeatable interaction or streaming workload benchmark yet |

No prior CPU, memory, or startup baseline is available, and the idle CPU samples
vary substantially, so these numbers do not demonstrate an improvement. See
[the engineering checklist](docs/ENGINEERING_CHECKLIST.md) for remaining
verification and release work. Container operation latency depends on Docker
Desktop, the local engine, disk speed, image size, and network speed.

## Development

```powershell
cargo fmt --all -- --check
cargo check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo build --release
```

See [Development Guide](docs/DEVELOPMENT.md), [Testing Guide](docs/TESTING.md), [Troubleshooting](docs/troubleshooting.md), [Rux Integration Spec (Future Work)](docs/rux-integration.md), [Contributing Guide](CONTRIBUTING.md), and [Roadmap](docs/ROADMAP.md).

## GitHub Actions

The CI workflow runs on `windows-latest` for:

- Rust formatting
- Cargo compilation
- Unit and integration tests
- Strict Clippy
- Windows release build

The Docker daemon probe skips gracefully when Docker is unavailable in a hosted runner or local test environment.

## Security

OxenDock stores only application preferences and never stores Docker credentials itself. Docker authentication remains under Docker Desktop or Docker Engine control.

Report security concerns privately by following [SECURITY.md](SECURITY.md).

## Contributing

Contributions are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) before opening an issue or pull request.

Use Conventional Commits, keep changes focused, preserve unrelated work, and run the complete quality gate before submission.

## License

OxenDock is licensed under the [MIT License](LICENSE).

Copyright (c) 2026 Himanshu Gupta
