// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Docker volume management and container mount cross-referencing.

use bollard::Docker;
use bollard::models::{ContainerSummary, Volume, VolumeCreateRequest};
use bollard::query_parameters::{PruneVolumesOptionsBuilder, RemoveVolumeOptionsBuilder};
use std::collections::{HashMap, HashSet};

/// Specification for creating a Docker volume.
#[derive(Debug, Clone, Default)]
pub struct CreateVolumeSpec {
    pub name: String,
    pub driver: String,
    pub driver_opts: Vec<(String, String)>,
    pub labels: Vec<(String, String)>,
}

impl CreateVolumeSpec {
    pub fn build_request(&self) -> VolumeCreateRequest {
        let driver_opts: HashMap<String, String> = self
            .driver_opts
            .iter()
            .filter(|(k, _)| !k.trim().is_empty())
            .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
            .collect();
        let labels: HashMap<String, String> = self
            .labels
            .iter()
            .filter(|(k, _)| !k.trim().is_empty())
            .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
            .collect();

        VolumeCreateRequest {
            name: if self.name.trim().is_empty() {
                None
            } else {
                Some(self.name.trim().to_string())
            },
            driver: if self.driver.trim().is_empty() {
                Some("local".into())
            } else {
                Some(self.driver.trim().to_string())
            },
            driver_opts: if driver_opts.is_empty() {
                None
            } else {
                Some(driver_opts)
            },
            labels: if labels.is_empty() {
                None
            } else {
                Some(labels)
            },
            cluster_volume_spec: None,
        }
    }
}

/// Build a map of `volume_name -> Vec<container_name>` from the live container list.
pub fn volume_usage_map(containers: &[ContainerSummary]) -> HashMap<String, Vec<String>> {
    let mut map: HashMap<String, HashSet<String>> = HashMap::new();
    for container in containers {
        let cname = crate::docker::containers::container_display_name(container).to_string();
        if let Some(mounts) = &container.mounts {
            for mount in mounts {
                if let Some(vol_name) = &mount.name
                    && !vol_name.is_empty()
                {
                    map.entry(vol_name.clone())
                        .or_default()
                        .insert(cname.clone());
                }
            }
        }
    }
    map.into_iter()
        .map(|(k, set)| {
            let mut v: Vec<String> = set.into_iter().collect();
            v.sort();
            (k, v)
        })
        .collect()
}

// --- Async Docker Engine API operations ---

pub async fn list_all(client: &Docker) -> Result<Vec<Volume>, String> {
    let resp = client
        .list_volumes(None::<bollard::query_parameters::ListVolumesOptions>)
        .await
        .map_err(|e| e.to_string())?;
    Ok(resp.volumes.unwrap_or_default())
}

pub async fn create(client: &Docker, spec: &CreateVolumeSpec) -> Result<Volume, String> {
    client
        .create_volume(spec.build_request())
        .await
        .map_err(|e| e.to_string())
}

pub async fn inspect(client: &Docker, name: &str) -> Result<Volume, String> {
    client.inspect_volume(name).await.map_err(|e| e.to_string())
}

pub async fn remove(client: &Docker, name: &str, force: bool) -> Result<(), String> {
    let options = RemoveVolumeOptionsBuilder::default().force(force).build();
    client
        .remove_volume(name, Some(options))
        .await
        .map_err(|e| e.to_string())
}

pub async fn prune(client: &Docker) -> Result<(usize, u64), String> {
    let options = PruneVolumesOptionsBuilder::default().build();
    let res = client
        .prune_volumes(Some(options))
        .await
        .map_err(|e| e.to_string())?;
    let count = res.volumes_deleted.map(|v| v.len()).unwrap_or(0);
    let reclaimed = res.space_reclaimed.unwrap_or(0).max(0) as u64;
    Ok((count, reclaimed))
}
