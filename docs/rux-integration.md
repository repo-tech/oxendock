<!--
Copyright © 2026-2027 OxenDock
Created by Himanshu Gupta (Repo-Tech).
All rights reserved except as permitted by the MIT License.
-->

# Rux Integration Specification (Future Work)

> **Status: NOT IMPLEMENTED — Design Contract Only**
>
> Rux's Linux boot, native container engine, guest-host communication, and
> real integration testing are still pending. OxenDock **does not** contain a
> Rux backend, does not simulate Rux connections, and does not claim Rux
> compatibility today.

This document defines the exact contract OxenDock will require from Rux before
real backend integration begins.

## Current OxenDock Boundary

OxenDock v0.3.2 manages an existing Docker Engine through Bollard 0.22
(`src/docker/`). The `oxendockd` daemon (`src/daemon/`) provides a local
versioned JSON IPC foundation over Windows named pipes and Linux Unix sockets —
it is **not** an OCI runtime.

When Rux is ready, OxenDock intends to support two honest backends behind a
single typed runtime layer in `src/runtime/`:

- **Docker Engine backend** (implemented via Bollard 0.22; live restart recovery remains unverified)
- **Rux backend** (future, enabled only after real end-to-end verification)

## 1. Runtime Discovery Requirements

- Expose a deterministic local endpoint (Windows named pipe or Unix socket) and
  optional explicit override via configuration/environment.
- Provide a machine-readable probe indicating:
  - Installed / missing status
  - Running / stopped / degraded state
  - Protocol version and supported capability flags
  - Guest OS, kernel version, and architecture
- Never report `Connected` unless a live health probe succeeds.

## 2. Connection Lifecycle

States must map directly to explicit UI states:

- `Unavailable` — runtime binary or host prerequisite missing
- `Disconnected` — runtime installed, daemon not reachable
- `Connecting` — active probe/handshake in progress
- `Connected` — version-compatible handshake and health check succeeded
- `Degraded` / `Error(StructuredError)` — handshake or runtime fault with
  actionable cause

## 3. Versioned API Contract

- Every request/response frame must carry an explicit protocol `schema_version`
  (semver or integer version) matching the foundation in `docs/IPC-PROTOCOL.md`.
- Unknown or incompatible versions must fail explicitly during handshake — no
  silent fallback or best-effort field guessing.
- Long-running streams (logs, exec, events, pulls) must support explicit
  cancellation and clean EOF/error termination markers.

## 4. Container Operation Interface

Required operations before UI wiring:

- List (running + stopped, labels, state, exit code, timestamps, ports, mounts)
- Create (image, command, args, env, ports, mounts, network, restart policy,
  memory/CPU limits)
- Start, Stop (with timeout), Restart, Pause, Unpause, Kill, Rename, Remove
  (with force/volumes options), Prune stopped
- Inspect (structured metadata + raw JSON)
- Exec (interactive stdin/stdout/stderr streaming, exit status)

## 5. Image Operation Interface

- List local images (ID, repo tags, digests, size, created timestamp)
- Pull with real per-layer progress events and cancellation
- Push (optional for phase 1; explicit `unsupported` error if absent)
- Tag, Inspect, History/Layers, Remove, Prune unused/untagged

## 6. Volume and Network Interface

- **Volumes:** List, Create, Inspect, Remove, Prune unused, mount
  cross-reference
- **Networks:** List, Create (driver + IPAM subnet/gateway), Inspect,
  Connect/Disconnect container, Remove, Prune unused

## 7. Event Streaming

- Bounded, cancellable push stream emitting typed lifecycle events
  (container created/started/stopped/died, image pulled/deleted, volume/network
  changes, runtime state changes).
- Explicit disconnect/overflow signaling so OxenDock can resync state cleanly.

## 8. Logs and Diagnostics

- Stream stdout/stderr with optional timestamps and tail limits.
- Enforce bounded buffers in the UI (`constants.rs`).
- Provide structured runtime diagnostics (transport path, last error,
  kernel/guest boot status) suitable for OxenDock's copyable diagnostic report.

## 9. CPU and Memory Metrics

- Strictly separate:
  1. **Host metrics** (Windows `sysinfo` — never mixed with guest totals)
  2. **Docker Engine metrics** (existing `/info` and `/system/df`)
  3. **Rux runtime metrics** (guest VM allocation, per-container cgroup stats,
     Rux storage usage)
- Missing metrics must be returned as `null`/unavailable, never zero-filled.

## 10. Error Mapping

Errors returned to OxenDock must carry:

- Stable machine-readable `code`
- Concise human-readable `message`
- Optional recovery hint (e.g., "start runtime", "check WSL2", "incompatible
  API version")
- Zero leaked credentials, tokens, or secrets

## 11. Connection Recovery

- Support idempotent reconnect probes with exponential backoff.
- Cleanly tear down stale log/exec/event streams on disconnect.
- Never silently switch from Rux to Docker or vice versa without explicit user
  selection.

## 12. Runtime Shutdown

- Graceful shutdown command that stops the Rux daemon/guest cleanly within a
  bounded timeout.
- Desktop exit must not leave orphaned console windows or hanging background
  IPC tasks.

## 13. Compatibility Requirements Before Integration Starts

OxenDock will only begin wiring a real Rux backend once Rux provides:

1. A stable, documented crate or IPC protocol version.
2. Verified Linux guest boot on Windows x86-64.
3. Passing end-to-end container lifecycle tests (create, start, logs, exec,
   stop, remove).
4. Explicit cancellation and structured error handling on all streaming APIs.
5. Clear separation between host, guest, and container resource measurements.

Until all five criteria are met, Rux remains strictly **future work**.
