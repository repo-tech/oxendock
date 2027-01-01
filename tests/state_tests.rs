// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! State and settings unit tests.

use oxendock::state::{AppState, EngineStatus, Page, Settings};
use oxendock::system::disk::format_bytes;

#[test]
fn settings_defaults() {
    let settings = Settings::default();
    assert_eq!(settings.theme, oxendock::state::settings::Theme::Dark);
    assert!(!settings.onboarding_completed);
    assert_eq!(oxendock::state::settings::Theme::selectable().len(), 4);
    assert_eq!(settings.system_refresh_ms, 5000);
    assert!(settings.auto_reconnect);
    assert!(!settings.sidebar_collapsed);
    assert_eq!(settings.version, env!("CARGO_PKG_VERSION"));
}

#[test]
fn page_order_and_titles() {
    let pages = Page::all();
    assert_eq!(pages.len(), 13);
    assert_eq!(pages[0], Page::Dashboard);
    assert_eq!(pages[0].title(), "Overview");
    assert_eq!(pages[1].title(), "Containers");
    assert_eq!(pages[2].title(), "Images");
    assert_eq!(pages[3].title(), "Volumes");
    assert_eq!(pages[4].title(), "Networks");
    assert_eq!(pages[5].title(), "Compose");
    assert_eq!(pages[6].title(), "Registries");
    assert_eq!(pages[7].title(), "Cloud Hub");
    assert_eq!(pages[8].title(), "Oxen AI");
    assert_eq!(pages[9].title(), "Command Center");
    assert_eq!(pages[10].title(), "Resource Monitor");
    assert_eq!(pages[11].title(), "Diagnostics");
    assert_eq!(pages[12].title(), "Settings");
    assert_eq!(Page::Dashboard.index(), 0);
    assert_eq!(Page::Settings.index(), 12);
}

#[test]
fn default_app_state_is_dashboard() {
    let settings = Settings::default();
    let state = AppState::new(settings);
    assert_eq!(state.page, Page::Dashboard);
    assert!(matches!(state.engine_status, EngineStatus::NotConfigured));
    assert!(!state.disk_info.available);
}

#[test]
fn setting_page_changes_navigation() {
    let settings = Settings::default();
    let mut state = AppState::new(settings);
    assert_eq!(state.page, Page::Dashboard);
    state.set_page(Page::Containers);
    assert_eq!(state.page, Page::Containers);
    state.set_page(Page::Networks);
    assert_eq!(state.page, Page::Networks);
    state.set_page(Page::Compose);
    assert_eq!(state.page, Page::Compose);
    state.set_page(Page::Settings);
    assert_eq!(state.page, Page::Settings);
}

#[test]
fn storage_percentage_calculation() {
    let empty = oxendock::state::app_state::DiskInfo {
        name: "C:".into(),
        total_bytes: 0,
        free_bytes: 0,
        used_bytes: 0,
        available: true,
    };
    assert_eq!(empty.usage_percent(), 0.0);

    let half = oxendock::state::app_state::DiskInfo {
        name: "C:".into(),
        total_bytes: 200,
        free_bytes: 100,
        used_bytes: 100,
        available: true,
    };
    assert!((half.usage_percent() - 50.0).abs() < f64::EPSILON);

    let full = oxendock::state::app_state::DiskInfo {
        name: "C:".into(),
        total_bytes: 100,
        free_bytes: 0,
        used_bytes: 100,
        available: true,
    };
    assert!((full.usage_percent() - 100.0).abs() < f64::EPSILON);

    let over = oxendock::state::app_state::DiskInfo {
        name: "C:".into(),
        total_bytes: 100,
        free_bytes: 0,
        used_bytes: 1000,
        available: true,
    };
    assert!((over.usage_percent() - 100.0).abs() < f64::EPSILON);
}

#[test]
fn format_bytes_human_readable() {
    assert_eq!(format_bytes(0), "0 B");
    assert_eq!(format_bytes(1024), "1.00 KB");
    assert!(format_bytes(1024 * 1024).contains("MB"));
    assert!(format_bytes(1024 * 1024 * 1024).contains("GB"));
    assert!(format_bytes(1024u64.pow(4)).contains("TB"));
}

#[test]
fn engine_status_labels() {
    assert_eq!(EngineStatus::NotConfigured.label(), "Not configured");
    assert_eq!(EngineStatus::Connected.label(), "Connected");
    assert_eq!(EngineStatus::Recovering.label(), "Recovering...");
    assert_eq!(EngineStatus::Unavailable.label(), "Unavailable");
    assert_eq!(
        EngineStatus::Disconnected("timeout".into()).label(),
        "Disconnected"
    );
}
