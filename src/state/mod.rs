//! Application state.
//!
//! State is kept strictly separate from rendering. The UI reads state; it never
//! mutates it directly. All mutations flow through commands handled by the app.

pub mod app_state;
pub mod settings;

pub use app_state::{AppState, DiskInfo, EngineStatus, Page};
pub use settings::Settings;
