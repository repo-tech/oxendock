<!--
Copyright © 2026-2027 OxenDock
Created by Himanshu Gupta (Repo-Tech).
All rights reserved except as permitted by the MIT License.
-->

# OxenDock Development Guide

## Getting Started

### Prerequisites
- Rust stable with the edition 2024 toolchain
- Windows 10 or Windows 11
- Docker Desktop for daemon-backed development
- Git for version control

### Initial Setup

```powershell
# Clone the repository
git clone https://github.com/repo-tech/oxendock.git
cd oxendock

# Install dependencies
cargo update

# Verify the build
cargo check
```

### Running the Application

```powershell
# Debug build
cargo run

# Release build
cargo build --release
# .\target\x86_64-pc-windows-gnu\release\oxendock.exe
```

### Testing

```powershell
# Run all tests
cargo test

# Run specific test suite
cargo test --test state_tests
cargo test --test architecture_tests
cargo test --test docker_integration
```

### Code Quality Checks

```powershell
# Format check
cargo fmt --all -- --check

# Compilation check
cargo check

# Clippy linting
cargo clippy -- -D warnings

# Release build
cargo build --release
```

## Contributing

Please follow the Conventional Commits format and the guidelines in
CONTRIBUTING.md. Run all quality gates before committing.

### Branch Workflow

1. Create a feature branch: `git checkout -b feature/foo`
2. Make your changes
3. Run all quality gates
4. Commit with a descriptive Conventional Commit message
5. Push: `git push origin feature/foo`
6. Open a Pull Request

### Branch Naming Conventions
- `feature/*` for new functionality
- `fix/*` for bug fixes
- `perf/*` for performance work
- `release/*` for release preparation

## Code Standards

- Use Conventional Commits for all commits
- Run `cargo fmt --all -- --check` before committing
- All new functionality should have corresponding tests
- Never invent fake data or simulate metrics
- Follow the existing code style and patterns
- Respect the honest state semantics (never invent container/volume/image metrics)

## Code of Conduct

Please follow the CODE_OF_CONDUCT.md.

## Questions?

Open an issue on the GitHub repository or contact the maintainer.