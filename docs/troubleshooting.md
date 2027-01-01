<!--
Copyright © 2026-2027 OxenDock
Created by Himanshu Gupta (Repo-Tech).
All rights reserved except as permitted by the MIT License.
-->

# OxenDock Troubleshooting Guide

## Windows Console Window Appears on Launch

- Fixed in `v0.3.0`:
  - `src/bin/oxendock-desktop.rs` uses
    `#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]` so the
    desktop GUI opens directly without a terminal window.
  - `oxendockd.exe` and `docker compose` subprocesses spawned by OxenDock use
    Windows `CREATE_NO_WINDOW` (`0x0800_0000`) with null stdio for the daemon so
    no black console window pops up.
- If you see a console window from an older build, close `oxendock-desktop.exe`
  and `oxendockd.exe`, then rebuild `cargo build --release --workspace`.

## `Access is denied. (os error 5)` While Rebuilding

Windows locks `.exe` files while they are running. Stop the running process and
rebuild:

```powershell
Stop-Process -Name "oxendock-desktop","oxendockd" -Force -ErrorAction SilentlyContinue
cargo build --release --workspace
```

## Docker Engine Not Connected

OxenDock is a Docker Engine API client — Docker Desktop or a reachable Docker
Engine must be running:

1. Confirm Docker Desktop is started and reports **Engine running**.
2. In OxenDock, open **Diagnostics** and click **Retry**.
3. If using a custom endpoint (named pipe, Unix socket, or TCP), verify it in
   **Settings** and confirm `DOCKER_HOST` is not pointing to a dead socket.

## Image Pull Reports a RootFS or Snapshotter Layer Mismatch

An error such as `failed to unpack image on snapshotter overlayfs: mismatched
image rootfs and manifest layers` is returned by the Docker Engine while it is
unpacking the image. OxenDock sends the requested repository and tag through
the Docker Engine API; it cannot repair the daemon's image store. OxenDock now
checks both transport failures and Docker's in-stream `errorDetail` response,
and keeps the original daemon message in the error detail.

Collect `docker version`, `docker info` (especially the Engine version, OS,
storage driver, and root directory), available disk-space information, and
Docker Desktop diagnostics. Do not prune images or reset Docker storage until
you have reviewed the daemon logs and protected any data that must be kept.
The Engine's response identifies an unpack/rootfs mismatch, but does not by
itself establish whether the underlying cause is daemon metadata, the storage
backend, or an Engine defect.

Image pulls use the Engine's default platform selection. OxenDock does not yet
provide a platform override in the pull form.

## Windows Credential Manager Reports OS Error 1312

The native credential lifecycle test must run in a Windows logon session that
Credential Manager can access. A non-interactive or restricted process may
return `A specified logon session does not exist` (OS error 1312) from
`CredWriteW`. OxenDock now probes the current session before reporting the
credential store as available. The lifecycle test remains a failure when the
session is unavailable; it is not skipped or treated as a successful test.
Run it again under a normal interactive Windows user session to verify
credential write, read, replace, and delete behavior.

## `oxendockd` Daemon Stuck on `CONNECTING`

1. Click **Check Health** or wait a few seconds for the next IPC poll.
2. Check whether `oxendockd.exe` exists beside `oxendock-desktop.exe` (build
   both with `cargo build --release --workspace`).
3. To inspect daemon logs manually, run `oxendockd.exe` directly from a
   terminal.

## Oxen AI History Could Not Be Loaded

OxenDock stores conversation history in a schema-versioned atomic JSON file
(`ai_conversations.json`). If the file is corrupted or uses an unsupported
schema version, OxenDock **refuses to overwrite it** and displays an error so
your data is never silently lost. Back up or remove the malformed file to start
fresh.

## Windows SmartScreen Warning

Unsigned release binaries may show a Windows SmartScreen prompt until code
signing is configured. Always verify the accompanying `.sha256` checksum from
GitHub Releases before running an installer or binary.
