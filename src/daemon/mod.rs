//! OxenDock daemon core, protocol, IPC, and client.

pub mod config;
pub mod protocol;
pub mod transport;

pub use config::{DaemonConfig, IpcTransport};
pub use protocol::{DaemonRequest, DaemonResponse};
pub use transport::{DaemonClient, DaemonStatus};
