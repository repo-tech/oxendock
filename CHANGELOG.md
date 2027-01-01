<!--
Copyright © 2026-2027 OxenDock
Created by Himanshu Gupta (Repo-Tech).
All rights reserved except as permitted by the MIT License.
-->

# Changelog

## [Unreleased]

### Added
- Bounded per-container log history with truncation status and replay filtering.
- Runtime-managed Engine recovery and generation-aware log subscriptions.

### Changed
- Terminal sessions are invalidated after Engine replacement; PTY dimensions follow the terminal panel.

### Fixed
- Reject stale log and exec output and await owned workers during shutdown.

### Verification
- Offline GNU workspace checks pass. Live Docker Desktop restart recovery remains unverified because the Engine was unavailable during validation.

## [0.3.2] - 2026-12-30

### Fixed
- Removed invalid target tuple from `rust-toolchain.toml` (`channel = "1.98.0"`) so GitHub Actions `rustup` parses the toolchain cleanly
- Reordered `.github/workflows/release.yml` to install Rust before running `cargo metadata` for release tag verification and added exit-code checking

### Documentation
- Updated `README.md` for the `v0.3.2` release

## [0.3.1] - 2026-12-30

### Fixed
- Suppressed Windows console popup windows when spawning `oxendockd.exe` (from both the desktop app and `oxendock daemon start` CLI) and `docker compose` subprocesses using `CREATE_NO_WINDOW` (`0x0800_0000`)

### Documentation
- Added [Rux Integration Specification](docs/rux-integration.md) defining the future runtime contract (design only; Rux is not implemented)
- Added [Troubleshooting Guide](docs/troubleshooting.md) covering Windows console popups, rebuild file locks, Docker connectivity, `oxendockd`, AI history protection, and SmartScreen verification
- Updated `README.md` for `v0.3.1` production release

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

## [0.3.0] - 2026-12-30

### Added
- Optional **Oxen AI** Docker-aware assistant supporting local Ollama, OpenAI, Anthropic, Gemini (native SSE with header auth), and custom OpenAI-compatible endpoints
- Persistent schema-versioned (`v1`) atomic JSON conversation history (`src/ai/conversations.rs`) with create, rename, switch, clear, and delete controls guarded during active streaming
- Complete native UI/UX redesign with 4 theme palettes (Midnight Slate, Daylight Paper, Slack Aubergine, Pacific Ocean), reusable component kit (`components.rs`), collapsible grouped sidebar, overlap-free adaptive top bar, notifications popover, toast banners, and keyboard shortcuts (`Ctrl+1`..`Ctrl+9`, `Ctrl+,`, `Ctrl+R`)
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
- Hid Windows console window when launching `oxendock-desktop.exe` (`windows_subsystem = "windows"`), and suppressed popup console windows when spawning `oxendockd.exe` and `docker compose` (`CREATE_NO_WINDOW`)
- Fixed Windows named-pipe normalization to match Bollard 0.22's forward-slash format (`//./pipe/...`) and active Docker context discovery
- Fixed Light theme rendering (previously overwritten with dark colors)
- Fixed `PullImage` falsely reporting completion after stream errors
- Fixed `ImagePullProgress` always reporting `0.0`
- Fixed `StartDockerDesktop` spawning multiple conflicting executables simultaneously
- Eliminated redundant topbar/sidebar branding and overlapping controls on narrow windows

### Security
- API keys are redacted from provider HTTP and in-band error responses.

### Tests
- Added local mock-server coverage for transport failures, interrupted bodies,
  malformed events, provider errors, missing completion markers, empty replies,
  Gemini native SSE requests, and stream cancellation.

### Documentation
- Updated release metadata and corrected CI checkout to test the triggering commit.
- Recorded the verified Docker API version comparison and the unavailable local daemon.

## [0.1.0] - 2026-12-27

### Added
Initial release of OxenDock, a lightweight Rust-native desktop container management platform.
