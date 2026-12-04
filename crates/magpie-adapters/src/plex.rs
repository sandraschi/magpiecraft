//! Read-only Plex Media Server adapter.
//!
//! Credentials (`X-Plex-Token`) are supplied by the caller's [`Transport`], never
//! stored in [`PlexLibrary`], so tokens cannot leak into logs or exports.

use crate::{percent_encode, AdapterError, AdapterResult, RemoteItem, RemoteKind, Transport};
use serde::{Deserialize, Serialize};

/// A Plex library section from `/library/sections`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlexSection {
    pub key: String,
    pub title: String,
    pub raw_type: String,
    pub kind: RemoteKind,
}

/// A Plex Media Server library, read-only.
#[derive(Debug, Clone)]
pub struct PlexLibrary {
    pub base_url: String,
}

impl PlexLibrary {
    pub fn new(base_url: &str) -> Self {
        PlexLibrary {
            base_url: base_url.trim_end_matches('/').to_string(),
        }
    }

    pub fn sections_url(&self) -> String {
        format!("{}/library/sections", self.base_url)
    }

    pub fn section_items_url(&self, section_key: &str) -> String {
        format!(
            "{}/library/sections/{}/all",
            self.base_url,
            percent_encode(section_key)
        )
    }

    pub fn recently_added_url(&self) -> String {
        format!("{}/library/recentlyAdded", self.base_url)
    }

    pub fn search_url(&self, query: &str) -> String {
        format!("{}/search?query={}", self.base_url, percent_encode(query))
    }

    /// List configured library sections.
    pub fn sections(&self, transport: &dyn Transport) -> AdapterResult<Vec<PlexSection>> {
        let body = transport.get_text(&self.sections_url())?;
        parse_plex_sections(&body)
    }

    /// List all items in a single section.
    pub fn section_items(
        &self,
        transport: &dyn Transport,
        section_key: &str,
    ) -> AdapterResult<Vec<RemoteItem>> {
        let body = transport.get_text(&self.section_items_url(section_key))?;
        parse_plex_items(&body, &self.base_url)
    }

    /// Fetch recently added items across all sections.
    pub fn recently_added(&self, transport: &dyn Transport) -> AdapterResult<Vec<RemoteItem>> {
        let body = transport.get_text(&self.recently_added_url())?;
        parse_plex_items(&body, &self.base_url)
    }

    /// Search the Plex server for items matching `query`.
    pub fn search(&self, transport: &dyn Transport, query: &str) -> AdapterResult<Vec<RemoteItem>> {
        let body = transport.get_text(&self.search_url(query))?;
        parse_plex_items(&body, &self.base_url)
    }

    /// Fetch items across every section on the server.
    pub fn entries(&self, transport: &dyn Transport) -> AdapterResult<Vec<RemoteItem>> {
        let sections = self.sections(transport)?;
        let mut out = Vec::new();
        for section in sections {
            out.extend(self.section_items(transport, &section.key)?);
        }
        Ok(out)
    }
}

fn map_plex_kind(raw_type: &str) -> RemoteKind {
    match raw_type {
        "movie" | "episode" | "clip" => RemoteKind::Video,
        "track" => RemoteKind::Audio,
        "show" | "season" | "artist" | "album" => RemoteKind::Folder,
        _ => RemoteKind::Unknown,
    }
}

/// Parse a Plex `/library/sections` JSON response (`Accept: application/json`).
pub fn parse_plex_sections(json: &str) -> AdapterResult<Vec<PlexSection>> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| AdapterError::Parse(e.to_string()))?;
    let container = value
        .get("MediaContainer")
        .ok_or_else(|| AdapterError::Parse("no MediaContainer in Plex response".to_string()))?;
    let dirs = match container.get("Directory").and_then(|v| v.as_array()) {
        Some(arr) => arr,
        None => return Ok(Vec::new()),
    };
    let mut out = Vec::with_capacity(dirs.len());
    for dir in dirs {
        let key = dir
            .get("key")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let title = dir
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if key.is_empty() || title.is_empty() {
            continue;
        }
        let raw_type = dir
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        out.push(PlexSection {
            key,
            title,
            kind: map_plex_kind(&raw_type),
            raw_type,
        });
    }
    Ok(out)
}

