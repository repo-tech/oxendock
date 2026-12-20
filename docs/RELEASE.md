# OxenDock Release Guide

## Release Workflow

### CI Triggers

- **`ci.yml`**: Triggers on push to `main` branch
  - Checks formatting (`cargo fmt --all -- --check`)
  - Compiles code (`cargo check`)
  - Runs tests (`cargo test`)
  - Runs clippy (`cargo clippy -- -D warnings`)
  - Builds release (`cargo build --release`)

- **`release.yml`**: Triggers on valid version tags (`v*`)
  - Verifies tag/version consistency
  - Runs release quality gates
  - Builds Windows artifacts
  - Generates SHA-256 checksums
  - Publishes GitHub Release

### Release Quality Gates

All gates must pass before a release:

1. **Git working tree clean** (except release-preparation changes)
2. **Correct branch** (must be `main`)
3. **Current version verified** (from `Cargo.toml`)
4. **Version increment justified** (PATCH for bugs, MINOR for features, MAJOR for breaking changes)
5. **Cargo formatting passes**
6. **Cargo check passes**
7. **Cargo test passes**
8. **Clippy passes**
9. **Windows release build succeeds**
10. **Documentation synchronized**
11. **CHANGELOG updated**
12. **No accidental secrets**
13. **No unresolved release-blocking issues**

### Release Process

**Step 1: Prepare release notes**
- Update `CHANGELOG.md` with changes since last release

**Step 2: Update version metadata**
- Update `Cargo.toml` version
- Ensure `APP_VERSION` consistent

**Step 3: Run complete validation**
- Run `cargo fmt`, `cargo check`, `cargo test`, `cargo clippy`
- Verify Windows build

**Step 4: Commit release preparation**
```bash
git commit -m "chore(release): prepare v0.x.x"
```

**Step 5: Push release commit**
```bash
git push origin main
```

**Step 6: Create annotated Git tag**
```bash
git tag -a v0.x.x -m "OxenDock v0.x.x"
```

**Step 7: Push the tag**
```bash
git push origin v0.x.x
```

**Step 8: Verify tag exists remotely**
```bash
git tag --list --v
```

**Step 9: Create GitHub Release**
- Use `softprops/action-gh-release` workflow
- Tag name: `v0.x.x`
- Release title: `OxenDock v0.x.x — Container Management`
- Include CHANGELOG content
- Upload verified artifacts

**Step 10: Verify release page**
- Version displayed correctly
- Tag linked to commit
- Artifacts downloadable
- Changelog readable
- Known limitations documented

### Release Artifacts

| Asset | Description |
|-------|-------------|
| `oxendock-v0.1.0-windows-x86_64.exe` | Release build binary |
| `oxendock-v0.1.0-windows-x86_64.exe.sha256` | SHA-256 checksum |
| `CHANGELOG.md` | Release notes |
| `RELEASE_PROCESS.md` | Workflow documentation |

### Known Limitations (Alpha - Phase 1)

- No Docker Engine integration (Phase 2 pending)
- No container CRUD operations (Phase 2 pending)
- No image management (Phase 3 pending)
- No volume management (Phase 3 pending)
- Windows only (Linux/macOS not built)
- Early alpha status — not for production use

### Versioning

This project follows Semantic Versioning (MAJOR.MINOR.PATCH):

- **0.1.0**: Alpha — Foundation release (current)
- **0.2.0**: Beta — Container engine integration
- **0.3.0**: Release Candidate — Image & volume management
- **1.0.0**: Stable — Full feature set

### Version Consistency

All these must match:
- `Cargo.toml` package version
- `APP_VERSION` constant (from `env!("CARGO_PKG_VERSION")`)
- `Cargo.lock` package version
- Git tags (e.g., `v0.1.0`)
- CHANGELOG.md first entry
- README version references

## Rollback Procedure

If a release causes issues:

1. Identify the problematic version
2. Create hotfix branch from tagged commit
3. Fix the issue
4. Create new patch version
5. Update CHANGELOG.md
6. Release new version

### Example Rollback

```bash
# From v0.1.1, fix issue, release v0.1.1-patch
git checkout v0.1.1
# ... fix ...
git tag -a v0.1.2 -m "OxenDock v0.1.2 - hotfix"
git push origin v0.1.2
```