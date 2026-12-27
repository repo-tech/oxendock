# OxenDock Roadmap

## Phase 1 (Complete - Alpha)
- GUI foundation and host system monitoring
- Application lifecycle and settings persistence
- Navigation and page structure
- Conventional commits and release workflow

## Phase 2 (Complete) - Docker Engine Integration
- Docker Desktop Windows named-pipe connection
- Container list and lifecycle operations
- Container inspect and logs
- Image list and pull progress
- Network list, connect, and disconnect
- Connection and loading states

## Runtime Boundary

Version 0.1.0 is a Docker Engine API client. It does not include `oxendockd`,
OCI image execution, Linux kernel isolation, or a Docker-compatible API server.
These become separate implementation milestones.

## Phase 1 (In Progress) - Daemon Foundation

- Independent `oxendockd` executable: implemented
- Typed configuration and tracing: implemented
- Versioned JSON protocol: implemented
- Windows named-pipe IPC: implemented and locally tested
- Unix socket IPC: implemented; Linux runner verification pending
- CLI daemon start/status/stop/version/info: implemented
- Desktop daemon polling and status: implemented
- Original brand assets and window icon: implemented
- Windows MSI source and CI packaging: workflow implemented; local MSI install validation blocked without elevation

Phase 1 is not ready for a release tag until MSI build/install/uninstall/upgrade evidence is available from a suitable Windows runner or local elevated environment.

## Phase 0 (Complete) - Repository Audit

- Architecture and subsystem boundaries documented.
- Verified Docker API-client status and known placeholders.
- Baseline tests, formatting, clippy, and release build recorded.

## Next: Phase 1 - Daemon Foundation

- Add a dedicated `oxendockd` binary and workspace crate.
- Add configuration and structured logging.
- Add named-pipe/Unix-socket health IPC.
- Add desktop/CLI daemon connectivity tests.
- Keep Docker Engine integration as an external backend.

Acceptance: a client communicates with a real OxenDock daemon health service.

## Phase 3 (Planned) - Image & Volume Management
- Image listing and search
- Volume management with safe deletion

## Phase 4 (Planned) - Cloud Registry Integration
- Docker Hub REST API search
- Private registry authentication
- Image pull/push with progress

### Milestones
- v0.1.0-alpha: Foundation release
- v0.2.0-beta: Container engine integration
- v0.3.0-rc: Image & volume management
- v1.0.0: Stable release

*Roadmap subject to change based on community feedback and development progress*