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
