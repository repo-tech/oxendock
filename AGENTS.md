# OxenDock

A lightweight Rust-native desktop container management platform.

## Git Workflow

This project follows a solo-developer-friendly Git strategy with the following rules:

### Branches

- **main**: Stable integration branch. Must remain buildable. Production releases originate here.
- **feature/***: New functionality.
- **fix/***: Bug fixes.
- **perf/***: Performance work.
- **release/***: Release preparation when needed.

### Commit Policy (Conventional Commits)

All commits must use Conventional Commits format:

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

### Rules

- Never force-push.
- Never rewrite published history.
- Never delete branches without checking their status.
- Never overwrite remote work.
- Use pull requests for substantial changes when practical.
- Preserve `main` as a stable branch.
- Every commit must represent one coherent engineering change.
- Use descriptive commit messages.
- Never use meaningless messages such as "update", "changes", "final", or "fix stuff".
- Do not combine unrelated changes.
- Do not commit generated build artifacts.
- Never commit credentials, access tokens, private keys, or secrets.
- Preserve unrelated user modifications.
- Inspect staged changes before committing.
- Stage only files belonging to the intended change.

### Milestone Commit Policy

After every meaningful and verified development milestone:

1. Inspect Git status.
2. Review the diff.
3. Run relevant validation (cargo fmt, check, tests, clippy).
4. Stage only intended files.
5. Create a Conventional Commit.
6. Push the commit to the configured remote branch.
7. Verify the remote contains the pushed commit.

Meaningful milestones include:
- New working module.
- New application functionality.
- Completed UI page.
- Container engine integration.
- Bug fix.
- Performance improvement.
- Test coverage improvement.
- Architecture change.
- Documentation milestone.
- Build and release configuration change.

Do not create commits for:
- Temporary debugging changes.
- Incomplete experiments.
- Unverified generated files.
- Empty changes.
- Repeated formatting noise without meaningful value.

For incomplete but important work, use a clearly labeled checkpoint on a development branch only when it is coherent and safe to publish. Never represent unfinished work as production-ready.

Do not wait until the end of an entire phase to commit all changes together. Push verified milestones regularly.

### Release Readiness

A release may only proceed when all gates pass (see RELEASE_PROCESS.md for details). Stable releases must be created only after all release gates pass.

## Versioning

Uses Semantic Versioning (MAJOR.MINOR.PATCH):
- 0.1.0, 0.2.0, 0.2.1, 0.3.0, 1.0.0

PATCH: Backward-compatible bug fixes.
MINOR: New backward-compatible functionality.
MAJOR: Breaking changes.