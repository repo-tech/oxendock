//! Cloud registry integration.
//!
//! Declared for Phase 4 (Docker Hub). No registry calls are performed in Phase 1.

pub mod authentication;
pub mod docker_hub;
pub mod pull;
pub mod search;
