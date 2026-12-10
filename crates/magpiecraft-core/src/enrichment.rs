//! Harvest read-only metadata from Plex, Jellyfin, Calibre and Immich into the
//! MagpieCraft catalogue database. External databases are opened read-only and
//! servers are only queried; nothing here writes into Plex, Jellyfin, Calibre or
//! Immich.

use crate::catalog::Catalog;
use crate::error::{MagpieError, MagpieResult};
use crate::model::{HarvestReportView, HarvestRunView, HarvestStatusView, ItemKey};
use chrono::{DateTime, Duration, Utc};
use magpiecraft_store::EnrichmentRow;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

/// Enrichment rows older than this many days show a stale badge in the inspector.
pub const DEFAULT_ENRICHMENT_STALE_DAYS: i64 = 30;

/// Compact enrichment summary per item for in-memory browse filtering (year, series, tags).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemEnrichmentSummary {
    pub year: Option<i32>,
    pub series: Option<String>,
    /// Lowercased subjects, albums and people from harvested metadata.
    pub tags: Vec<String>,
}

/// True when `harvested_at` (RFC 3339) is older than `max_age_days` relative to `now`.
/// Unparseable timestamps return false so corrupt strings do not invent warnings.
pub fn is_enrichment_stale(harvested_at: &str, now: DateTime<Utc>, max_age_days: i64) -> bool {
    let Ok(parsed) = DateTime::parse_from_rfc3339(harvested_at.trim()) else {
        return false;
    };
    let age = now.signed_duration_since(parsed.with_timezone(&Utc));
    age > Duration::days(max_age_days)
}

/// Merge one enrichment row into an item's browse-filter summary.
pub fn merge_enrichment_summary(summary: &mut ItemEnrichmentSummary, row: &EnrichmentRow) {
    let Ok(payload) = serde_json::from_str::<EnrichmentPayload>(&row.payload) else {
        return;
    };
    if summary.year.is_none() {
        summary.year = payload.year.or_else(|| {
            payload
                .published
                .as_deref()
                .and_then(|s| s.get(..4))
                .and_then(|y| y.parse::<i32>().ok())
        });
    }
    if summary.series.is_none() {
        if let Some(s) = payload.series {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                summary.series = Some(trimmed.to_string());
            }
        }
    }
    for raw in payload
        .subjects
        .iter()
        .chain(payload.albums.iter())
        .chain(payload.people.iter())
    {
        let tag = raw.trim().to_lowercase();
        if !tag.is_empty() && !summary.tags.contains(&tag) {
            summary.tags.push(tag);
        }
    }
}

/// Normalised enrichment document stored as JSON in `item_enrichment.payload`.
/// `serde(default)` keeps rows written before a field existed readable.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct EnrichmentPayload {
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub year: Option<i32>,
    pub publisher: Option<String>,
    pub published: Option<String>,
    pub language: Option<String>,
    pub summary: Option<String>,
    pub series: Option<String>,
    pub series_index: Option<String>,
    pub subjects: Vec<String>,
    pub rating: Option<f64>,
    pub studio: Option<String>,
    pub content_rating: Option<String>,
    /// Photo capture time (Immich EXIF `dateTimeOriginal`).
    pub taken_at: Option<String>,
    /// "City, State, Country" from EXIF reverse geocoding.
    pub location: Option<String>,
    /// Camera make, model and lens.
    pub camera: Option<String>,
    pub people: Vec<String>,
    pub albums: Vec<String>,
    pub match_note: Option<String>,
}

impl Catalog {
    pub fn harvest(&mut self, source: &str) -> MagpieResult<HarvestReportView> {
        match source.trim().to_ascii_lowercase().as_str() {
            "plex" => self.harvest_plex(),
            "jellyfin" => self.harvest_jellyfin(),
            "calibre" => self.harvest_calibre(),
            "immich" => self.harvest_immich(),
            "audible" => Err(MagpieError::not_configured(
                "audible harvest needs a defined on-disk source (no cloud access)".to_string(),
            )),
            other => Err(MagpieError::invalid(format!(
                "unknown harvest source: {other}"
            ))),
        }
    }

