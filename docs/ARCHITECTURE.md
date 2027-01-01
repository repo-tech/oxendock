<!--
Copyright © 2026-2027 OxenDock
Created by Himanshu Gupta (Repo-Tech).
All rights reserved except as permitted by the MIT License.
-->

# OxenDock Architecture

## System Purpose

OxenDock is a native Rust desktop application that manages an existing Docker
Engine through its API. It is not a Docker Engine replacement and does not
implement an independent container runtime.

Source version: `0.3.2` (repository tag exists; live Docker restart recovery remains unverified)
Validated build target: Windows x86-64 GNU
Linux/macOS status: not claimed as supported
Desktop: egui 0.29 / eframe 0.29
Runtime: Tokio 1
Docker client: Bollard 0.22
Host metrics: sysinfo 0.33

## Verified Status

| Area | Status | Evidence |
|---|---|---|
| Native egui desktop UI & design system | Implemented | `src/app.rs`, `src/ui/{theme,components,topbar,sidebar}.rs` |
| Independent `oxendockd` daemon & IPC | Implemented | `src/bin/oxendockd.rs`, `src/daemon/` |
| `oxendock` daemon CLI | Implemented | `src/bin/oxendock.rs` |
| Host CPU/RAM/Disk & app footprint monitor | Implemented | `src/system/{cpu,memory,disk}.rs` |
| Per-user JSON settings persistence | Implemented | `src/state/settings.rs` |
| Bounded async command/event runtime | Implemented | `src/runtime/{events,executor}.rs` |
| Docker connection, metadata, `/system/df` | Implemented | `src/docker/{connection,mod}.rs` |
| Container lifecycle, logs, exec terminal, stats | Implemented | `src/docker/{containers,logs,exec}.rs` |
| Image lifecycle & real per-layer progress | Implemented | `src/docker/images.rs` |
| Volume CRUD & mount cross-referencing | Implemented | `src/docker/volumes.rs` |
| Network CRUD, IPAM, attach/detach | Implemented | `src/docker/networks.rs` |
| Compose discovery & lifecycle | Implemented | `src/docker/compose.rs` |
| Registry profiles & native credential stores (Windows/Linux/macOS) | Implemented | `src/cloud/authentication.rs` |
| Cloud Hub Docker Hub search | Implemented | `src/cloud/{docker_hub,search}.rs` |
| Oxen AI (Ollama, OpenAI, Anthropic, Gemini) | Implemented | `src/ai/{mod,context,providers}.rs`, `src/ui/oxen_ai.rs` |
| Command Palette (`Ctrl+K`) & Vector Icons | Implemented | `src/ui/{command_palette,icons}.rs` |
| Future RUX lightweight container runtime | Not implemented (boundary only) | Separate future project; OxenDock manages an existing Docker Engine |

## Current Runtime Flow

```text
egui UI
  |
  | Tokio command channel
  v
Background Runtime
  |
  | actor-owned Bollard Docker API client
  v
Existing Docker Desktop / Docker Engine
```

The UI never executes blocking Docker operations. It sends typed commands to the
Tokio runtime and receives typed events on bounded channels. One runtime command
actor creates and replaces the Engine client. Automatic recovery requests use a
shared 2, 4, 8, 16, then 30 second backoff; explicit user Connect requests bypass
the gate. A healthy existing client is reused. This prevents separate UI and log
workers from constructing competing clients.

The actor publishes a monotonically increasing Engine generation when its
connection state changes. Per-container log subscriptions carry both a
subscription token and that Engine generation. Workers drop batches from an
obsolete generation, use the shared replacement client after recovery, and keep
their own bounded resume cursor and replay filter. Up to eight subscriptions can
be active; stopped or removed containers end their subscriptions. Exec sessions
are tied to their exec ID, stopped when the Engine connection changes, and must
be created again after reconnect. PTY resize work is coalesced per session.

Runtime shutdown cancels and awaits log workers, the Docker event watcher, image
transfer tasks, exec output, and PTY resize tasks before acknowledging shutdown.
One-shot operations are not resumed after shutdown. These lifecycle behaviors
have offline tests; Windows named-pipe recovery has not yet been demonstrated
against a live Docker Desktop restart.

