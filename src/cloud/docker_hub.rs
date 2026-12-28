//! Docker Hub image search integration via Docker Engine API.

use bollard::Docker;
use bollard::models::ImageSearchResponseItem;

pub async fn search_hub(
    client: &Docker,
    query: &str,
    limit: i32,
) -> Result<Vec<ImageSearchResponseItem>, String> {
    crate::docker::images::search(client, query, limit).await
}
