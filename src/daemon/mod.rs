// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! OxenDock daemon core, protocol, IPC, and client.

pub mod config;
pub mod protocol;
pub mod transport;

pub use config::{DaemonConfig, IpcTransport};
pub use protocol::{DaemonRequest, DaemonResponse};
pub use transport::{DaemonClient, DaemonStatus};
