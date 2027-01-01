<!--
Copyright © 2026-2027 OxenDock
Created by Himanshu Gupta (Repo-Tech).
All rights reserved except as permitted by the MIT License.
-->

# OxenDock Testing Guide

## Offline verification

Offline tests do not require Docker Desktop. They cover application state,
credential-store behavior, daemon IPC, Docker request parsing, log limits and
replay filtering, connection backoff, generation filtering, container
availability decisions, and cancellation.

The Windows Credential Manager lifecycle test uses the real current-user store.
It requires a usable interactive Windows logon session. If the operating
system reports that the store is unavailable, the test reports that prerequisite
instead of treating a credential operation as a successful test.

Use the pinned GNU toolchain and MinGW-w64 for the primary Windows checks:

```powershell
cargo +1.98.0-x86_64-pc-windows-gnu fmt --all -- --check
cargo +1.98.0-x86_64-pc-windows-gnu check --target x86_64-pc-windows-gnu
cargo +1.98.0-x86_64-pc-windows-gnu test --target x86_64-pc-windows-gnu
cargo +1.98.0-x86_64-pc-windows-gnu clippy --workspace --all-targets --target x86_64-pc-windows-gnu -- -D warnings
cargo +1.98.0-x86_64-pc-windows-gnu build --release --target x86_64-pc-windows-gnu
git diff --check
```

If the MSVC target and linker are installed, compile-only checks can use:

```powershell
cargo +1.98.0-x86_64-pc-windows-msvc check --target x86_64-pc-windows-msvc
```

An MSVC check does not replace a linked build or runtime test. Confirm that
`link.exe` is available before claiming MSVC build verification.

## Docker integration tests

The live integration tests create uniquely named disposable containers, volumes,
and networks and attempt cleanup even when an assertion fails. The default test
suite reports them as ignored; ignored tests are not counted as live passes.

With Docker Desktop running in Linux-container mode, run:

```powershell
$env:OXENDOCK_REQUIRE_LIVE_DOCKER = "1"
cargo +1.98.0-x86_64-pc-windows-gnu test --target x86_64-pc-windows-gnu --test docker_integration -- --ignored --nocapture
```

The environment variable makes an unavailable Docker Engine fail the command.
Without it, the integration tests retain their offline-friendly skip behavior.

## Connection and stream lifecycle

The runtime actor is the only component that creates or replaces the Docker
client. Automatic reconnect commands share actor-owned 2, 4, 8, 16, then 30
second backoff. A manual Connect command bypasses that retry gate. The actor
publishes Engine connection generations; healthy automatic requests reuse the
current client without advancing its generation.

Up to eight per-container log subscriptions can run concurrently. Events carry a
subscription token and Engine generation. Workers drop stale batches, retain
their original log options and replay cursor, and deduplicate timestamp-window
replay. Container stop, death, removal, or a recovered Engine reporting the
container absent/stopped ends that subscription. Stream cancellation and
shutdown abort and await workers.

Exec output is tied to the created exec ID. When the Engine connection changes,
OxenDock closes the old terminal session and the user must start a new one.
Resize updates are coalesced through one resize worker for that session.

These offline tests establish state and cancellation behavior; they do not
demonstrate that Docker Desktop's named pipe survives an actual daemon restart.

## Manual Docker Desktop restart procedure

Run only with Docker Desktop and a disposable test environment. This procedure
has not been completed in the current environment because the Docker Engine
named pipe was unavailable.

1. Build and start `target/x86_64-pc-windows-gnu/release/oxendock-desktop.exe`.
   Wait for the Engine status to show Connected.
2. Create a restartable disposable container:

   ```powershell
   docker run -d --name oxendock-reconnect-check --restart unless-stopped alpine sh -c 'i=0; while true; do echo "oxendock-reconnect-$i"; i=$((i+1)); sleep 1; done'
   ```

3. Open its Live Logs tab. Confirm the counter advances. For concurrent
   subscriptions, open logs for another disposable running container as well.
4. Use Docker Desktop's supported engine shutdown/restart control. Confirm the
   GUI reports connection loss and each selected log panel displays a
   reconnecting state.
5. Restore Docker Desktop. Confirm the actor reconnects, the container is
   running, log subscriptions reattach, and previously displayed entries are
   not duplicated. Check that the GUI remains responsive.
6. Repeat with a container stopped or removed during the outage. Its stream
   should end with a clear unavailable state instead of retrying indefinitely.
7. Verify manual recovery by leaving Docker Desktop unavailable until automatic
   recovery is exhausted, then restore it and use the log panel's **Reconnect**
   action.
8. Clean up the disposable container:

   ```powershell
   docker rm -f oxendock-reconnect-check
   ```

## Current working-tree results

On 2027-01-01, pinned Rust 1.98.0 GNU checks passed for the current working
tree: `cargo check`, the full offline suite (74 passed, 0 failed, 2 live Docker
tests ignored), release build, and strict Clippy. Formatting and `git diff
--check` also passed. The release GUI executable was 8,687,104 bytes. The
MinGW linker emitted its existing `.drectve` warning; the Rust lint check still
passed with `-D warnings`. No live Docker test ran because
`npipe:////./pipe/docker_engine` was unavailable.

For the Phase 6 live check, Docker Desktop was installed but its process/service
did not bring up an Engine during a one-minute normal startup attempt. The
`com.docker.service` service remained stopped and the named pipe stayed absent.
Running the live integration command with `OXENDOCK_REQUIRE_LIVE_DOCKER=1`
executed both ignored tests; both failed at connection setup, before creating
resources. The diagnostic tried Docker Desktop's Linux Engine pipe, the default
Docker pipe, and `tcp://127.0.0.1:2375`; none connected. No live Docker API
operation or restart recovery was verified.

The release GUI was launched separately for a 20-second idle sample. Its
private bytes were 38,539,264 at the first sample and 38,526,976 at the last;
it accumulated 0.75 CPU seconds during the interval. This is one machine and one
sample with Docker unavailable, so it is not a benchmark and says nothing about
streaming CPU or memory. The process closed cleanly after sampling.