Docker operations remain an external-engine integration, not an OxenDock runtime
implementation.

## Subsystem Boundaries

### Desktop application

- `src/app.rs`: application shell and event polling.
- `src/ui/`: native pages and rendering.
- `src/state/`: navigation, settings, engine state, and live engine data.

The UI must not implement kernel, registry, image, or process-execution logic.

### Docker API integration

- `src/docker/connection.rs`: named-pipe, TCP, Unix socket configuration.
- `src/docker/mod.rs`: Docker client discovery and health checks.
- `src/runtime/executor.rs`: Docker command execution.
- `src/runtime/events.rs`: typed UI/runtime events.

This is the current vertical slice. It is suitable for a Docker desktop client but
does not meet the architecture of a container runtime.

### Host system

- `src/system/disk.rs`: real host disk information.
- CPU and memory modules are declared but are not the dashboard's primary source.

### Cloud and storage

- Docker Hub search uses Docker Engine's image-search API.
- Volume CRUD and mount cross-referencing use the Docker Engine API.
- Registry profiles use OS credential stores; they do not represent a private
  registry proxy or an independent image-distribution service.

## Future Architecture (Not Implemented)

```text
Native egui/eframe Desktop
          |
          | named-pipe / Unix socket / IPC client
          v
          oxendockd
          |
          +-- Runtime backend
          |     +-- Linux native runtime
          |     +-- WSL2 backend
          |     +-- Future macOS backend
          |
          +-- OCI image engine
          +-- Container supervisor
          +-- Network manager
          +-- Volume manager
          +-- Docker-compatible API
          +-- Event stream
```

The daemon is the future owner of container execution, process supervision,
filesystem snapshots, image storage, networking, volumes, and Docker-compatible
API serving.

## Platform Strategy

### Windows

The initial implementation target is Docker Desktop interoperability, followed by
a WSL2-hosted OxenDock Linux daemon. Normal WSL and Docker operations must remain
free of unnecessary elevation; privileged kernel setup must be isolated and documented.

### Linux

Native execution will use OCI runtime principles and Linux kernel facilities:
namespaces, cgroups v2, mounts, overlayfs, seccomp, capabilities, veth networking,
and process supervision.

### macOS

MacOS is future work. It requires a separately tested VM or virtualization backend
and must not be represented as supported yet.

## Security Boundaries

- Registry and AI credentials are stored in Windows Credential Manager, Linux
  Secret Service, or macOS Keychain; profile metadata files contain no secrets.
- Unsupported platforms do not fall back to plaintext credential persistence.
- OCI archive extraction is not implemented.
- Privileged container execution is not implemented.
- No Docker-compatible HTTP server is exposed.
- No independent process supervisor is active.
- The current Docker API integration assumes Docker Engine enforces isolation.

## Prioritized Implementation Backlog

### Phase 0: Repository audit

Status: complete for this milestone.

- Repository and dependency audit.
- Docker integration boundary identified.
- Baseline tests and build recorded.
- Architecture and feature status documented.

### Phase 1: Daemon foundation

Next priority.

- Add `oxendockd` binary and daemon crate workspace separation.
- Add configuration and structured logging.
- Add Unix-socket/named-pipe health and IPC protocol.
- Add desktop and CLI connectivity tests.
- Keep Docker API client operations as a separate backend, not as runtime core.

Acceptance: a desktop or CLI client connects to a real OxenDock daemon and receives
an actual health/status response.

### Phase 2: WSL2 backend

- Detect WSL2 distributions.
- Diagnose missing WSL or Docker prerequisites.
- Start and stop the Linux daemon.
- Bridge Windows IPC to the Linux backend.
- Recover after restarts and daemon crashes.

Acceptance: the Windows desktop successfully queries the Linux daemon through
a documented transport.

### Later phases

OCI image engine, native container lifecycle, isolation, networking, volumes,
Docker-compatible API, CLI, build integration, benchmarks, Linux packaging,
security hardening, and macOS support are separate milestones.
