# Contributing to OxenDock

Thank you for considering contributing to OxenDock! This project follows a
solo-developer-friendly Git strategy with conventional commits.

## Development Workflow

### 1. Branch Policy
- Use feature/*, fix/*, perf/*, or release/* branches
- Never force-push
- Never rewrite published history
- Use pull requests for substantial changes

### 2. Commit Policy (Conventional Commits)
All commits must follow the format:
- `feat`: New functionality
- `fix`: Bug fixes
- `perf`: Performance improvements
- `refactor`: Internal code restructuring
- `docs`: Documentation
- `test`: Testing changes
- `build`: Build system changes
- `ci`: CI/CD changes
- `chore`: Maintenance
- `style`: Formatting-only changes
- `security`: Security-related fixes

**Example commits:**
- `feat(ui): finalize native dashboard foundation`
- `fix(runtime): improve application shutdown handling`
- `test(system): expand host monitoring coverage`
- `docs: complete Phase 1 architecture documentation`
- `ci: enforce Windows and Linux quality gates`
- `build(release): prepare OxenDock alpha release`

### 3. Code Standards
- Run `cargo fmt --all -- --check` before committing
- Run `cargo test` - all tests must pass
- Run `cargo clippy -- -D warnings`
- Never commit generated build artifacts
- Never commit credentials, access tokens, or secrets
- Never invent fake functionality or data

### 4. Release Process
- Follow `RELEASE_PROCESS.md` for alpha releases
- Create annotated Git tags: `git tag -a v0.x.x -m "OxenDock v0.x.x"`
- Push tag: `git push origin v0.x.x`
- Verify GitHub Release and artifacts

### 5. Issue Guidelines
- Use descriptive issue titles
- Include reproduction steps for bugs
- Specify OS and Rust version
- Never request fake features or data

## What to Work On

### Current Focus (Phase 1)
- Stabilize existing GUI foundation
- Improve host system monitoring
- Add unit tests
- Polish UI and theming

### Planned (Phases 2-4)
- Docker Engine API integration (Bollard)
- Container CRUD operations
- Image and volume management
- Cloud registry integration

## Questions?

If you have questions, please open an issue on the GitHub repository
or contact the maintainer directly.