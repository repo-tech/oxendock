// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Registry-aware pull/push helpers using Bollard credentials.

use bollard::auth::DockerCredentials;

pub fn resolve_credentials(
    registry_id: Option<&str>,
    profiles: &[crate::cloud::authentication::RegistryProfile],
) -> Result<Option<DockerCredentials>, String> {
    let Some(id) = registry_id.filter(|s| !s.trim().is_empty()) else {
        return Ok(None);
    };
    let Some(profile) = profiles.iter().find(|p| p.id == id) else {
        return Err("Selected registry profile was not found.".into());
    };
    if !profile.has_saved_credential {
        return Err(format!(
            "No saved credentials for registry '{}'. Sign in on the Registries page first.",
            profile.label
        ));
    }
    crate::cloud::authentication::build_credentials(profile).map(Some)
}
