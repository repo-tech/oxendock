<div align="center">

<img width="140" alt="oxendock-logo" src="https://github.com/user-attachments/assets/9f34cda5-f46d-49a4-a78d-e69e976b1392" />

# OxenDock

### Lightweight Open-Source Docker Desktop Alternative for Windows (Built in Pure Rust).

A fast, native Docker management experience for Windows—built with **Rust · egui · Tokio · Bollard** (zero Electron, zero WebView2).

[![CI](https://github.com/repo-tech/oxendock/actions/workflows/ci.yml/badge.svg)](https://github.com/repo-tech/oxendock/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2024-orange.svg)](https://www.rust-lang.org/)
[![Version](https://img.shields.io/badge/version-0.3.2-blueviolet.svg)](CHANGELOG.md)
[![Platform](https://img.shields.io/badge/platform-Windows-0078D4.svg)](docs/DEVELOPMENT.md)
[![Release](https://img.shields.io/github/v/release/repo-tech/oxendock?include_prereleases)](https://github.com/repo-tech/oxendock/releases/latest)
[![100% Rust](https://img.shields.io/badge/Rust-100%25-CE422B?logo=rust&logoColor=white)](https://github.com/repo-tech/oxendock)

[Download (.msi / .exe)](https://github.com/repo-tech/oxendock/releases/latest) ·
[How It Compares](#how-oxendock-compares) ·
[Features](#features) ·
[Architecture](#architecture) ·
[Roadmap](docs/ROADMAP.md) ·
[Report Bug](https://github.com/repo-tech/oxendock/issues)

<br/>

<video src="https://github.com/user-attachments/assets/b16c615b-b936-4bd7-b18e-6bc6cd2494d1" width="320" autoplay loop muted playsinline></video>

<br/>

<img src="https://github.com/user-attachments/assets/fc5c164f-f493-48e8-9431-63fa8acd3896" alt="OxenDock Native Docker Management Dashboard" width="100%"/>

<br/>

**Native desktop. Asynchronous engine. Developer-first tooling.**

</div>

---

## What is OxenDock?

Most container desktop tools bundle an entire browser runtime that consumes gigabytes of RAM just to list containers and stream logs. **OxenDock** is an open-source, native Windows desktop GUI for Docker Engine written in pure Rust (`egui` + `Tokio` + `Bollard`).

It connects directly over Windows named pipes (`//./pipe/docker_engine`) or custom HTTP/TCP endpoints, keeping UI rendering completely decoupled from background Docker I/O while integrating an optional, zero-login AI assistant (**Oxen AI**) for container debugging.

> **Runtime Scope:** OxenDock `v0.3.2` acts as a high-speed native client and local IPC daemon (`oxendockd`) for an active Docker Engine via Bollard. Standalone WSL2/OCI runtime support is tracked on the [Roadmap](docs/ROADMAP.md).

---

## How OxenDock Compares

| Feature / Metric | **OxenDock (`v0.3.2`)** | **Docker Desktop** | **Podman Desktop** |
| :--- | :--- | :--- | :--- |
| **UI Technology** | **Pure Rust (`egui`, GPU-accelerated)** | Electron (Chromium) | Electron (Chromium) |
| **Installer / Binary Size** | **~8.13 MiB** | ~500+ MB | ~130+ MB |
| **UI Idle RAM Footprint** | **~37.3 MiB private** (`87.0 MiB` working set) | ~800 MB – 2+ GB | ~300 – 600 MB |
| **Cold Window Startup** | **~1.27 seconds** | 8 – 20+ seconds | 5 – 12 seconds |
| **Cloud Account Required** | **No (100% local & offline)** | Required for AI & hub features | Optional |
| **Built-in AI Diagnostics** | **Yes — Ollama (local), Gemini, OpenAI, Anthropic** | Cloud-only (Gordon, login required) | External extensions |
| **Credential Storage** | **Native Windows Credential Manager (`advapi32`)** | Docker credential helpers | OS / extension stores |
| **License & Pricing** | **MIT (100% Free & Open-Source)** | Proprietary (Paid for larger orgs) | Apache-2.0 (Open-Source) |

---

## Why OxenDock?

<table>
<tr>
<td width="50%">

### Native by design

Built directly in Rust with `egui`.

- Zero Electron or WebView2 runtime
- **8.13 MiB** native Windows executable
- **37.3 MiB** private idle memory
- GPU-accelerated immediate-mode GUI

</td>
<td width="50%">

### Asynchronous architecture

Powered by `Tokio` and `Bollard`.

- Non-blocking Docker API operations
- Dedicated background worker pool
- Typed runtime commands & events
- Zero UI freezes during image pulls

</td>
</tr>
<tr>
<td width="50%">

### Developer-first workflows

Manage your entire local stack in one place.

- Full container lifecycle & bulk actions
- 9-tab inspector + interactive `docker exec`
- Docker Compose YAML validation & stack controls
- Live host & per-container resource monitor

</td>
<td width="50%">

### Built-in Oxen AI

Optional AI-powered container debugging.

- **Local Ollama** (100% offline) + OpenAI, Anthropic, Gemini
- Native SSE streaming with key redaction
- Windows Credential Manager (`advapi32`) storage
- Explicit user confirmation before actions

</td>
</tr>
</table>

---

## Performance Snapshot (`v0.3.2` Windows x64)

| Metric | Measurement | Details |
| :--- | ---: | :--- |
| **Release Executable** | **8.13 MiB** | `8,526,336` bytes (Windows GNU x86-64 native binary) |
| **Private Idle Memory** | **37.3 MiB** | `87.0 MiB` working set after 30s warm-up |
| **Cold Window Startup** | **1.27 seconds** | Process launch to main window handle |
| **Settled Idle CPU** | **0.56%** | Measured across 5-second intervals |
| **Automated Test Suite** | **55 passing** | Unit, daemon IPC, credential store & Docker probes |
| **Embedded WebView** | **None** | Zero browser dependencies |

---

## Features

### Container management

Manage the complete container lifecycle through a native interface.

- Create, start, stop, and restart containers
- Pause and unpause execution
- Rename, remove, kill, and prune containers
- Search, filter, sort, multi-select, and context menus

### Deep container inspector

A dedicated nine-tab container inspection experience.

| Inspector | Functionality |
| :--- | :--- |
| **Overview** | Container metadata and runtime state |
| **Logs** | Live container log streaming |
| **Inspect** | Searchable JSON inspection |
| **Terminal** | Interactive `docker exec` session |
| **Statistics** | Real-time CPU and memory sparklines |
| **Environment** | Environment variables |
| **Ports** | Port mappings |
| **Mounts** | Filesystem mounts |
| **Networks** | Network configuration |

### Docker Compose

Manage multi-container applications without leaving the desktop.

- Automatic Compose project detection (`docker compose` & `docker-compose`)
- YAML validation, `up`, `down`, `rebuild`, `pull`, and aggregated service logs

### Images, volumes, and networks

- **Images:** Docker Hub search, layer-by-layer download progress with cancel, tag, push, and prune
- **Volumes:** Inspection, container mount cross-referencing, and unused volume cleanup
- **Networks:** Inspection, custom IPAM subnet creation, and container attach/detach

### Resource monitoring & Oxen AI

- **Resource Monitor:** Live host CPU/RAM/Disk (`sysinfo`), OxenDock footprint, and Docker `/system/df` breakdown
- **Oxen AI:** Container log analysis and error troubleshooting using **Ollama (local), Gemini, OpenAI, or Anthropic** with native SSE streaming and OS credential encryption

### Command center & native themes

- Global keyboard-first command palette
- Four built-in themes: **Midnight Slate**, **Daylight Paper**, **Slack Aubergine**, and **Pacific Ocean**

---

## Architecture

OxenDock separates native `egui` rendering from asynchronous Docker Engine communication:

```text
 ┌─────────────────────────────────────┐
 │          Native Desktop GUI         │
 │             Rust + egui             │
 │    Immediate-mode rendering loop    │
 └──────────────────┬──────────────────┘
                    │ Typed commands
                    ▼
 ┌─────────────────────────────────────┐
 │        Tokio Async Runtime          │
 │       Background worker pool        │
 │   Docker operations · Monitoring    │
 │   Event streaming · AI requests     │
 └───────────────┬─────────────────────┘
                 │ Runtime events
                 └──────────────► Native GUI
```

### Daemon & CLI (`oxendockd` / `oxendock`)

OxenDock also includes an independent local daemon foundation (`oxendockd`) communicating over Windows named pipes or Unix sockets for CLI health, status, and lifecycle control.

---

## Installation

### Requirements

- Windows 10 or Windows 11 (x64)
- A running Docker Engine or Docker Desktop (`//./pipe/docker_engine`)

### Option 1 — Windows Installer (Recommended)

1. Open the [latest GitHub release](https://github.com/repo-tech/oxendock/releases/latest).
2. Download `OxenDock-Setup-v0.3.2-x64.msi` (or the portable `OxenDock-v0.3.2-windows-x86_64.exe`).
3. Verify the accompanying `.sha256` checksum, ensure Docker Engine is running, and launch **OxenDock**.

> *Note: Windows SmartScreen may display a prompt for unsigned open-source binaries until code-signing is added.*

### Option 2 — Build from Source

```powershell
git clone https://github.com/repo-tech/oxendock.git
cd oxendock
cargo run --release
```

### Option 3 — Winget (Manifest Prepared)

```powershell
winget install --exact --id RepoTech.OxenDock --source winget
```

---

## Development & Quality Checks

```powershell
cargo fmt --all -- --check
cargo check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo build --release
```

See [Development Guide](docs/DEVELOPMENT.md), [Testing Guide](docs/TESTING.md), [Troubleshooting](docs/troubleshooting.md), [Roadmap](docs/ROADMAP.md), and [Contributing Guide](CONTRIBUTING.md).

---

## Security & Privacy

OxenDock stores only local UI preferences on disk. Docker registry credentials and AI provider keys are stored securely in the native **Windows Credential Manager (`advapi32`)** with key redaction and explicit action confirmations. Report security concerns via [SECURITY.md](SECURITY.md).

---

[![As seen on Open Source Alternatives](https://www.opensourcealternatives.to/badge-osa.svg)](https://www.opensourcealternatives.to)

## Contributing & License

Contributions, issues, and architecture discussions are welcome—please read [CONTRIBUTING.md](CONTRIBUTING.md).