    pub fn harvest_status(&self) -> MagpieResult<HarvestStatusView> {
        let sources = [
            "plex",
            "jellyfin",
            "calibre",
            "immich",
            "audible",
            "musicbrainz",
        ];
        let mut last_runs = Vec::new();
        let mut stored_counts = Vec::new();
        for source in sources {
            if let Some(run) = self.store().last_harvest_run(source)? {
                last_runs.push(HarvestRunView {
                    source: run.source,
                    started_at: run.started_at,
                    finished_at: run.finished_at,
                    matched: run.matched,
                    stored: run.stored,
                    missed: run.missed,
                    failed: run.failed,
                    ms: run.ms,
                    detail: run.detail,
                });
            }
            let count = self.store().count_enrichment_by_source(source)?;
            stored_counts.push((source.to_string(), count));
        }
        Ok(HarvestStatusView {
            last_runs,
            stored_counts,
        })
    }

    /// Inspector rows from the enrichment store only.
    pub fn item_enrichment_rows(&self, key: &str) -> MagpieResult<Vec<(String, String)>> {
        let parsed = ItemKey::parse(key)
            .ok_or_else(|| MagpieError::invalid(format!("bad item key: {key}")))?;
        let rows = self
            .store()
            .enrichments_for_item(parsed.library_id, &parsed.rel)?;
        Ok(rows_to_inspector(&rows))
    }

    /// Harvested `(source, harvested_at)` pairs for one item (used by the inspector).
    pub fn item_enrichment_sources(&self, key: &str) -> MagpieResult<Vec<(String, String)>> {
        let parsed = ItemKey::parse(key)
            .ok_or_else(|| MagpieError::invalid(format!("bad item key: {key}")))?;
        let rows = self
            .store()
            .enrichments_for_item(parsed.library_id, &parsed.rel)?;
        Ok(rows
            .into_iter()
            .map(|r| (r.source, r.harvested_at))
            .collect())
    }

    /// Per-item enrichment summaries for one library, keyed by `lib:<id>|<rel>`.
    pub fn enrichment_summaries_for_library(
        &self,
        library_id: i64,
    ) -> MagpieResult<HashMap<String, ItemEnrichmentSummary>> {
        let rows = self.store().enrichments_for_library(library_id)?;
        let mut map: HashMap<String, ItemEnrichmentSummary> = HashMap::new();
        for row in &rows {
            let key = format!("lib:{}|{}", row.library_id, row.rel);
            let entry = map.entry(key).or_default();
            merge_enrichment_summary(entry, row);
        }
        Ok(map)
    }

