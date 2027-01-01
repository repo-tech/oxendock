// Copyright © 2026-2027 OxenDock
// Created by Himanshu Gupta (Repo-Tech).
// All rights reserved except as permitted by the MIT License.

//! Registry search types and helpers.

use bollard::models::ImageSearchResponseItem;
use serde::{Deserialize, Serialize};

/// Display-friendly search result item from Docker Hub.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistrySearchResult {
    pub name: String,
    pub description: String,
    pub star_count: i64,
    pub is_official: bool,
}

impl From<ImageSearchResponseItem> for RegistrySearchResult {
    fn from(item: ImageSearchResponseItem) -> Self {
        Self {
            name: item.name.unwrap_or_default(),
            description: item.description.unwrap_or_default(),
            star_count: item.star_count.unwrap_or(0),
            is_official: item.is_official.unwrap_or(false),
        }
    }
}
