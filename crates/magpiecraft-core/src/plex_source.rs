//! Read-only Plex Media Server source adapter wired through `magpie-adapters::plex`.
//!
//! Uses `MAGPIECRAFT_PLEX_URL` (default `http://127.0.0.1:32400`) and optional
//! `MAGPIECRAFT_PLEX_TOKEN` / `PLEX_TOKEN` via `X-Plex-Token`. Never writes to Plex.

use crate::catalog::Catalog;
use crate::error::{MagpieError, MagpieResult};
use magpie_adapters::{AdapterError, AdapterResult, PlexLibrary, Transport};
use magpiecraft_tools::apps::{http_get_json_with_header, plex_server_token, plex_server_url};
use serde_json::{json, Value};

/// Subprocess curl transport for Plex Media Server (read-only JSON GET).
pub struct CurlPlexTransport {
    token: Option<String>,
    timeout_secs: u64,
}

impl CurlPlexTransport {
    pub fn from_env() -> Self {
        CurlPlexTransport {
            token: plex_server_token(),
            timeout_secs: 15,
        }
    }
}

impl Transport for CurlPlexTransport {
    fn get_text(&self, url: &str) -> AdapterResult<String> {
        let header = self.token.as_deref().map(|t| ("X-Plex-Token", t));
        http_get_json_with_header(url, header, self.timeout_secs)
            .map_err(|e| AdapterError::Transport(e.to_string()))
    }
}

/// Pure, offline-testable Plex source query over any `Transport`.
pub fn plex_query_with(
    base_url: &str,
    transport: &dyn Transport,
    action: &str,
    section: Option<&str>,
    query: Option<&str>,
) -> MagpieResult<Value> {
    let client = PlexLibrary::new(base_url);
    let act = action.trim().to_ascii_lowercase();
    match act.as_str() {
        "sections" | "" => {
            let sections = client
                .sections(transport)
                .map_err(|e| MagpieError::not_configured(format!("plex server: {e}")))?;
            Ok(json!({
                "source": "plex",
                "action": "sections",
                "base_url": client.base_url,
                "count": sections.len(),
                "sections": sections,
            }))
        }
        "items" => {
            let key = section
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    MagpieError::invalid("plex items requires a section key (see sections)")
                })?;
            let items = client
                .section_items(transport, key)
                .map_err(|e| MagpieError::not_configured(format!("plex server: {e}")))?;
            Ok(json!({
                "source": "plex",
                "action": "items",
                "base_url": client.base_url,
                "section": key,
                "count": items.len(),
                "items": items,
            }))
        }
        "recent" | "recently_added" => {
            let items = client
                .recently_added(transport)
                .map_err(|e| MagpieError::not_configured(format!("plex server: {e}")))?;
            Ok(json!({
                "source": "plex",
                "action": "recent",
                "base_url": client.base_url,
                "count": items.len(),
                "items": items,
            }))
        }
        "search" => {
            let q = query
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| MagpieError::invalid("plex search requires a non-empty query"))?;
            let items = client
                .search(transport, q)
                .map_err(|e| MagpieError::not_configured(format!("plex server: {e}")))?;
            Ok(json!({
                "source": "plex",
                "action": "search",
                "base_url": client.base_url,
                "query": q,
                "count": items.len(),
                "items": items,
            }))
        }
        other => Err(MagpieError::invalid(format!(
            "unknown plex source action '{other}' (expected sections, items, recent, search)"
        ))),
    }
}

impl Catalog {
    /// Query the user's Plex Media Server read-only via `magpie-adapters::PlexLibrary`.
    pub fn plex_source(
        &self,
        action: &str,
        section: Option<&str>,
        query: Option<&str>,
    ) -> MagpieResult<Value> {
        let base_url = plex_server_url();
        let transport = CurlPlexTransport::from_env();
        plex_query_with(&base_url, &transport, action, section, query)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use magpie_adapters::MapTransport;

    #[test]
    fn plex_source_lists_sections_items_and_search_offline() {
        let base = "http://plex.test:32400";
        let transport = MapTransport::new()
            .with(
                "http://plex.test:32400/library/sections",
                r#"{"MediaContainer":{"Directory":[{"key":"1","title":"Films","type":"movie"}]}}"#,
            )
            .with(
                "http://plex.test:32400/library/sections/1/all",
                r#"{"MediaContainer":{"Metadata":[{"ratingKey":"42","title":"Solaris","type":"movie","year":1972}]}}"#,
            )
            .with(
                "http://plex.test:32400/search?query=solaris",
                r#"{"MediaContainer":{"Metadata":[{"ratingKey":"42","title":"Solaris","type":"movie","year":1972}]}}"#,
            );

        let secs = plex_query_with(base, &transport, "sections", None, None).unwrap();
        assert_eq!(secs["count"], 1);
        assert_eq!(secs["sections"][0]["title"], "Films");

        let items = plex_query_with(base, &transport, "items", Some("1"), None).unwrap();
        assert_eq!(items["count"], 1);
        assert_eq!(items["items"][0]["title"], "Solaris");

        let hits = plex_query_with(base, &transport, "search", None, Some("solaris")).unwrap();
        assert_eq!(hits["count"], 1);

        assert!(plex_query_with(base, &transport, "items", None, None).is_err());
        assert!(plex_query_with(base, &transport, "search", None, None).is_err());
        assert!(plex_query_with(base, &transport, "bogus", None, None).is_err());
    }
}