    fn harvest_plex(&mut self) -> MagpieResult<HarvestReportView> {
        let started = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let t0 = Instant::now();
        let home = self
            .plex_home()
            .ok_or_else(|| MagpieError::not_configured("Plex Media Server data not found"))?;
        let index = magpiecraft_tools::plex::PlexIndex::open(&home);
        let mut matched = 0usize;
        let mut stored = 0usize;
        let mut missed = 0usize;
        let mut failed = 0usize;
        let harvested_at = started.clone();
        for lib in self.store().libraries()? {
            for item in self.store().items_in_library(lib.id, usize::MAX)? {
                if item.missing {
                    continue;
                }
                if !matches!(item.media_kind.as_str(), "video" | "audio") {
                    continue;
                }
                let abs: PathBuf = match self.item_abs_path(&item.key()) {
                    Ok(p) => p,
                    Err(_) => {
                        failed += 1;
                        continue;
                    }
                };
                let Some(meta) = index.metadata_for_file(&abs) else {
                    missed += 1;
                    continue;
                };
                matched += 1;
                let payload = EnrichmentPayload {
                    title: meta.title,
                    year: meta.year,
                    summary: meta.summary,
                    rating: meta.rating,
                    studio: meta.studio,
                    content_rating: meta.content_rating,
                    match_note: Some("plex media_parts.file".to_string()),
                    ..EnrichmentPayload::default()
                };
                if self.persist_enrichment(
                    item.library_id,
                    &item.rel,
                    "plex",
                    &harvested_at,
                    &payload,
                ) {
                    stored += 1;
                } else {
                    failed += 1;
                }
            }
        }
        let ms = u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX);
        let finished = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        self.store().record_harvest_run(
            "plex",
            &started,
            &finished,
            matched,
            stored,
            missed,
            failed,
            usize::try_from(ms).unwrap_or(usize::MAX),
            None,
        )?;
        Ok(HarvestReportView {
            source: "plex".to_string(),
            matched,
            stored,
            missed,
            failed,
            ms: usize::try_from(ms).unwrap_or(usize::MAX),
        })
    }

    fn harvest_jellyfin(&mut self) -> MagpieResult<HarvestReportView> {
        use magpiecraft_tools::ToolError;
        let started = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let t0 = Instant::now();
        let index = magpiecraft_tools::jellyfin::JellyfinIndex::load().map_err(|e| match e {
            ToolError::Missing(msg) => MagpieError::not_configured(msg),
            other => MagpieError::Tool(other),
        })?;
        let mut matched = 0usize;
        let mut stored = 0usize;
        let mut missed = 0usize;
        let mut failed = 0usize;
        let harvested_at = started.clone();
        for lib in self.store().libraries()? {
            for item in self.store().items_in_library(lib.id, usize::MAX)? {
                if item.missing {
                    continue;
                }
                if !matches!(item.media_kind.as_str(), "video" | "audio") {
                    continue;
                }
                let abs: PathBuf = match self.item_abs_path(&item.key()) {
                    Ok(p) => p,
                    Err(_) => {
                        failed += 1;
                        continue;
                    }
                };
                let Some(meta) = index.metadata_for_file(&abs) else {
                    missed += 1;
                    continue;
                };
                matched += 1;
                let payload = EnrichmentPayload {
                    title: meta.title,
                    year: meta.year,
                    summary: meta.summary,
                    rating: meta.rating,
                    studio: meta.studio,
                    content_rating: meta.content_rating,
                    series: meta.series,
                    match_note: Some("jellyfin Items.Path (read-only HTTP)".into()),
                    ..EnrichmentPayload::default()
                };
                if self.persist_enrichment(
                    item.library_id,
                    &item.rel,
                    "jellyfin",
                    &harvested_at,
                    &payload,
                ) {
                    stored += 1;
                } else {
                    failed += 1;
                }
            }
        }
        let ms = u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX);
        let finished = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        self.store().record_harvest_run(
            "jellyfin",
            &started,
            &finished,
            matched,
            stored,
            missed,
            failed,
            usize::try_from(ms).unwrap_or(usize::MAX),
            None,
        )?;
        Ok(HarvestReportView {
            source: "jellyfin".to_string(),
            matched,
            stored,
            missed,
            failed,
            ms: usize::try_from(ms).unwrap_or(usize::MAX),
        })
    }

    fn harvest_immich(&mut self) -> MagpieResult<HarvestReportView> {
        use magpiecraft_tools::ToolError;
        let index = magpiecraft_tools::immich::ImmichIndex::load().map_err(|e| match e {
            ToolError::Missing(msg) => MagpieError::not_configured(msg),
            other => MagpieError::Tool(other),
        })?;
        self.harvest_immich_from(&index)
    }

    /// Match photo and video items against an already-loaded Immich index.
    /// Public so tests can feed a fixture index without a server.
    pub fn harvest_immich_from(
        &mut self,
        index: &magpiecraft_tools::immich::ImmichIndex,
    ) -> MagpieResult<HarvestReportView> {
        let started = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let t0 = Instant::now();
        let mut matched = 0usize;
        let mut stored = 0usize;
        let mut missed = 0usize;
        let mut failed = 0usize;
        let harvested_at = started.clone();
        for lib in self.store().libraries()? {
            for item in self.store().items_in_library(lib.id, usize::MAX)? {
                if item.missing || !matches!(item.media_kind.as_str(), "photo" | "video") {
                    continue;
                }
                let abs: PathBuf = match self.item_abs_path(&item.key()) {
                    Ok(p) => p,
                    Err(_) => {
                        failed += 1;
                        continue;
                    }
                };
                let Some((meta, note)) = index.metadata_for_file(&abs, item.size) else {
                    missed += 1;
                    continue;
                };
                matched += 1;
                let year = meta
                    .taken_at
                    .as_deref()
                    .and_then(|t| t.get(..4))
                    .and_then(|y| y.parse::<i32>().ok());
                let payload = EnrichmentPayload {
                    year,
                    summary: meta.description,
                    rating: meta.rating,
                    taken_at: meta.taken_at,
                    location: meta.location,
                    camera: meta.camera,
                    people: meta.people,
                    albums: meta.albums,
                    subjects: if meta.favorite {
                        vec!["Immich favourite".to_string()]
                    } else {
                        Vec::new()
                    },
                    match_note: Some(format!("{note} (read-only API)")),
                    ..EnrichmentPayload::default()
                };
                if self.persist_enrichment(
                    item.library_id,
                    &item.rel,
                    "immich",
                    &harvested_at,
                    &payload,
                ) {
                    stored += 1;
                } else {
                    failed += 1;
                }
            }
        }
        let ms = usize::try_from(t0.elapsed().as_millis()).unwrap_or(usize::MAX);
        let finished = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let detail = format!("{} Immich assets indexed", index.asset_count());
        self.store().record_harvest_run(
            "immich",
            &started,
            &finished,
            matched,
            stored,
            missed,
            failed,
            ms,
            Some(&detail),
        )?;
        Ok(HarvestReportView {
            source: "immich".to_string(),
            matched,
            stored,
            missed,
            failed,
            ms,
        })
    }

    /// Identify the CD for one track through MusicBrainz: work, conductor
    /// (or composer) and year from the filename parse become a `recording`
    /// search, and the releases the recording appears on come back as CD
    /// candidates. The pick is persisted as `musicbrainz` enrichment, so the
    /// inspector shows it next to the Plex rows. Classical needs this
    /// work-first shape: a pop-style "song plus artist" query misses, because
    /// MusicBrainz files classical under works and recordings with the
    /// conductor, orchestra and soloists as linked artists.
    pub fn identify_cd(&mut self, key: &str) -> MagpieResult<Value> {
        use crate::classical::parse_classical_filename;
        use serde_json::json;
        let started = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let t0 = Instant::now();
        let finish = |matched: usize,
                      stored: usize,
                      missed: usize,
                      failed: usize,
                      detail: Option<&str>|
         -> MagpieResult<()> {
            let finished = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
            self.store().record_harvest_run(
                "musicbrainz",
                &started,
                &finished,
                matched,
                stored,
                missed,
                failed,
                usize::try_from(t0.elapsed().as_millis()).unwrap_or(usize::MAX),
                detail,
            )?;
            Ok(())
        };
        let parsed = ItemKey::parse(key)
            .ok_or_else(|| MagpieError::invalid(format!("bad item key: {key}")))?;
        let lib = self
            .store()
            .libraries()?
            .into_iter()
            .find(|l| l.id == parsed.library_id)
            .ok_or_else(|| MagpieError::not_found(format!("no library {}", parsed.library_id)))?;
        let row = self
            .store()
            .item_by_rel(lib.id, &parsed.rel)?
            .ok_or_else(|| MagpieError::not_found(format!("no item at {key}")))?;
        if row.missing {
            return Err(MagpieError::not_found(format!("{key} is not on disk")));
        }
        let info = parse_classical_filename(&row.name, &row.parent);
        let work = info.work.clone().filter(|w| !w.is_empty()).or_else(|| {
            // A bare catalogue number is still a work handle (`D 795` finds
            // Die schöne Müllerin where the file name carries no title).
            info.catalogue.clone()
        });
        let Some(work) = work.filter(|w| !w.trim().is_empty()) else {
            finish(0, 0, 1, 0, Some("no work title in the file name"))?;
            return Err(MagpieError::invalid(format!(
                "no classical work in {key}: nothing to look up"
            )));
        };
        let artist = info
            .conductor
            .clone()
            .or_else(|| info.composer.clone())
            .map(|a| a.trim().to_string())
            .filter(|a| !a.is_empty());
        let (candidates, pick) = magpiecraft_tools::musicbrainz::identify_cd(
            &work,
            info.conductor.as_deref(),
            info.composer.as_deref(),
            info.year,
        )
        .map_err(|e| match e {
            magpiecraft_tools::ToolError::Missing(msg) => MagpieError::not_configured(msg),
            other => MagpieError::Tool(other),
        })?;
        if candidates.is_empty() {
            finish(0, 0, 1, 0, Some(&format!("no release for {work}")))?;
            return Ok(json!({
                "work": work,
                "artist": artist,
                "year": info.year,
                "candidates": [],
                "note": "musicbrainz knows no release for this work and artist",
            }));
        }
        let harvested_at = started.clone();
        let mut stored = 0usize;
        if let Some(best) = &pick {
            let payload = EnrichmentPayload {
                title: Some(best.release.clone()),
                authors: if best.artist.is_empty() {
                    Vec::new()
                } else {
                    vec![best.artist.clone()]
                },
                year: best.year,
                summary: Some(best.recording.clone()),
                match_note: Some(format!(
                    "musicbrainz release {} (score {}, read-only API)",
                    if best.release_id.is_empty() {
                        "unknown-id"
                    } else {
                        &best.release_id
                    },
                    best.score,
                )),
                ..EnrichmentPayload::default()
            };
            if self.persist_enrichment(
                row.library_id,
                &row.rel,
                "musicbrainz",
                &harvested_at,
                &payload,
            ) {
                stored = 1;
            }
        }
        finish(1, stored, 0, 0, None)?;
        let top: Vec<Value> = candidates
            .iter()
            .take(5)
            .map(|c| {
                json!({
                    "release": c.release,
                    "release_id": c.release_id,
                    "recording": c.recording,
                    "artist": c.artist,
                    "date": c.date,
                    "score": c.score,
                })
            })
            .collect();
        Ok(json!({
            "work": work,
            "artist": artist,
            "year": info.year,
            "pick": pick.as_ref().map(|b| json!({
                "release": b.release,
                "release_id": b.release_id,
                "recording": b.recording,
                "artist": b.artist,
                "date": b.date,
                "score": b.score,
            })),
            "candidates": top,
            "stored": stored,
        }))
    }

    fn harvest_calibre(&mut self) -> MagpieResult<HarvestReportView> {
        let started = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let t0 = Instant::now();
        let mut indices: Vec<magpiecraft_tools::calibre::CalibreLibraryIndex> = Vec::new();
        for root in magpiecraft_tools::calibre::discover_library_roots() {
            if let Ok(idx) = magpiecraft_tools::calibre::CalibreLibraryIndex::open(&root) {
                indices.push(idx);
            }
        }
        for lib in self.store().libraries()? {
            if lib.kind != "ebook" {
                continue;
            }
            let candidate = std::path::Path::new(&lib.root).join("metadata.db");
            if candidate.is_file() {
                if let Ok(idx) = magpiecraft_tools::calibre::CalibreLibraryIndex::open(
                    std::path::Path::new(&lib.root),
                ) {
                    if !indices.iter().any(|i| i.root() == idx.root()) {
                        indices.push(idx);
                    }
                }
            }
        }
        if indices.is_empty() {
            return Err(MagpieError::not_configured(
                "no Calibre metadata.db found (set MAGPIECRAFT_CALIBRE_LIBRARY)",
            ));
        }
        let mut matched = 0usize;
        let mut stored = 0usize;
        let mut missed = 0usize;
        let mut failed = 0usize;
        let harvested_at = started.clone();
        for lib in self.store().libraries()? {
            for item in self.store().items_in_library(lib.id, usize::MAX)? {
                if item.missing || item.media_kind != "ebook" {
                    continue;
                }
                let abs: PathBuf = match self.item_abs_path(&item.key()) {
                    Ok(p) => p,
                    Err(_) => {
                        failed += 1;
                        continue;
                    }
                };
                let payload = if let Some(idx) = indices.iter().find(|i| abs.starts_with(i.root()))
                {
                    idx.meta_for_abs(&abs).map(|db| {
                        let mut p = opf_payload_from_db(&db);
                        p.match_note = Some("calibre metadata.db (read-only)".into());
                        if let Some(opf) = magpiecraft_tools::calibre::opf_path_for(&abs) {
                            if let Ok(opf_meta) = magpiecraft_tools::calibre::read_opf(&opf) {
                                merge_opf(&mut p, &opf_meta);
                                p.match_note = Some("calibre metadata.db + metadata.opf".into());
                            }
                        }
                        p
                    })
                } else {
                    None
                };
                let payload = if let Some(p) = payload {
                    Some(p)
                } else if let Some(opf_path) = magpiecraft_tools::calibre::opf_path_for(&abs) {
                    magpiecraft_tools::calibre::read_opf(&opf_path)
                        .ok()
                        .map(|opf| {
                            let mut p = opf_payload(&opf);
                            p.match_note = Some("metadata.opf beside book".into());
                            p
                        })
                } else {
                    None
                };
                let Some(payload) = payload else {
                    missed += 1;
                    continue;
                };
                matched += 1;
                if self.persist_enrichment(
                    item.library_id,
                    &item.rel,
                    "calibre",
                    &harvested_at,
                    &payload,
                ) {
                    stored += 1;
                } else {
                    failed += 1;
                }
            }
        }
        let ms = u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX);
        let finished = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        self.store().record_harvest_run(
            "calibre",
            &started,
            &finished,
            matched,
            stored,
            missed,
            failed,
            usize::try_from(ms).unwrap_or(usize::MAX),
            None,
        )?;
        Ok(HarvestReportView {
            source: "calibre".to_string(),
            matched,
            stored,
            missed,
            failed,
            ms: usize::try_from(ms).unwrap_or(usize::MAX),
        })
    }

    fn persist_enrichment(
        &self,
        library_id: i64,
        rel: &str,
        source: &str,
        harvested_at: &str,
        payload: &EnrichmentPayload,
    ) -> bool {
        let text = match serde_json::to_string(payload) {
            Ok(t) => t,
            Err(_) => return false,
        };
        self.store()
            .upsert_enrichment(library_id, rel, source, harvested_at, &text)
            .is_ok()
    }
}

