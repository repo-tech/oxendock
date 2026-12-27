# OxenDock Release Process

## Overview

This document describes the repeatable release workflow for OxenDock. A release may only proceed when all release gates pass.

### Release Gates (must all pass before release)

1. Git working tree is clean, except for intentional release-preparation changes.
2. Correct branch is selected (must be `main`).
3. Current version is verified (from `Cargo.toml`).
4. Version increment is justified (PATCH for bugs, MINOR for features, MAJOR for breaking changes).
5. Cargo formatting passes (`cargo fmt --all -- --check`).
6. Cargo check passes.
7. Cargo test passes.
8. Clippy passes.
9. Windows release build succeeds.
10. Documentation is synchronized.
11. CHANGELOG is updated.
12. No accidental secrets exist.
13. No unresolved release-blocking issues exist.

### Release Procedure

**Step 1: Prepare release notes**
Update `CHANGELOG.md` with changes since the last release.

**Step 2: Update version metadata**
Update `Cargo.toml` version and any application version constants.

**Step 3: Run complete validation**
Run `cargo fmt`, `cargo check`, `cargo test`, `cargo clippy`, and verify Windows build.

**Step 4: Commit release preparation**
```bash
git commit -m "chore(release): prepare v0.x.x"
```

**Step 5: Push release commit**
```bash
git push origin main
```

**Step 6: Create an annotated Git tag**
```bash
git tag -a v0.x.x -m "OxenDock v0.x.x"
```

**Step 7: Push the tag**
```bash
git push origin v0.x.x
```

**Step 8: Verify the tag exists remotely**
```bash
git tag --list --v
```

**Step 9: Create the GitHub Release**
Use GitHub CLI or manually create a release on GitHub.

**Step 10: Attach verified release assets**
Upload the Windows release binary and checksums.

**Step 11: Verify release page, tag, version and downloadable assets**
Ensure the release page displays correct version, tag, and downloadable files.

### Release Artifact

Tagged builds must publish:

- `OxenDock-v<version>-windows-x86_64.exe`
- `OxenDock-v<version>-windows-x86_64.exe.sha256`

The checksum is generated from the actual release binary produced by the tag workflow.