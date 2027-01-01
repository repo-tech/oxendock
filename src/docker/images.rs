// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Local image management, inspection, layer history, tagging, pruning, and real layer progress.

use bollard::Docker;
use bollard::models::{
    CreateImageInfo, ImageHistoryResponseItem, ImageInspect, ImageSearchResponseItem, ImageSummary,
};
use bollard::query_parameters::{
    ListImagesOptionsBuilder, PruneImagesOptionsBuilder, RemoveImageOptionsBuilder,
    SearchImagesOptionsBuilder, TagImageOptionsBuilder,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Filter for the Images inventory table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImageFilter {
    #[default]
    All,
    Tagged,
    Dangling,
}

impl ImageFilter {
    pub fn label(self) -> &'static str {
        match self {
            ImageFilter::All => "All",
            ImageFilter::Tagged => "Tagged",
            ImageFilter::Dangling => "Untagged",
        }
    }

    pub fn all() -> [ImageFilter; 3] {
        [ImageFilter::All, ImageFilter::Tagged, ImageFilter::Dangling]
    }
}

/// Real per-layer progress reported directly by Docker Engine during pull/push.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImageLayerProgress {
    pub id: String,
    pub status: String,
    pub current: Option<u64>,
    pub total: Option<u64>,
}

impl ImageLayerProgress {
    /// Returns a real ratio `[0.0, 1.0]` only when Docker reported both `current` and `total > 0`.
    pub fn real_fraction(&self) -> Option<f32> {
        match (self.current, self.total) {
            (Some(c), Some(t)) if t > 0 => Some((c as f64 / t as f64).clamp(0.0, 1.0) as f32),
            _ => None,
        }
    }
}

/// Aggregate real progress for an active image pull or push operation.
#[derive(Debug, Clone, Default)]
pub struct ImageTransferState {
    pub transfer_id: String,
    pub reference: String,
    pub operation: String, // "Pull" or "Push"
    pub registry_id: Option<String>,
    pub active: bool,
    pub layers: HashMap<String, ImageLayerProgress>,
    pub layer_order: Vec<String>,
    pub last_status: String,
    pub error: Option<String>,
}

impl ImageTransferState {
    pub fn new(reference: String, operation: &str) -> Self {
        Self {
            transfer_id: String::new(),
            reference,
            operation: operation.into(),
            registry_id: None,
            active: true,
            layers: HashMap::new(),
            layer_order: Vec::new(),
            last_status: format!("{operation} starting..."),
            error: None,
        }
    }

    pub fn new_with_registry(
        transfer_id: String,
        reference: String,
        operation: &str,
        registry_id: Option<String>,
    ) -> Self {
        Self {
            transfer_id,
            registry_id,
            ..Self::new(reference, operation)
        }
    }

    pub fn update_layer(&mut self, layer: ImageLayerProgress) {
        if !layer.status.is_empty() {
            self.last_status = if layer.id.is_empty() {
                layer.status.clone()
            } else {
                format!("{}: {}", layer.id, layer.status)
            };
        }
        if !layer.id.is_empty() {
            if !self.layers.contains_key(&layer.id) {
                self.layer_order.push(layer.id.clone());
            }
            self.layers.insert(layer.id.clone(), layer);
        }
    }

    pub fn matches_transfer(&self, transfer_id: &str) -> bool {
        self.transfer_id == transfer_id
    }

    /// Returns total bytes downloaded / total known bytes ONLY if at least one layer reported totals.
    pub fn aggregate_real_bytes(&self) -> Option<(u64, u64)> {
        let mut current_sum = 0u64;
        let mut total_sum = 0u64;
        let mut saw_total = false;
        for layer in self.layers.values() {
            if let Some(t) = layer.total
                && t > 0
            {
                saw_total = true;
                total_sum = total_sum.saturating_add(t);
                current_sum = current_sum.saturating_add(layer.current.unwrap_or(0).min(t));
            }
        }
        if saw_total && total_sum > 0 {
            Some((current_sum, total_sum))
        } else {
            None
        }
    }
}

