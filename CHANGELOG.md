# Changelog

## [Unreleased]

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
