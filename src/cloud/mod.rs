//! Cloud and container registry integration.

pub mod authentication;
pub mod docker_hub;
pub mod pull;
pub mod search;

pub use authentication::{RegistryProfile, credential_store_status};
pub use search::RegistrySearchResult;
