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

### Changed
- Redesigned the native egui interface with compact professional navigation and status surfaces
- Added live search and filtering for containers and images
- Improved overview metrics, Docker/daemon status cards, storage display, and empty states
- Reworked Cloud Hub, Volumes, Settings, and page headers for consistent industrial UI density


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
