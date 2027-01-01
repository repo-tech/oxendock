<!--
Copyright © 2026-2027 OxenDock
Created by Himanshu Gupta (Repo-Tech).
All rights reserved except as permitted by the MIT License.
-->

# OxenDock Release Guide

## Release Workflow

### CI Triggers

- **`ci.yml`**: Triggers on pushes to `main` and `feature/secure-ai-reliability`,
  and pull requests targeting those branches
  - Checks formatting (`cargo fmt --all -- --check`)
  - Compiles the workspace (`cargo check --workspace`)
  - Runs all workspace test targets (`cargo test --workspace --all-targets`)
  - Runs strict Clippy (`cargo clippy --workspace --all-targets --all-features -- -D warnings`)
  - Builds release (`cargo build --release`)

- **`release.yml`**: Triggers on version tags (`v*`)
  - Checks out the exact tag commit
  - Verifies tag/version consistency and that the tagged commit is on `main`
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
git ls-remote --tags origin "v0.x.x"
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
| `OxenDock-v<version>-windows-x86_64.exe` | Release build binary |
| `OxenDock-v<version>-windows-x86_64.exe.sha256` | Binary SHA-256 checksum |
| `OxenDock-Setup-v<version>-x64.msi` | Windows installer |
| `OxenDock-Setup-v<version>-x64.msi.sha256` | Installer SHA-256 checksum |
| `CHANGELOG.md` | Release notes |
| `RELEASE_PROCESS.md` | Workflow documentation |

### Current Release Status

- Repository source version is `0.3.2`; the repository contains tag `v0.3.2`.
- Verify the GitHub Releases page for published artifacts; a repository tag alone
  does not prove that an installer or binary is published.
- Docker Desktop restart recovery is not verified against a live Engine in the
  current environment.
- A live Docker Engine test is required; integration tests explicitly skip when
  no daemon is reachable.
- Linux/macOS native package and installation validation remain pending.
- Windows MSI install/upgrade/uninstall lifecycle validation remains pending.

### Versioning

This project follows Semantic Versioning (MAJOR.MINOR.PATCH):

- **0.1.0**: Alpha — Foundation release
- **0.2.0**: Beta — Container engine integration
- **0.3.2**: Current repository version; release readiness still depends on the gates below
- **1.0.0**: Stable — Full feature set

### Version Consistency

At release time these must match:
- `Cargo.toml` package version
- `APP_VERSION` constant (from `env!("CARGO_PKG_VERSION")`)
- `Cargo.lock` package version
- Git tag (`v<version>`)
- CHANGELOG.md release entry
- README source version and published-release references

Before publication, confirm that source metadata, tag, changelog, and actual
release artifacts agree. A tag does not establish that an artifact was published.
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
