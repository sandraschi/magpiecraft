//! Jellyfin metadata harvest: read-only HTTP GET against a running server.
//!
//! Nothing in this module writes to Jellyfin's data directory or database.
//! Optional `MAGPIECRAFT_JELLYFIN_API_KEY` (or `X-Emby-Token`) unlocks the full
//! library listing; without a key, harvest returns `not_configured` when the
//! server requires authentication.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

use crate::apps::http_get_with_token;
use crate::{ToolError, ToolResult};

/// Selected Jellyfin fields for one file path (from the Items API `Path` field).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JellyfinItemMetadata {
    pub title: Option<String>,
    pub year: Option<i32>,
    pub summary: Option<String>,
    pub rating: Option<f64>,
    pub studio: Option<String>,
    pub content_rating: Option<String>,
    pub series: Option<String>,
}

/// Default Jellyfin URL; override with `MAGPIECRAFT_JELLYFIN_URL`.
pub fn jellyfin_base_url() -> String {
    std::env::var("MAGPIECRAFT_JELLYFIN_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "http://127.0.0.1:8096".to_string())
        .trim_end_matches('/')
        .to_string()
}

pub fn jellyfin_api_key() -> Option<String> {
    std::env::var("MAGPIECRAFT_JELLYFIN_API_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            std::env::var("JELLYFIN_API_KEY")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
}

/// Canonical Windows path for API `Path` matching (same rules as Plex).
pub fn canon_media_path(path: &str) -> String {
    let mut s = path.replace('/', "\\");
    let b = s.as_bytes();
    if b.len() > 2 && b[1] == b':' && b[2] != b'\\' && b[0].is_ascii_alphabetic() {
        s.insert(2, '\\');
    }
    s
}

/// In-memory path index built from one or more paginated Items responses.
pub struct JellyfinIndex {
    by_path: HashMap<String, JellyfinItemMetadata>,
}

impl JellyfinIndex {
    /// Fetch every movie, episode and audio item with a filesystem `Path`.
    pub fn load() -> ToolResult<Self> {
        let base = jellyfin_base_url();
        let token = jellyfin_api_key();
        let pub_url = format!("{base}/System/Info/Public");
        http_get_with_token(&pub_url, token.as_deref(), 5).map_err(|e| {
            if matches!(e, ToolError::Missing(_)) {
                ToolError::Missing(
                    "curl (needed for Jellyfin HTTP harvest; install curl or use Plex harvest)"
                        .to_string(),
                )
            } else {
                e
            }
        })?;
        let mut by_path = HashMap::new();
        let mut start = 0usize;
        let limit = 500usize;
        loop {
            let url = format!(
                "{base}/Items?StartIndex={start}&Limit={limit}&Recursive=true\
                 &IncludeItemTypes=Movie,Episode,Audio\
                 &Fields=Path,ProductionYear,Overview,CommunityRating,OfficialRating,Studios,SeriesName"
            );
            let body = match http_get_with_token(&url, token.as_deref(), 120) {
                Ok(b) => b,
                Err(_e) if token.is_none() && start == 0 => {
                    return Err(ToolError::Missing(
                        "Jellyfin library access needs MAGPIECRAFT_JELLYFIN_API_KEY (read-only token)"
                            .to_string(),
                    ));
                }
                Err(e) => return Err(e),
            };
            let (page, total) = ingest_items_page(&body, &mut by_path)?;
            if page == 0 {
                break;
            }
            start = start.saturating_add(page);
            if start >= total {
                break;
            }
        }
        Ok(JellyfinIndex { by_path })
    }

    pub fn item_count(&self) -> usize {
        self.by_path.len()
    }

    pub fn metadata_for_file(&self, abs: &Path) -> Option<JellyfinItemMetadata> {
        let display = abs.display().to_string();
        let canonical = canon_media_path(&display);
        self.by_path
            .get(&display)
            .or_else(|| self.by_path.get(&canonical))
            .cloned()
    }
}

fn ingest_items_page(
    json: &str,
    out: &mut HashMap<String, JellyfinItemMetadata>,
) -> ToolResult<(usize, usize)> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| ToolError::Parse(e.to_string()))?;
    let items = value
        .get("Items")
        .and_then(|v| v.as_array())
        .ok_or_else(|| ToolError::Parse("no Items array in Jellyfin response".to_string()))?;
    let total = value
        .get("TotalRecordCount")
        .and_then(|v| v.as_u64())
        .map(|n| usize::try_from(n).unwrap_or(usize::MAX))
        .unwrap_or(items.len());
    for item in items {
        let path = item
            .get("Path")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|p| !p.is_empty());
        let Some(path) = path else {
            continue;
        };
        let title = item
            .get("Name")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let year = item
            .get("ProductionYear")
            .and_then(|v| v.as_i64())
            .and_then(|y| i32::try_from(y).ok());
        let summary = item
            .get("Overview")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let rating = item.get("CommunityRating").and_then(|v| v.as_f64());
        let content_rating = item
            .get("OfficialRating")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let studio = item
            .get("Studios")
            .and_then(|v| v.as_array())
            .and_then(|arr| arr.first())
            .and_then(|s| s.get("Name"))
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let series = item
            .get("SeriesName")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let meta = JellyfinItemMetadata {
            title,
            year,
            summary,
            rating,
            studio,
            content_rating,
            series,
        };
        let key = canon_media_path(path);
        out.insert(key, meta);
    }
    Ok((items.len(), total))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn items_page_indexes_by_canonical_path() {
        let json = r#"{
            "Items": [{
                "Type": "Movie",
                "Name": "Test Film",
                "Path": "E:/Movies/test.mkv",
                "ProductionYear": 2020,
                "Overview": "Hello",
                "CommunityRating": 7.5,
                "OfficialRating": "PG-13",
                "Studios": [{ "Name": "StudioX" }]
            }],
            "TotalRecordCount": 1
        }"#;
        let mut map = HashMap::new();
        let (page, total) = ingest_items_page(json, &mut map).unwrap();
        assert_eq!(page, 1);
        assert_eq!(total, 1);
        let meta = map.get("E:\\Movies\\test.mkv").unwrap();
        assert_eq!(meta.title.as_deref(), Some("Test Film"));
        assert_eq!(meta.year, Some(2020));
        assert_eq!(meta.rating, Some(7.5));
        assert_eq!(meta.studio.as_deref(), Some("StudioX"));
    }
}