fn opf_payload(opf: &magpiecraft_tools::calibre::CalibreOpf) -> EnrichmentPayload {
    EnrichmentPayload {
        title: opf.title.clone(),
        authors: opf.authors.clone(),
        publisher: opf.publisher.clone(),
        published: opf.published.clone(),
        language: opf.language.clone(),
        summary: opf.description.clone(),
        series: opf.series.clone(),
        series_index: opf.series_index.clone(),
        subjects: opf.subjects.clone(),
        ..EnrichmentPayload::default()
    }
}

fn opf_payload_from_db(db: &magpiecraft_tools::calibre::CalibreDbMeta) -> EnrichmentPayload {
    EnrichmentPayload {
        title: db.title.clone(),
        authors: db.authors.clone(),
        publisher: db.publisher.clone(),
        published: db.published.clone(),
        summary: db.description.clone(),
        series_index: db.series_index.clone(),
        ..EnrichmentPayload::default()
    }
}

fn merge_opf(target: &mut EnrichmentPayload, opf: &magpiecraft_tools::calibre::CalibreOpf) {
    if target.series.is_none() {
        target.series = opf.series.clone();
    }
    if target.series_index.is_none() {
        target.series_index = opf.series_index.clone();
    }
    if target.subjects.is_empty() {
        target.subjects = opf.subjects.clone();
    }
    if target.language.is_none() {
        target.language = opf.language.clone();
    }
}

