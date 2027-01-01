<!--
Copyright © 2026-2027 OxenDock
Created by Himanshu Gupta (Repo-Tech).
All rights reserved except as permitted by the MIT License.
-->

# OxenDock Daemon IPC Protocol

The OxenDock daemon uses newline-delimited UTF-8 JSON over a local transport.

- Windows: named pipe `\\.\pipe\oxendockd`
- Linux: Unix socket under the system temporary directory by default
- Protocol version: `1`
- Maximum request/response size: 1 MiB
- Default request timeout: 5000 ms
- Default shutdown timeout: 10000 ms

## Environment Variables

| Variable | Default | Purpose |
|---|---|---|
| `OXENDOCK_DAEMON_NAME` | `OxenDock Daemon` | Human-readable daemon name |
| `OXENDOCK_IPC_TRANSPORT` | Platform default | `named-pipe` or `unix-socket` |
| `OXENDOCK_IPC_ENDPOINT` | Platform default | Named pipe or Unix socket path |
| `OXENDOCK_DATA_DIR` | Platform application data | Daemon data directory |
| `OXENDOCK_LOG_LEVEL` | `info` | Tracing environment level |
| `OXENDOCK_REQUEST_TIMEOUT_MS` | `5000` | IPC request timeout |
| `OXENDOCK_SHUTDOWN_TIMEOUT_MS` | `10000` | Graceful shutdown timeout |

## Request

```json
{
  "protocol_version": 1,
  "request_id": "uuid",
  "operation": "health",
  "payload": null
}
```

## Response

```json
{
  "protocol_version": 1,
  "request_id": "uuid",
  "success": true,
  "result": {}
}
```

Error responses use:

```json
{
  "protocol_version": 1,
  "request_id": "uuid",
  "success": false,
  "error": {
    "code": "UNKNOWN_OPERATION",
    "message": "unknown operation"
  }
}
```

## Operations

### `health`

Returns daemon status, version, protocol version, uptime, platform and timestamp.

### `version`

Returns OxenDock version, daemon version, protocol version and build target.

### `info`

Returns OS, architecture, process ID, data directory, IPC transport and endpoint.

### `shutdown`

Requests graceful daemon shutdown. The daemon stops accepting work after the
shutdown signal is observed and closes its IPC resources.

## CLI

```powershell
oxendock daemon start
oxendock daemon status
oxendock daemon stop
oxendock version
oxendock info
```

The daemon binary can also run directly:

```powershell
oxendockd.exe
```