/// Docker reports some image pull failures as successful JSON stream records with `errorDetail`.
/// Bollard deserializes those records, so callers must check this field as well as stream errors.
pub fn pull_stream_error(info: &CreateImageInfo) -> Option<String> {
    info.error_detail
        .as_ref()
        .and_then(|detail| detail.message.as_deref())
        .map(str::trim)
        .filter(|message| !message.is_empty())
        .map(str::to_owned)
}

pub fn split_repo_tag(repo_tag: &str) -> (&str, &str) {
    if repo_tag == "<none>:<none>" {
        return ("<untagged>", "<none>");
    }
    // Handle registries with ports like localhost:5000/app:v1
    if let Some((left, right)) = repo_tag.rsplit_once(':')
        && !right.contains('/')
    {
        return (left, right);
    }
    (repo_tag, "latest")
}

pub fn is_dangling(image: &ImageSummary) -> bool {
    image.repo_tags.is_empty()
        || image
            .repo_tags
            .iter()
            .all(|t| t == "<none>:<none>" || t.trim().is_empty())
}

pub fn short_image_id(id: &str) -> &str {
    let stripped = id.trim_start_matches("sha256:");
    if stripped.len() > 12 {
        &stripped[..12]
    } else {
        stripped
    }
}

// --- Async Docker Engine API operations ---

pub async fn list_all(client: &Docker) -> Result<Vec<ImageSummary>, String> {
    let options = ListImagesOptionsBuilder::default().all(false).build();
    client
        .list_images(Some(options))
        .await
        .map_err(|e| e.to_string())
}

pub async fn inspect(client: &Docker, image_ref: &str) -> Result<ImageInspect, String> {
    client
        .inspect_image(
            image_ref,
            None::<bollard::query_parameters::InspectImageOptions>,
        )
        .await
        .map_err(|e| e.to_string())
}

pub async fn history(
    client: &Docker,
    image_ref: &str,
) -> Result<Vec<ImageHistoryResponseItem>, String> {
    client
        .image_history(image_ref)
        .await
        .map_err(|e| e.to_string())
}

pub async fn tag(
    client: &Docker,
    source: &str,
    target_repo: &str,
    target_tag: &str,
) -> Result<(), String> {
    let repo = target_repo.trim();
    if repo.is_empty() {
        return Err("Target repository cannot be empty.".into());
    }
    let tag_val = if target_tag.trim().is_empty() {
        "latest"
    } else {
        target_tag.trim()
    };
    let options = TagImageOptionsBuilder::default()
        .repo(repo)
        .tag(tag_val)
        .build();
    client
        .tag_image(source, Some(options))
        .await
        .map_err(|e| e.to_string())
}

pub async fn remove(client: &Docker, image_ref: &str, force: bool) -> Result<(), String> {
    let options = RemoveImageOptionsBuilder::default()
        .force(force)
        .noprune(false)
        .build();
    client
        .remove_image(image_ref, Some(options), None)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub async fn prune(client: &Docker, dangling_only: bool) -> Result<(usize, i64), String> {
    let mut builder = PruneImagesOptionsBuilder::default();
    if !dangling_only {
        let mut filters = HashMap::new();
        filters.insert("dangling".to_string(), vec!["false".to_string()]);
        builder = builder.filters(&filters);
    }
    let res = client
        .prune_images(Some(builder.build()))
        .await
        .map_err(|e| e.to_string())?;
    let count = res.images_deleted.map(|v| v.len()).unwrap_or(0);
    let reclaimed = res.space_reclaimed.unwrap_or(0);
    Ok((count, reclaimed))
}

pub async fn search(
    client: &Docker,
    term: &str,
    limit: i32,
) -> Result<Vec<ImageSearchResponseItem>, String> {
    let trimmed = term.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let options = SearchImagesOptionsBuilder::default()
        .term(trimmed)
        .limit(limit.clamp(1, 50))
        .build();
    client
        .search_images(options)
        .await
        .map_err(|e| e.to_string())
}
