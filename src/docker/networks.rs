// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Docker network management (list, create with IPAM, inspect, connect, disconnect, remove, prune).

use bollard::Docker;
use bollard::models::{
    Ipam, IpamConfig, Network, NetworkConnectRequest, NetworkCreateRequest,
    NetworkDisconnectRequest, NetworkInspect,
};
use bollard::query_parameters::{InspectNetworkOptionsBuilder, PruneNetworksOptionsBuilder};

/// Specification for creating a Docker network.
#[derive(Debug, Clone, Default)]
pub struct CreateNetworkSpec {
    pub name: String,
    pub driver: String, // "bridge", "overlay", "macvlan", "ipvlan", "none"
    pub subnet: String,
    pub gateway: String,
    pub internal: bool,
    pub attachable: bool,
}

impl CreateNetworkSpec {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("Network name is required.".into());
        }
        Ok(())
    }

    pub fn build_request(&self) -> NetworkCreateRequest {
        let ipam = if !self.subnet.trim().is_empty() || !self.gateway.trim().is_empty() {
            Some(Ipam {
                driver: Some("default".into()),
                config: Some(vec![IpamConfig {
                    subnet: if self.subnet.trim().is_empty() {
                        None
                    } else {
                        Some(self.subnet.trim().to_string())
                    },
                    gateway: if self.gateway.trim().is_empty() {
                        None
                    } else {
                        Some(self.gateway.trim().to_string())
                    },
                    ip_range: None,
                    auxiliary_addresses: None,
                }]),
                options: None,
            })
        } else {
            None
        };

        NetworkCreateRequest {
            name: self.name.trim().to_string(),
            driver: if self.driver.trim().is_empty() {
                Some("bridge".into())
            } else {
                Some(self.driver.trim().to_string())
            },
            internal: Some(self.internal),
            attachable: Some(self.attachable),
            ipam,
            ..Default::default()
        }
    }
}

/// Extract subnet and gateway summary strings from a `Network`.
pub fn ipam_summary(network: &Network) -> (String, String) {
    ipam_fields(network.ipam.as_ref())
}

/// Extract subnet and gateway summary strings from a `NetworkInspect`.
pub fn ipam_summary_inspect(network: &NetworkInspect) -> (String, String) {
    ipam_fields(network.ipam.as_ref())
}

fn ipam_fields(ipam: Option<&Ipam>) -> (String, String) {
    let mut subnets = Vec::new();
    let mut gateways = Vec::new();
    if let Some(ipam) = ipam
        && let Some(configs) = &ipam.config
    {
        for cfg in configs {
            if let Some(s) = &cfg.subnet
                && !s.is_empty()
            {
                subnets.push(s.as_str());
            }
            if let Some(g) = &cfg.gateway
                && !g.is_empty()
            {
                gateways.push(g.as_str());
            }
        }
    }
    let subnet_str = if subnets.is_empty() {
        "-".into()
    } else {
        subnets.join(", ")
    };
    let gateway_str = if gateways.is_empty() {
        "-".into()
    } else {
        gateways.join(", ")
    };
    (subnet_str, gateway_str)
}

// --- Async Docker Engine API operations ---

pub async fn list_all(client: &Docker) -> Result<Vec<Network>, String> {
    client.list_networks(None).await.map_err(|e| e.to_string())
}

pub async fn create(client: &Docker, spec: &CreateNetworkSpec) -> Result<String, String> {
    spec.validate()?;
    let resp = client
        .create_network(spec.build_request())
        .await
        .map_err(|e| e.to_string())?;
    Ok(resp.id)
}

pub async fn inspect(client: &Docker, network_id: &str) -> Result<NetworkInspect, String> {
    let options = InspectNetworkOptionsBuilder::default()
        .verbose(true)
        .build();
    client
        .inspect_network(network_id, Some(options))
        .await
        .map_err(|e| e.to_string())
}

pub async fn remove(client: &Docker, network_id: &str) -> Result<(), String> {
    client
        .remove_network(network_id)
        .await
        .map_err(|e| e.to_string())
}

pub async fn connect(client: &Docker, network_id: &str, container_id: &str) -> Result<(), String> {
    let request = NetworkConnectRequest {
        container: container_id.to_string(),
        endpoint_config: None,
    };
    client
        .connect_network(network_id, request)
        .await
        .map_err(|e| e.to_string())
}

pub async fn disconnect(
    client: &Docker,
    network_id: &str,
    container_id: &str,
    force: bool,
) -> Result<(), String> {
    let request = NetworkDisconnectRequest {
        container: container_id.to_string(),
        force: Some(force),
    };
    client
        .disconnect_network(network_id, request)
        .await
        .map_err(|e| e.to_string())
}

pub async fn prune(client: &Docker) -> Result<usize, String> {
    let options = PruneNetworksOptionsBuilder::default().build();
    let res = client
        .prune_networks(Some(options))
        .await
        .map_err(|e| e.to_string())?;
    Ok(res.networks_deleted.map(|v| v.len()).unwrap_or(0))
}
