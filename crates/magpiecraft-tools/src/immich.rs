//! Immich metadata harvest: read-only queries against a running Immich server.
//!
//! MagpieCraft never uploads, edits, tags or deletes anything in Immich. The
//! only calls are `GET /api/server/ping`, `GET /api/albums` and
//! `POST /api/search/metadata` (a query; Immich has no GET listing with
//! original paths). Give MagpieCraft a scoped API key with only `asset.read`,
//! `album.read` and `person.read` and Immich itself enforces read-only.
//!
//! Configuration (environment):
//! - `MAGPIECRAFT_IMMICH_URL` (default `http://127.0.0.1:2283`)
//! - `MAGPIECRAFT_IMMICH_API_KEY` (or `IMMICH_API_KEY`)
//! - `MAGPIECRAFT_IMMICH_PATH_MAP`: `server_prefix=local_prefix` pairs separated
//!   by `;`, e.g. `/mnt/photos=D:\Photos;/usr/src/app/upload=E:\immich`. Immich
//!   reports container paths; the map turns them into the paths MagpieCraft
//!   scanned. Without a map, raw paths are tried and then a unique
//!   file-name-plus-size match.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

use crate::apps::{http_get_with_header, http_post_json};
use crate::jellyfin::canon_media_path;
use crate::{ToolError, ToolResult};

/// Assets per search page (Immich allows 1 to 1000).
const PAGE_SIZE: usize = 1000;
/// Hard stop so a misbehaving server cannot loop forever.
const MAX_PAGES: usize = 5000;

/// Selected Immich fields for one asset.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ImmichAssetMetadata {
    pub taken_at: Option<String>,
    pub description: Option<String>,
    pub location: Option<String>,
    pub camera: Option<String>,
    pub rating: Option<f64>,
    pub favorite: bool,
    pub people: Vec<String>,
    pub albums: Vec<String>,
}

