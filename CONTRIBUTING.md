<!--
Copyright © 2026-2027 OxenDock
Created by Himanshu Gupta (Repo-Tech).
All rights reserved except as permitted by the MIT License.
-->

# Contributing to OxenDock

Thank you for helping make OxenDock a reliable, lightweight native container manager.

Please read the [Code of Conduct](CODE_OF_CONDUCT.md) before participating.

## Ways to Contribute

- Fix bugs or improve Docker Engine integration.
- Improve the egui interface and Windows experience.
- Add tests for runtime, state, and Docker operations.
- Improve documentation and release automation.
- Report reproducible bugs with logs and environment details.

## Before You Start

- Search existing issues and pull requests.
- Open an issue for a substantial feature or behavior change.
- Keep pull requests focused on one coherent change.
- Preserve unrelated user changes and existing behavior.
- Never commit credentials, Docker auth, private keys, or generated binaries.

## Development Setup

```powershell
git clone https://github.com/repo-tech/oxendock.git
cd oxendock
cargo +1.98.0-x86_64-pc-windows-gnu check --target x86_64-pc-windows-gnu
cargo +1.98.0-x86_64-pc-windows-gnu run --bin oxendock-desktop --target x86_64-pc-windows-gnu
```

Install the pinned Rust toolchain and MinGW-w64 GCC/linker before building the
GNU Windows target. The repository contains the toolchain version in
`rust-toolchain.toml`.

Docker Desktop is required for daemon-backed tests and desktop verification.

## Branching

- `feature/*` - New functionality
- `fix/*` - Bug fixes
- `perf/*` - Performance improvements
- `release/*` - Release preparation

Do not force-push. Do not rewrite published history. Do not overwrite remote work.

## Quality Gates

Run every applicable check before opening a pull request:

```powershell
cargo fmt --all -- --check
cargo check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo build --release
```

Docker-dependent tests must skip gracefully when Docker is unavailable.

## Commit Convention

All commits use Conventional Commits:

- `feat`: New functionality
- `fix`: Bug fixes
- `perf`: Performance improvements
- `refactor`: Internal restructuring
- `docs`: Documentation
- `test`: Test changes
- `build`: Build-system changes
- `ci`: Workflow changes
- `chore`: Maintenance
- `style`: Formatting-only changes
- `security`: Security fixes

Examples:

```text
feat(docker): add image removal support
fix(ui): preserve Docker connection state during refresh
docs: document Docker Desktop setup
test(runtime): cover container command routing
```

Credit co-authors with a `Co-authored-by` trailer when they contributed to the change.

## Pull Request Checklist

- [ ] One focused change
- [ ] Existing behavior preserved
- [ ] No fake or hardcoded Docker data
- [ ] Loading and error states handled
- [ ] Tests added for new behavior
- [ ] Formatting, check, test, clippy, and release build pass
- [ ] Documentation and changelog updated when applicable

## Bug Reports

Include:

1. OxenDock version
2. Windows version and architecture
3. Docker Desktop version
4. Docker Engine status
5. Reproduction steps
6. Expected and actual behavior
7. Relevant logs

## Questions

Open a GitHub issue or discussion for project-related questions.
