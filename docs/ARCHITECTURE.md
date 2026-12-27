# OxenDock Architecture

## System Purpose

OxenDock is currently a native Windows desktop application that manages an existing
Docker Engine through the Docker API. It is not a Docker Engine replacement and does
not yet implement an independent container runtime.

Version: `0.1.0`
Platform: Windows 10/11
Desktop: egui 0.29 / eframe 0.29
Runtime: Tokio 1
Docker client: Bollard 0.22
Host metrics: sysinfo 0.33

## Verified Status

| Area | Status | Evidence |
|---|---|---|
| Native egui desktop UI | Implemented | `src/app.rs`, `src/ui/` |
| Independent `oxendockd` daemon | Implemented | `src/bin/oxendockd.rs`, `src/daemon/` |
| Named-pipe daemon IPC | Implemented and Windows-tested | `src/daemon/transport.rs` |
| Unix socket daemon IPC | Implemented | Linux runner/host test pending |
| `oxendock` daemon CLI | Implemented | `src/bin/oxendock.rs` |
| Desktop daemon health state | Implemented | `src/runtime/`, `src/app.rs`, `src/ui/dashboard.rs` |
| Host disk monitoring | Implemented | `src/system/disk.rs` |
| JSON settings persistence | Implemented | `src/state/settings.rs` |
| Async command/event runtime | Implemented | `src/runtime/` |
| Docker Desktop named-pipe discovery | Implemented | `src/docker/connection.rs`, `src/docker/mod.rs` |
| Docker API health check | Implemented | `DockerService::health_check` |
| Container lifecycle API calls | Implemented | `src/runtime/executor.rs` |
| Container inspect and logs | Implemented | `src/runtime/executor.rs` |
| Image listing and pull API calls | Implemented | `src/runtime/executor.rs` |
| Network list/connect/disconnect | Implemented | `src/runtime/executor.rs` |
| Docker daemon | External dependency | Docker Desktop or another Docker-compatible engine |
| Dedicated `oxendockd` daemon | Implemented foundation | Health, version, info and shutdown protocol |
| WSL2 backend | Not implemented | No WSL distribution lifecycle or bridge |
| OCI image engine | Not implemented | No manifest, registry, digest, or layer subsystem |
| Native Linux runtime | Not implemented | No namespaces, cgroups, overlayfs, or seccomp |
| Docker-compatible API server | Not implemented | OxenDock is currently an API client |
| OxenDock CLI | Not implemented | No CLI binary or command parser |
| Volumes UI and engine operations | UI foundation only | `src/ui/volumes.rs` |
| Cloud Hub UI | UI foundation only | `src/ui/cloud_hub.rs` |

## Current Runtime Flow

```text
egui UI
  |
  | Tokio command channel
  v
Background Runtime
  |
  | Bollard Docker API client
  v
Docker Desktop / Docker Engine
```

The UI never executes blocking Docker operations. It sends typed commands to the
Tokio runtime and receives typed events on a bounded channel. Docker operations
remain an external-engine integration, not an OxenDock runtime implementation.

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

### Cloud and storage foundations

- `src/cloud/`: placeholders or shell modules.
- `src/docker/volumes.rs`: placeholder module.
- `src/ui/cloud_hub.rs`: UI shell only.
- `src/ui/volumes.rs`: UI shell only.

These areas must not be presented as implemented engine functionality.

## Target Architecture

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

- Docker credentials are not persisted by OxenDock.
- Registry authentication is not implemented.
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
