# Ready-to-post GitHub Issues

## Issue 1

**Title:** `feat(logs): implement hybrid 5k-line / 2MB VecDeque ring buffer with truncation banner`

**Labels:** `enhancement`, `logs`

### Problem Context

Long-running container log streams can grow beyond a useful in-memory history. A line-only cap also fails to bound memory when a few entries contain very large messages. Users need a clear indication when the visible history no longer contains the oldest output.

### Acceptance Criteria

- Keep each container log history in a FIFO `VecDeque` capped at 5,000 entries or 2 MB of UTF-8 message and timestamp data, whichever is reached first.
- Drop the oldest entries when either limit is exceeded and expose a truncation state.
- Render a sticky banner at the top of the log viewer: `... older logs truncated (buffer cap reached) — export full logs via CLI`.
- Clear the truncation state when the user clears or replaces the log history.
- Cover line cap, byte cap, oversized entries, FIFO ordering, and reset behavior with unit tests.

## Issue 2

**Title:** `fix(terminal): sync egui panel resize with bollard resize_exec PTY dimensions`

**Labels:** `bug`, `terminal`

### Problem Context

The terminal session starts with a fixed/default PTY size. Resizing the egui window or terminal panel does not update the active Docker exec TTY, so full-screen programs can wrap or render at stale dimensions.

### Acceptance Criteria

- Measure the terminal panel's available width and height using the terminal's monospace font metrics.
- Convert the available space to bounded terminal columns and rows and store the latest dimensions in terminal state.
- Send `Command::ResizeExec` only when the measured dimensions change and a session is active.
- Call Bollard `resize_exec` for the active exec ID with the new rows and columns.
- Start newly created exec sessions using the current measured dimensions.
- Verify resizing a live PTY updates the requested dimensions and does not issue repeated identical resize calls.

## Issue 3

**Title:** `fix(engine): auto-reattach active log streams across named-pipe daemon restarts`

**Labels:** `bug`, `engine`, `logs`

### Problem Context

When Docker Desktop or the Docker daemon restarts, the named-pipe connection and active log stream can become invalid. Reconnecting the engine does not restore an existing Bollard stream, leaving the viewer stale until the user manually refreshes.

### Acceptance Criteria

- Detect interrupted active log streams and show `Reconnecting log stream...` while retrying with bounded backoff.
- Recreate the Docker client against the configured/active endpoint after daemon recovery and reattach the selected container's stream.
- Resume from the most recent received Docker timestamp where available to avoid replaying the full history.
- If automatic reattachment cannot recover, stop retrying, clearly ask the user to click **Reconnect**, and preserve already-buffered log entries.
- Emit structured `tracing` diagnostics with `auto_resumed` and `manual_refresh_required` fields reflecting the actual outcome.
- Verify recovery and retry exhaustion behavior, including the visible UI state.