/// Parse a Plex `MediaContainer.Metadata` JSON listing into normalized [`RemoteItem`]s.
pub fn parse_plex_items(json: &str, base_url: &str) -> AdapterResult<Vec<RemoteItem>> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| AdapterError::Parse(e.to_string()))?;
    let container = value
        .get("MediaContainer")
        .ok_or_else(|| AdapterError::Parse("no MediaContainer in Plex response".to_string()))?;
    let items = match container.get("Metadata").and_then(|v| v.as_array()) {
        Some(arr) => arr,
        None => return Ok(Vec::new()),
    };
    let base = base_url.trim_end_matches('/');
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let title = item
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if title.is_empty() {
            continue;
        }
        let id = item
            .get("ratingKey")
            .or_else(|| item.get("key"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let raw_type = item.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let series = item
            .get("grandparentTitle")
            .or_else(|| item.get("parentTitle"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let year = item
            .get("year")
            .and_then(|v| v.as_i64())
            .and_then(|y| i32::try_from(y).ok());
        let summary = item
            .get("summary")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        // Prefer the physical file path if Plex includes Media[].Part[].file,
        // otherwise fall back to the server metadata endpoint.
        let local_file = item
            .get("Media")
            .and_then(|v| v.as_array())
            .and_then(|media| {
                media.iter().find_map(|m| {
                    m.get("Part").and_then(|p| p.as_array()).and_then(|parts| {
                        parts.iter().find_map(|part| {
                            part.get("file")
                                .and_then(|f| f.as_str())
                                .filter(|s| !s.is_empty())
                                .map(str::to_string)
                        })
                    })
                })
            });
        let href = local_file.or_else(|| {
            item.get("key")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(|k| format!("{base}{k}"))
        });

        out.push(RemoteItem {
            id,
            title,
            series,
            year,
            kind: map_plex_kind(raw_type),
            href,
            summary,
        });
    }
    Ok(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::MapTransport;

    const SECTIONS_JSON: &str = r#"{
        "MediaContainer": {
            "Directory": [
                {"key": "1", "type": "movie", "title": "Movies"},
                {"key": "2", "type": "artist", "title": "Music"},
                {"key": "", "type": "movie", "title": "Ignored"}
            ]
        }
    }"#;

    const MOVIES_JSON: &str = r#"{
        "MediaContainer": {
            "Metadata": [
                {
                    "ratingKey": "101",
                    "key": "/library/metadata/101",
                    "type": "movie",
                    "title": "Blade Runner",
                    "year": 1982,
                    "summary": "Deckard hunts replicants.",
                    "Media": [{"Part": [{"file": "E:\\Movies\\Blade Runner (1982).mkv"}]}]
                },
                {
                    "ratingKey": "102",
                    "key": "/library/metadata/102",
                    "type": "episode",
                    "title": "Pilot",
                    "grandparentTitle": "Twin Peaks",
                    "year": 1990
                }
            ]
        }
    }"#;

    const MUSIC_JSON: &str = r#"{
        "MediaContainer": {
            "Metadata": [
                {
                    "ratingKey": "201",
                    "key": "/library/metadata/201",
                    "type": "track",
                    "title": "Vangelis - Main Titles",
                    "parentTitle": "Blade Runner OST",
                    "year": 1994
                }
            ]
        }
    }"#;

    #[test]
    fn plex_sections_and_entries_parse() {
        let lib = PlexLibrary::new("http://127.0.0.1:32400/");
        let transport = MapTransport::new()
            .with(&lib.sections_url(), SECTIONS_JSON)
            .with(&lib.section_items_url("1"), MOVIES_JSON)
            .with(&lib.section_items_url("2"), MUSIC_JSON);

        let sections = lib.sections(&transport).unwrap();
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].title, "Movies");
        assert_eq!(sections[0].kind, RemoteKind::Video);
        assert_eq!(sections[1].kind, RemoteKind::Folder);

        let items = lib.entries(&transport).unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].id, "101");
        assert_eq!(items[0].title, "Blade Runner");
        assert_eq!(items[0].year, Some(1982));
        assert_eq!(items[0].kind, RemoteKind::Video);
        assert_eq!(
            items[0].href.as_deref(),
            Some("E:\\Movies\\Blade Runner (1982).mkv")
        );

        assert_eq!(items[1].series.as_deref(), Some("Twin Peaks"));
        assert_eq!(
            items[1].href.as_deref(),
            Some("http://127.0.0.1:32400/library/metadata/102")
        );

        assert_eq!(items[2].kind, RemoteKind::Audio);
        assert_eq!(items[2].series.as_deref(), Some("Blade Runner OST"));
    }

    #[test]
    fn plex_search_and_recently_added_work() {
        let lib = PlexLibrary::new("http://plex.local:32400");
        let transport = MapTransport::new()
            .with(&lib.search_url("blade runner"), MOVIES_JSON)
            .with(&lib.recently_added_url(), MUSIC_JSON);

        let hits = lib.search(&transport, "blade runner").unwrap();
        assert_eq!(hits.len(), 2);

        let recent = lib.recently_added(&transport).unwrap();
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].title, "Vangelis - Main Titles");
    }

    #[test]
    fn plex_rejects_missing_container() {
        let err = parse_plex_items(r#"{"unexpected": []}"#, "http://plex.local").unwrap_err();
        assert_eq!(err.kind(), "parse");
    }
}