pub fn rows_to_inspector(rows: &[EnrichmentRow]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for row in rows {
        let label = match row.source.as_str() {
            "plex" => "Plex",
            "jellyfin" => "Jellyfin",
            "calibre" => "Calibre",
            "immich" => "Immich",
            "audible" => "Audible",
            "musicbrainz" => "MusicBrainz",
            other => other,
        };
        out.push((
            "Metadata".to_string(),
            format!(
                "{label} (harvested {})",
                &row.harvested_at[..row.harvested_at.len().min(19)]
            ),
        ));
        let Ok(payload) = serde_json::from_str::<EnrichmentPayload>(&row.payload) else {
            out.push(("Payload".to_string(), "(parse error)".to_string()));
            continue;
        };
        push_payload_rows(&mut out, &payload);
    }
    out
}

fn push_payload_rows(out: &mut Vec<(String, String)>, payload: &EnrichmentPayload) {
    if let Some(t) = &payload.title {
        out.push(("Title".to_string(), t.clone()));
    }
    if !payload.authors.is_empty() {
        out.push(("Authors".to_string(), payload.authors.join(", ")));
    }
    if let Some(y) = payload.year {
        out.push(("Year".to_string(), y.to_string()));
    }
    if let Some(p) = &payload.publisher {
        out.push(("Publisher".to_string(), p.clone()));
    }
    if let Some(d) = &payload.published {
        out.push(("Published".to_string(), d.clone()));
    }
    if let Some(l) = &payload.language {
        out.push(("Language".to_string(), l.clone()));
    }
    if let Some(s) = &payload.series {
        let idx = payload
            .series_index
            .as_deref()
            .map(|i| format!(" ({i})"))
            .unwrap_or_default();
        out.push(("Series".to_string(), format!("{s}{idx}")));
    }
    if !payload.subjects.is_empty() {
        out.push(("Subjects".to_string(), payload.subjects.join(", ")));
    }
    if let Some(r) = payload.rating {
        out.push(("Rating".to_string(), format!("{r:.1}")));
    }
    if let Some(s) = &payload.studio {
        out.push(("Studio".to_string(), s.clone()));
    }
    if let Some(c) = &payload.content_rating {
        out.push(("Content rating".to_string(), c.clone()));
    }
    if let Some(t) = &payload.taken_at {
        out.push(("Taken".to_string(), t.chars().take(19).collect()));
    }
    if let Some(l) = &payload.location {
        out.push(("Location".to_string(), l.clone()));
    }
    if let Some(c) = &payload.camera {
        out.push(("Camera".to_string(), c.clone()));
    }
    if !payload.people.is_empty() {
        out.push(("People".to_string(), payload.people.join(", ")));
    }
    if !payload.albums.is_empty() {
        out.push(("Albums".to_string(), payload.albums.join(", ")));
    }
    if let Some(s) = &payload.summary {
        // Cut on a char boundary: byte slicing panics on Japanese or accented text.
        let short = if s.chars().count() > 400 {
            format!("{}...", s.chars().take(400).collect::<String>())
        } else {
            s.clone()
        };
        out.push(("Summary".to_string(), short));
    }
    if let Some(n) = &payload.match_note {
        out.push(("Match".to_string(), n.clone()));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn inspector_flattens_payload() {
        let payload = EnrichmentPayload {
            title: Some("X".into()),
            authors: vec!["A".into()],
            ..Default::default()
        };
        let row = EnrichmentRow {
            library_id: 1,
            rel: "a.epub".into(),
            source: "calibre".into(),
            harvested_at: "2026-12-05T00:00:00Z".into(),
            payload: serde_json::to_string(&payload).unwrap(),
        };
        let lines = rows_to_inspector(&[row]);
        assert!(lines.iter().any(|(k, _)| k == "Title"));
        assert!(lines.iter().any(|(_, v)| v == "X"));
    }

    #[test]
    fn stale_check_respects_day_threshold_and_handles_bad_dates() {
        let now = DateTime::parse_from_rfc3339("2026-12-07T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert!(!is_enrichment_stale("2026-12-06T12:00:00Z", now, 30));
        assert!(!is_enrichment_stale("2026-11-07T12:00:00Z", now, 30));
        assert!(is_enrichment_stale("2026-11-06T11:59:59Z", now, 30));
        assert!(!is_enrichment_stale("not-a-date", now, 30));
    }

    #[test]
    fn enrichment_summary_merges_year_series_and_tags() {
        let calibre = EnrichmentPayload {
            published: Some("1984-05-01".into()),
            series: Some("Dune Chronicles".into()),
            subjects: vec!["Sci-Fi".into(), "Classic".into()],
            ..Default::default()
        };
        let immich = EnrichmentPayload {
            albums: vec!["Vienna".into()],
            people: vec!["Sandra".into(), "sci-fi".into()],
            ..Default::default()
        };
        let row1 = EnrichmentRow {
            library_id: 1,
            rel: "dune.epub".into(),
            source: "calibre".into(),
            harvested_at: "2026-12-06T00:00:00Z".into(),
            payload: serde_json::to_string(&calibre).unwrap(),
        };
        let row2 = EnrichmentRow {
            library_id: 1,
            rel: "dune.epub".into(),
            source: "immich".into(),
            harvested_at: "2026-12-06T00:00:00Z".into(),
            payload: serde_json::to_string(&immich).unwrap(),
        };
        let mut summary = ItemEnrichmentSummary::default();
        merge_enrichment_summary(&mut summary, &row1);
        merge_enrichment_summary(&mut summary, &row2);
        assert_eq!(summary.year, Some(1984));
        assert_eq!(summary.series.as_deref(), Some("Dune Chronicles"));
        assert_eq!(summary.tags, vec!["sci-fi", "classic", "vienna", "sandra"]);
    }
}
