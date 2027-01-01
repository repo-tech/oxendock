// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! OxenDock library crate.
//!
//! Exposes application state, system information, runtime events, and the
//! desktop app for integration testing. The binary entry point lives in
//! src/main.rs.

pub mod ai;
pub mod app;
pub mod cloud;
pub mod config;
pub mod constants;
pub mod daemon;
pub mod docker;
pub mod runtime;
pub mod state;
pub mod system;
pub mod ui;

pub use app::OxenDockApp;
pub use constants::{APP_NAME, APP_TAGLINE, APP_VERSION};
pub use runtime::events::{Command, Event};
pub use state::{AppState, DiskInfo, EngineStatus, Page, Settings};
pub use system::disk::{format_bytes, gather_disk_info};
