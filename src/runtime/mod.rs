//! Background runtime.
//!
//! Owns the single Tokio executor and the command/event channel endpoints used
//! to keep the UI thread free of blocking work.

pub mod events;
pub mod executor;

pub use events::{Command, Event};
pub use executor::Runtime;
