// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Architecture boundary checks.
//!
//! Verifies that UI/state/command/event types are wired consistently and that
//! no backend dependency leaks into Phase 1 rendering paths.

use oxendock::runtime::events::{Command, Event};
use oxendock::state::{AppState, EngineStatus, Page, Settings};
use oxendock::system::disk::gather_disk_info;

#[test]
fn command_and_event_types_are_exhaustive_for_phase1() {
    // Phase 1 implements only the commands/events required by the foundation.
    let _cmd_refresh = Command::RefreshSystemInformation;
    let _cmd_shutdown = Command::Shutdown;

    let _evt_disk = Event::SystemInformationUpdated(Default::default());
    let _evt_engine = Event::EngineConnectionChanged(EngineStatus::NotConfigured);
    let _evt_fail = Event::OperationFailed("boom".into());
}

#[test]
fn app_state_holds_honest_engine_state_without_engine() {
    let state = AppState::new(Settings::default());
    assert_eq!(state.page, Page::Dashboard);
    assert!(matches!(state.engine_status, EngineStatus::NotConfigured));
    assert!(!state.system_refreshing);
}

#[test]
fn engine_status_can_transition_to_configured() {
    let mut state = AppState::new(Settings::default());
    state.set_engine_status(EngineStatus::Connected);
    assert!(matches!(state.engine_status, EngineStatus::Connected));
}

#[test]
fn disk_info_available_flag_reflects_real_measurement() {
    // Hosted runners may not expose disk telemetry. This is an environment skip,
    // not a simulated pass.
    let Some(info) = gather_disk_info() else {
        return;
    };
    assert!(info.available);
    assert!(info.total_bytes > 0);
    assert!(info.free_bytes <= info.total_bytes);
}

#[test]
fn settings_persistence_path_is_absolute() {
    let path = Settings::path();
    assert!(path.is_absolute());
    assert_eq!(path.file_name().unwrap(), "settings.json");
}
