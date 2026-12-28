# Changelog

## [0.2.0] - 2026-12-27

### Added
- Independent `oxendockd` daemon executable
- Versioned JSON request/response IPC protocol
- Windows named-pipe and Linux Unix socket transports
- `oxendock daemon start/status/stop`, `version`, and `info` CLI commands
- Non-blocking daemon health and information state in the egui desktop
- Docker Desktop start, install, and retry controls
- Original OxenDock mark, SVG logo, PNG icon, and multi-resolution ICO
- Windows MSI source with Start Menu and desktop shortcuts
- Windows and Linux GitHub Actions jobs
- Windows MSI and checksum release artifacts

### Changed
- Updated OxenDock to 0.2.0 across application and package metadata
- Improved the dark native interface and dashboard status hierarchy
- Restored real Docker transport probing across named-pipe endpoints

### Fixed
- Removed the broken sidebar image placeholder
- Corrected Windows named-pipe platform gating
- Made Docker and host disk integration tests safe on hosted runners
- Fixed Linux Rust 1.101 Clippy diagnostics
- Added `cargo-wix` installation to Windows CI and release workflows

### Security
- OxenDock remains a Docker API client; it does not claim independent container execution
- Daemon protocol and IPC do not persist Docker credentials

### Documentation
- Added daemon IPC, architecture, installation, testing, and roadmap documentation
- Added professional repository issue templates

## [Unreleased]

### Added
- Complete native UI/UX redesign with Dark and Light design tokens, reusable component kit (`components.rs`), collapsible grouped sidebar, overlap-free adaptive top bar, notifications popover, toast banners, and keyboard shortcuts (`Ctrl+1`..`Ctrl+9`, `Ctrl+,`, `Ctrl+R`)
- Operational Dashboard with 6 live metric cards, Docker Engine metadata (version, API, OS/arch, endpoint, ping latency), independent daemon status, separated Host vs. Docker `/system/df` storage, container activity list, and real-time Docker Engine event feed
- Full container management: create modal, kill, rename, prune stopped, search, state filter chips, sorting, multi-select bulk actions, right-click context menus, confirmation dialogs, and 9-tab details panel (Overview, Live Logs, Inspect JSON, Interactive Docker Exec Terminal, Stats with sparklines, Environment with secret masking, Ports, Mounts, Networks)
- Full image lifecycle: filter (All/Tagged/Untagged), real per-layer pull/push progress with cancellation, tag modal, push modal, prune untagged/unused, and 5-tab details panel (Overview, Tags, Layers/history, Config & Env, Container usage)
- Dedicated Volumes page with CRUD, unused filter, mount cross-referencing, inspection, and prune confirmation
- Dedicated Networks page with CRUD, IPAM subnet/gateway config & inspection, container picker attach/detach, and prune confirmation
- Docker Compose page with CLI detection (`docker compose` / `docker-compose`), project discovery, YAML file runner, validate/up/start/stop/restart/rebuild/pull/down/logs
- Registries page with Windows Credential Manager secure storage via native `advapi32` (zero plaintext secrets)
- Cloud Hub real Docker Hub search via Docker Engine `/images/search` API with one-click pull
- Dedicated Resource Monitor page separating Host CPU/RAM/Disk, OxenDock process footprint, Docker `/system/df` storage, and per-container live stats
- Diagnostics page with independent Engine/Daemon/Compose/Credential probes, structured error history, recovery actions, and copyable report
- Unit test suite (`tests/unit_tests.rs`) and full real Docker Engine lifecycle integration test (`tests/docker_integration.rs`)

### Changed
- Replaced unbounded runtime channels with bounded `mpsc` channels and cancellable concurrent streaming tasks for logs, exec terminal, image transfers, and Docker events
- Implemented adaptive polling (faster for active Stats/Resources, slower on inactive pages, exponential backoff when disconnected)
- Moved Docker API logic out of `runtime/executor.rs` into modular `src/docker/{containers,images,volumes,networks,logs,exec,compose}.rs`
- Persisted `settings.json` to per-user OS config directory (`%LOCALAPPDATA%\OxenDock\` / `~/.config/oxendock/`) with legacy read fallback

### Fixed
- Fixed Windows named-pipe normalization to match Bollard 0.22's forward-slash format (`//./pipe/...`) and active Docker context discovery
- Fixed Light theme rendering (previously overwritten with dark colors)
- Fixed `PullImage` falsely reporting completion after stream errors
- Fixed `ImagePullProgress` always reporting `0.0`
- Fixed `StartDockerDesktop` spawning multiple conflicting executables simultaneously
- Eliminated redundant topbar/sidebar branding and overlapping controls on narrow windows


### Added
- Independent `oxendockd` daemon executable
- Versioned named-pipe and Unix socket IPC protocol
- `oxendock daemon start/status/stop`, `version`, and `info` CLI commands
- Desktop daemon connection polling and real daemon status cards
- Original OxenDock SVG/PNG/ICO branding assets
- Windows MSI source with shortcuts and stable upgrade identity
- Windows and Linux CI jobs
- Real Docker Engine connection and Windows named-pipe discovery
- Docker container lifecycle, inspect, and log operations
- Docker image listing and pull progress
- Docker network listing, connect, and disconnect operations
- Docker Desktop start and install actions
- Docker integration tests with graceful daemon skipping

### Changed
- Updated the native egui theme and Docker status presentation
- Updated the repository README and project documentation

### Fixed
- Replaced raw Docker transport errors with actionable UI states

### Performance
### Security
### Documentation
- Added an accurate modern project README
- Updated development and testing documentation
- Refined CI checkout behavior for pushed commits
- Added `docs/ARCHITECTURE.md` with verified runtime boundaries and the daemon backlog

## [0.1.0] - 2026-12-27

### Added
Initial release of OxenDock, a lightweight Rust-native desktop container management platform.
