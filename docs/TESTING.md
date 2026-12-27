# OxenDock Testing Guide

## Test Suite

### Unit Tests

The project includes unit and integration coverage for application state,
architecture boundaries, and Docker daemon availability.

```powershell

### Daemon and IPC Tests

```powershell
cargo test --workspace
cargo run --bin oxendockd
cargo run --bin oxendock -- daemon status
cargo run --bin oxendock -- version
cargo run --bin oxendock -- info
cargo run --bin oxendock -- daemon stop
```powershell
# Run all unit tests
cargo test

# Run specific test file
cargo test --test state_tests
cargo test --test architecture_tests
```

### Test Results (Current)

| Test Name | Status | Description |
|-----------|--------|-------------|
| `test_command_and_event_types_are_exhaustive_for_phase1` | ✅ Pass | Verifies command/event type coverage |
| `test_app_state_holds_honest_engine_state_without_engine` | ✅ Pass | Verifies AppState engine state defaults |
| `test_engine_status_can_transition_to_configured` | ✅ Pass | Verifies EngineStatus transitions |
| `test_disk_info_available_flag_reflects_real_measurement` | ✅ Pass | Verifies disk info reflects real measurement |
| `test_settings_persistence_path_is_absolute` | ✅ Pass | Verifies settings JSON path is absolute |
| Docker daemon probe | ✅ Pass/skips | Real Docker probe skips when Docker is unavailable |
| `test_default_app_state_is_dashboard` | ✅ Pass | Verifies default app state is Dashboard |
| `test_storage_percentage_calculation` | ✅ Pass | Verifies usage_percent() clamping |

### Test Coverage

**Covered:**
- AppState structure and defaults
- EngineStatus enum and label() method
- DiskInfo and usage_percent() calculation
- Settings persistence path
- Page ordering and titles
- Format bytes human-readable
- Engine status labels

**Not Covered (Phase 2+):**
- Docker API integration tests
- Container CRUD operations
- Image management tests
- Volume management tests

## Quality Gates

### Mandatory Checks (run before every commit)

```powershell
cargo fmt --all -- --check    # Formatting
cargo check                   # Compilation check
cargo test                    # Unit tests
cargo clippy -- -D warnings   # Linting
cargo build --release         # Release build
```

### CI Pipeline

The GitHub Actions workflows verify:
- `ci.yml`: Formatting, compilation, tests, clippy, release build
- `release.yml`: Release on v* tags, artifact publishing

### Running Tests Locally

```powershell
# Full test suite
cargo test

# Architecture tests only
cargo test --test architecture_tests

# State tests only
cargo test --test state_tests

# Specific test
cargo test test_storage_percentage_calculation
```

## Testing Philosophy

- **Honest testing**: Tests verify actual behavior, never simulate fake metrics
- **Regression prevention**: Tests catch unintended changes to existing functionality
- **No fake data**: Tests never use simulated or invented container/metric data
- **State consistency**: Tests verify state transitions and invariants are maintained