pub fn immich_base_url() -> String {
    std::env::var("MAGPIECRAFT_IMMICH_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "http://127.0.0.1:2283".to_string())
        .trim_end_matches('/')
        .to_string()
}

pub fn immich_api_key() -> Option<String> {
    ["MAGPIECRAFT_IMMICH_API_KEY", "IMMICH_API_KEY"]
        .iter()
        .filter_map(|n| std::env::var(n).ok())
        .map(|s| s.trim().to_string())
        .find(|s| !s.is_empty())
}

/// Server path prefix to local path prefix rewrites.
#[derive(Debug, Clone, Default)]
pub struct PathMap {
    pairs: Vec<(String, String)>,
}

impl PathMap {
    /// Parse `server=local;server=local`. Blank or malformed pairs are skipped.
    pub fn parse(spec: &str) -> Self {
        let mut pairs: Vec<(String, String)> = spec
            .split(';')
            .filter_map(|pair| {
                let (server, local) = pair.split_once('=')?;
                let server = server.trim().replace('\\', "/");
                let server = server.trim_end_matches('/').to_string();
                let local = local.trim().to_string();
                if server.is_empty() || local.is_empty() {
                    return None;
                }
                Some((server, local))
            })
            .collect();
        // Longest prefix first, so /mnt/photos/raw wins over /mnt/photos.
        pairs.sort_by_key(|p| std::cmp::Reverse(p.0.len()));
        PathMap { pairs }
    }

    pub fn from_env() -> Self {
        Self::parse(&std::env::var("MAGPIECRAFT_IMMICH_PATH_MAP").unwrap_or_default())
    }

    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    /// Rewrite one server path, or `None` when no prefix applies.
    pub fn to_local(&self, server_path: &str) -> Option<String> {
        let norm = server_path.replace('\\', "/");
        for (server, local) in &self.pairs {
            let Some(rest) = norm.strip_prefix(server.as_str()) else {
                continue;
            };
            // Prefix must end on a path boundary: /mnt/photos is not /mnt/photos2.
            if !(rest.is_empty() || rest.starts_with('/')) {
                continue;
            }
            let local = local.trim_end_matches(['\\', '/']);
            return Some(format!("{local}{rest}"));
        }
        None
    }
}

/// Windows paths compare case-insensitively.
fn path_key(path: &str) -> String {
    canon_media_path(path).to_lowercase()
}

fn name_key(name: &str, size: i64) -> (String, i64) {
    (name.to_lowercase(), size)
}

/// Asset index keyed by local path, with a file-name-plus-size fallback.
#[derive(Debug, Default)]
pub struct ImmichIndex {
    assets: Vec<ImmichAssetMetadata>,
    by_id: HashMap<String, usize>,
    by_path: HashMap<String, usize>,
    /// `None` marks an ambiguous name and size: never guess between twins.
    by_name_size: HashMap<(String, i64), Option<usize>>,
    map: PathMap,
}

impl ImmichIndex {
    pub fn new(map: PathMap) -> Self {
        ImmichIndex {
            map,
            ..ImmichIndex::default()
        }
    }

    /// Fetch every asset (with EXIF and people) and album membership.
    pub fn load() -> ToolResult<Self> {
        let base = immich_base_url();
        let key = immich_api_key().ok_or_else(|| {
            ToolError::Missing(
                "Immich harvest needs MAGPIECRAFT_IMMICH_API_KEY (a key scoped to asset.read, \
                 album.read and person.read is enough)"
                    .to_string(),
            )
        })?;
        let auth = ("x-api-key", key.as_str());
        let ping = http_get_with_header(&format!("{base}/api/server/ping"), None, 5)
            .map_err(|e| ToolError::Missing(format!("Immich not reachable at {base}: {e}")))?;
        if !ping.contains("pong") {
            return Err(ToolError::Missing(format!(
                "{base} answered but is not Immich (no pong)"
            )));
        }
        let mut index = ImmichIndex::new(PathMap::from_env());
        let search = format!("{base}/api/search/metadata");
        let mut page = 1usize;
        for _ in 0..MAX_PAGES {
            let body = format!(
                r#"{{"page":{page},"size":{PAGE_SIZE},"withExif":true,"withPeople":true}}"#
            );
            let json = http_post_json(&search, Some(auth), &body, 180)?;
            match index.ingest_assets_page(&json)? {
                Some(next) if next > page => page = next,
                _ => break,
            }
        }
        // Album membership is a bonus: a key without album.read still harvests.
        if let Ok(albums) = http_get_with_header(&format!("{base}/api/albums"), Some(auth), 60) {
            for (album_id, album_name) in parse_albums(&albums)? {
                let mut page = 1usize;
                for _ in 0..MAX_PAGES {
                    let body = format!(
                        r#"{{"page":{page},"size":{PAGE_SIZE},"albumIds":["{album_id}"]}}"#
                    );
                    let Ok(json) = http_post_json(&search, Some(auth), &body, 180) else {
                        break;
                    };
                    match index.ingest_album_page(&album_name, &json)? {
                        Some(next) if next > page => page = next,
                        _ => break,
                    }
                }
            }
        }
        Ok(index)
    }

    pub fn asset_count(&self) -> usize {
        self.assets.len()
    }

    /// Add one `search/metadata` response. Returns the next page, if any.
    pub fn ingest_assets_page(&mut self, json: &str) -> ToolResult<Option<usize>> {
        let (items, next) = assets_items(json)?;
        for item in &items {
            let Some(id) = str_field(item, "id") else {
                continue;
            };
            if self.by_id.contains_key(&id) {
                continue;
            }
            let exif = item.get("exifInfo");
            let exif_str = |k: &str| exif.and_then(|e| str_field(e, k));
            let taken_at =
                exif_str("dateTimeOriginal").or_else(|| str_field(item, "localDateTime"));
            let location = join_some(
                &[exif_str("city"), exif_str("state"), exif_str("country")],
                ", ",
            );
            let mut camera = join_some(&[exif_str("make"), exif_str("model")], " ");
            if let Some(lens) = exif_str("lensModel") {
                camera = Some(match camera {
                    Some(c) => format!("{c} ({lens})"),
                    None => lens,
                });
            }
            let people = item
                .get("people")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|p| str_field(p, "name"))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let meta = ImmichAssetMetadata {
                taken_at,
                description: exif_str("description"),
                location,
                camera,
                rating: exif
                    .and_then(|e| e.get("rating"))
                    .and_then(|v| v.as_f64())
                    .filter(|r| *r > 0.0),
                favorite: item
                    .get("isFavorite")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                people,
                albums: Vec::new(),
            };
            let slot = self.assets.len();
            self.assets.push(meta);
            self.by_id.insert(id, slot);
            if let Some(original) = str_field(item, "originalPath") {
                if let Some(local) = self.map.to_local(&original) {
                    self.by_path.insert(path_key(&local), slot);
                }
                self.by_path.entry(path_key(&original)).or_insert(slot);
            }
            let size = exif
                .and_then(|e| e.get("fileSizeInByte"))
                .and_then(|v| v.as_i64());
            if let (Some(name), Some(size)) = (str_field(item, "originalFileName"), size) {
                self.by_name_size
                    .entry(name_key(&name, size))
                    .and_modify(|e| *e = None)
                    .or_insert(Some(slot));
            }
        }
        Ok(next)
    }

    /// Record album membership from an album-filtered search page.
    pub fn ingest_album_page(&mut self, album: &str, json: &str) -> ToolResult<Option<usize>> {
        let (items, next) = assets_items(json)?;
        for item in &items {
            let Some(slot) = str_field(item, "id").and_then(|id| self.by_id.get(&id).copied())
            else {
                continue;
            };
            let albums = &mut self.assets[slot].albums;
            if !albums.iter().any(|a| a == album) {
                albums.push(album.to_string());
            }
        }
        Ok(next)
    }

    /// Match a catalogue file: mapped or raw path first, then a unique name and size.
    pub fn metadata_for_file(
        &self,
        abs: &Path,
        size: i64,
    ) -> Option<(ImmichAssetMetadata, &'static str)> {
        if let Some(slot) = self.by_path.get(&path_key(&abs.display().to_string())) {
            return Some((self.assets[*slot].clone(), "immich originalPath"));
        }
        let name = abs.file_name()?.to_string_lossy();
        match self.by_name_size.get(&name_key(&name, size)) {
            Some(Some(slot)) => Some((self.assets[*slot].clone(), "immich file name + size")),
            _ => None,
        }
    }
}

fn str_field(v: &serde_json::Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn join_some(parts: &[Option<String>], sep: &str) -> Option<String> {
    let kept: Vec<&str> = parts.iter().flatten().map(String::as_str).collect();
    if kept.is_empty() {
        None
    } else {
        Some(kept.join(sep))
    }
}

/// `assets.items` and the parsed `assets.nextPage` of a search response.
fn assets_items(json: &str) -> ToolResult<(Vec<serde_json::Value>, Option<usize>)> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| ToolError::Parse(e.to_string()))?;
    let assets = value
        .get("assets")
        .ok_or_else(|| ToolError::Parse("no assets object in Immich search response".into()))?;
    let items = assets
        .get("items")
        .and_then(|v| v.as_array())
        .cloned()
        .ok_or_else(|| ToolError::Parse("no assets.items in Immich search response".into()))?;
    let next = match assets.get("nextPage") {
        Some(serde_json::Value::String(s)) => s.trim().parse::<usize>().ok(),
        Some(serde_json::Value::Number(n)) => n.as_u64().and_then(|n| usize::try_from(n).ok()),
        _ => None,
    };
    Ok((items, next))
}

/// `(id, albumName)` pairs from `GET /api/albums`.
fn parse_albums(json: &str) -> ToolResult<Vec<(String, String)>> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| ToolError::Parse(e.to_string()))?;
    let arr = value
        .as_array()
        .ok_or_else(|| ToolError::Parse("Immich albums response is not a list".into()))?;
    Ok(arr
        .iter()
        .filter_map(|a| Some((str_field(a, "id")?, str_field(a, "albumName")?)))
        // Ids go into a JSON body: keep only safe characters (uuids).
        .filter(|(id, _)| id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .collect())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const PAGE: &str = r#"{
        "albums": {"total": 0, "count": 0, "items": [], "facets": []},
        "assets": {
            "total": 3, "count": 3, "nextPage": "2",
            "items": [
                {
                    "id": "a1", "type": "IMAGE", "isFavorite": true,
                    "originalPath": "/mnt/photos/2023/Kyoto/IMG_0001.JPG",
                    "originalFileName": "IMG_0001.JPG",
                    "exifInfo": {
                        "dateTimeOriginal": "2023-04-02T09:15:00.000Z",
                        "city": "Kyoto", "country": "Japan",
                        "make": "FUJIFILM", "model": "X-T5", "lensModel": "XF23mm",
                        "description": "Fushimi Inari", "rating": 4, "fileSizeInByte": 1234
                    },
                    "people": [{"name": "Benny"}, {"name": ""}]
                },
                {
                    "id": "a2", "originalPath": "/upload/u1/aa/x.jpg",
                    "originalFileName": "DSC_9.jpg",
                    "exifInfo": {"fileSizeInByte": 77}
                },
                {
                    "id": "a3", "originalPath": "/upload/u1/bb/y.jpg",
                    "originalFileName": "DSC_9.jpg",
                    "exifInfo": {"fileSizeInByte": 77}
                }
            ]
        }
    }"#;

    fn index() -> ImmichIndex {
        let mut idx = ImmichIndex::new(PathMap::parse(r"/mnt/photos=D:\Photos"));
        assert_eq!(idx.ingest_assets_page(PAGE).unwrap(), Some(2));
        idx
    }

    #[test]
    fn mapped_path_matches_case_insensitively_with_exif_and_people() {
        let idx = index();
        let (meta, note) = idx
            .metadata_for_file(Path::new(r"d:\photos\2023\kyoto\img_0001.jpg"), 0)
            .unwrap();
        assert_eq!(note, "immich originalPath");
        assert_eq!(meta.location.as_deref(), Some("Kyoto, Japan"));
        assert_eq!(meta.camera.as_deref(), Some("FUJIFILM X-T5 (XF23mm)"));
        assert_eq!(meta.description.as_deref(), Some("Fushimi Inari"));
        assert_eq!(meta.rating, Some(4.0));
        assert!(meta.favorite);
        assert_eq!(meta.people, vec!["Benny".to_string()]);
    }

    #[cfg(windows)] // the paths are Windows ones
    #[test]
    fn name_and_size_fallback_matches_only_when_unique() {
        let idx = index();
        let hit = idx.metadata_for_file(Path::new(r"E:\Elsewhere\IMG_0001.jpg"), 1234);
        assert_eq!(hit.unwrap().1, "immich file name + size");
        assert!(idx
            .metadata_for_file(Path::new(r"E:\Elsewhere\IMG_0001.jpg"), 999)
            .is_none());
        // Two assets share DSC_9.jpg at 77 bytes: never guess.
        assert!(idx
            .metadata_for_file(Path::new(r"E:\x\DSC_9.jpg"), 77)
            .is_none());
    }

    #[test]
    fn album_pages_attach_names_once() {
        let mut idx = index();
        let album = r#"{"assets": {"items": [{"id": "a1"}, {"id": "zz"}], "nextPage": null}}"#;
        assert_eq!(idx.ingest_album_page("Japan 2023", album).unwrap(), None);
        assert_eq!(idx.ingest_album_page("Japan 2023", album).unwrap(), None);
        let (meta, _) = idx
            .metadata_for_file(Path::new(r"D:\Photos\2023\Kyoto\IMG_0001.JPG"), 0)
            .unwrap();
        assert_eq!(meta.albums, vec!["Japan 2023".to_string()]);
    }

    #[test]
    fn path_map_respects_boundaries_and_longest_prefix() {
        let map = PathMap::parse(r"/mnt/photos=D:\Photos; /mnt/photos/raw=E:\Raw\ ;bad");
        assert_eq!(
            map.to_local("/mnt/photos/raw/a.dng").as_deref(),
            Some(r"E:\Raw/a.dng")
        );
        assert_eq!(
            map.to_local("/mnt/photos/b.jpg").as_deref(),
            Some(r"D:\Photos/b.jpg")
        );
        assert!(map.to_local("/mnt/photos2/c.jpg").is_none());
        assert!(PathMap::parse("").is_empty());
    }

    #[test]
    fn albums_with_unsafe_ids_are_dropped() {
        let json =
            r#"[{"id": "0b9c-11", "albumName": "Trip"}, {"id": "x\"}", "albumName": "Bad"}]"#;
        let albums = parse_albums(json).unwrap();
        assert_eq!(albums, vec![("0b9c-11".to_string(), "Trip".to_string())]);
    }

    #[test]
    fn malformed_search_response_is_a_parse_error() {
        let mut idx = ImmichIndex::default();
        assert!(matches!(
            idx.ingest_assets_page(r#"{"albums": {}}"#),
            Err(ToolError::Parse(_))
        ));
    }
}
