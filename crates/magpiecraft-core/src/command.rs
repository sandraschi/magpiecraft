//! The command bus.
//!
//! Every capability is one `Command` variant and one arm of `run`. The CLI, the
//! MCP server and the desktop app all build the same variants, so their surfaces
//! cannot drift apart. Errors are encoded here, at the boundary, as
//! `{"ok": false, "error": ..., "error_type": ...}`; callers never see a Rust
//! error type and never have to parse a message to decide what happened.

use crate::catalog::{Catalog, SearchMode};
use crate::error::{MagpieError, MagpieResult};
use crate::model::{ItemKey, MediaPillar};
use serde_json::{json, Map, Value};

#[derive(Debug, Clone)]
pub enum Command {
    Status,
    Tools,
    Sources,
    /// List bundled skills, or read one skill body by name.
    SkillRead {
        name: Option<String>,
    },
    /// Redacted LLM config: provider, model, endpoint, key presence. No network.
    LlmStatus,
    /// Live model list for one provider (curated names where no list API exists).
    LlmListModels {
        provider: Option<String>,
    },
    /// Persist the provider and model, switching Ollama VRAM to the pick.
    LlmSelect {
        provider: String,
        model: String,
        /// Which slot to write: "chat" (default) or "classify".
        slot: Option<String>,
    },
    /// Store one provider key locally. The key is never echoed back.
    LlmSetKey {
        provider: String,
        api_key: String,
        clear: bool,
    },
    /// Evict resident Ollama models, optionally keeping one warm.
    LlmEvict {
        keep: Option<String>,
    },
    /// One live completion through the selected provider. Ok only on a reply.
    LlmTest {
        prompt: Option<String>,
    },
    Libraries,
    LibraryAdd {
        name: String,
        root: String,
        kind: String,
        mature: bool,
        rtl_default: Option<bool>,
    },
    LibraryRemove {
        name: String,
        confirm: bool,
    },
    Scan {
        library: Option<String>,
        full: bool,
    },
    Browse {
        key: Option<String>,
    },
    /// Cross-library grid for video, audio, pictures or text (dashboard pillars).
    BrowsePillar {
        pillar: String,
    },
    Search {
        query: String,
        limit: usize,
        mode: SearchMode,
    },
    Item {
        key: String,
    },
    /// Harvested Plex/Jellyfin/Calibre rows for the inspector (`item_enrichment` store).
    ItemEnrichment {
        key: String,
    },
    Pages {
        key: String,
    },
    PageOffset {
        key: String,
        offset: i32,
    },
    /// Write one page of an item to a file. Read-only on the collection.
    PageExport {
        key: String,
        page: usize,
        out: String,
    },
    /// Open a non-in-app ebook with the OS handler (MOBI, AZW, etc.). Comics, photos, video and audio are in-app only.
    OpenItem {
        key: String,
    },
    Rtl {
        key: String,
        rtl: Option<bool>,
    },
    ProgressGet {
        key: String,
    },
    ProgressSet {
        key: String,
        page: usize,
        total: Option<usize>,
        finished: bool,
    },
    Continue {
        limit: usize,
    },
    Stats,
    LibraryProblems {
        limit: usize,
    },
    PosterStats,
    ExportBrowseTsv {
        key: Option<String>,
    },
    Harvest {
        source: String,
    },
    HarvestStatus,
    /// Read-only Plex Media Server source query (sections, items, recent, search).
    PlexSource {
        action: String,
        section: Option<String>,
        query: Option<String>,
    },
    Duplicates {
        library: Option<String>,
        limit: usize,
    },
    Hash {
        key: String,
    },
    ManifestWrite {
        library: String,
        out: Option<String>,
    },
    ManifestVerify {
        library: String,
        manifest: Option<String>,
    },
    Series {
        library: Option<String>,
    },
    SeriesRtl {
        library: String,
        series: String,
        rtl: Option<bool>,
    },
    Inspect {
        path: String,
    },
    Settings,
    SettingsSet {
        mature_visible: Option<bool>,
        imgdir_min_pages: Option<usize>,
        theme: Option<String>,
        skin: Option<String>,
        zoom: Option<f32>,
        drive_roots: Option<Vec<String>>,
        media_folder: Option<String>,
        butterchurn_web_url: Option<String>,
        visualizer_engine: Option<String>,
        visualizer_scene: Option<String>,
        card_decor: Option<String>,
        backdrop: Option<String>,
        browse_layout: Option<String>,
        browse_sort: Option<String>,
    },
    /// Items whose filename parse was uncertain.
    Review {
        library: Option<String>,
        limit: usize,
    },
    /// What checksum verification is due, per library.
    VerifyStatus {
        every_days: i64,
    },
    /// Verify the libraries that are due (the first run writes the baseline).
    VerifyRun {
        library: Option<String>,
        every_days: i64,
        force: bool,
    },
    /// Where each library stands against the configured backup roots.
    BackupStatus,
    /// Set or clear the backup roots.
    BackupRoots {
        roots: Vec<String>,
        clear: bool,
    },
    /// Near duplicates: perceptual images, and videos with the same title and year.
    NearDuplicates {
        limit: usize,
    },
    /// Subtitle sidecars and embedded tracks for one item.
    Subs {
        key: String,
    },
    /// Shift a subtitle file by seconds into a new file.
    SubsShift {
        path: String,
        seconds: f64,
        out: Option<String>,
    },
    /// Convert a subtitle file to srt or vtt into a new file.
    SubsConvert {
        path: String,
        to: String,
        out: Option<String>,
    },
    /// Extract an embedded subtitle stream with ffmpeg.
    SubsExtract {
        key: String,
        subtitle_index: u32,
        out: String,
    },
    /// Generate an SRT sidecar with whisperx/whisper on this machine.
    SubsGenerate {
        key: String,
        model: Option<String>,
        lang: Option<String>,
        out: Option<String>,
    },
    /// The ffmpeg preset catalogue.
    Presets,
    /// Build (but do not apply) a conversion plan for one item.
    PlanConvert {
        key: String,
        preset: String,
        out: Option<String>,
    },
    /// Build (but do not apply) a verified backup copy plan.
    PlanBackup {
        library: Option<String>,
        to: String,
        verify: bool,
        limit: usize,
    },
    /// Build a 3-2-1 backup plan executed via LifeboatCraft (Tier 5 chunk 22
    /// glue). Pure plan data: the ordered LifeboatCraft MCP calls. Nothing is
    /// copied, no network, no writes.
    Lifeboat321 {
        library: String,
        local: String,
        nas: String,
        cloud: String,
        cloud_opts: Vec<String>,
        password_env: String,
    },
    /// Build (but do not apply) a rename plan.
    PlanRename {
        library: Option<String>,
        preset: String,
        limit: usize,
    },
    /// Build (but do not apply) a quarantine plan for one item.
    PlanQuarantine {
        key: String,
    },
    /// Build (but do not apply) a cleanup plan: empty folders, orphans, samples, junk.
    PlanCleanup {
        library: Option<String>,
    },
    Plans,
    /// Apply a saved plan. Requires confirm.
    ApplyPlan {
        id: String,
        confirm: bool,
    },
    Journals,
    /// Reverse an applied plan. Requires confirm.
    Undo {
        id: String,
        confirm: bool,
    },
    /// Physical disks the libraries sit on, with health warnings.
    DriveHealth,
    /// First-run inventory: installed media apps and what each stash offers.
    AppInventory,
    /// Fast volume list for first-run triage (no SMART, no counters).
    QuickDisks,
    /// Import the best available poster for one item into the cover cache.
    PosterImport {
        key: String,
    },
    /// Import missing posters for video items. Limit 0 means every video.
    PosterSweep {
        library: Option<String>,
        limit: usize,
    },
    /// Propose one library per level-2 folder under each drive root.
    ProposeLibraries {
        roots: Option<Vec<String>>,
        media_folder: Option<String>,
    },
    /// Analyse one classical file name: opus/catalogue number, movement,
    /// performer and track number. Pure string work, no disk or network.
    ParseClassical {
        name: String,
        parent: Option<String>,
    },
    /// Identify the CD for one track through MusicBrainz (read-only API):
    /// work, conductor and year become a recording search, releases come
    /// back as CD candidates and the pick is stored as `musicbrainz`
    /// enrichment for the inspector.
    CdIdentify {
        key: String,
    },
}

impl Command {
    /// Stable id used in tests, logs and the command palette.
    pub fn id(&self) -> &'static str {
        match self {
            Command::Status => "status",
            Command::Tools => "tools",
            Command::Sources => "sources",
            Command::SkillRead { .. } => "skill.read",
            Command::LlmStatus => "llm.status",
            Command::LlmListModels { .. } => "llm.list_models",
            Command::LlmSelect { .. } => "llm.select",
            Command::LlmSetKey { .. } => "llm.set_key",
            Command::LlmEvict { .. } => "llm.evict",
            Command::LlmTest { .. } => "llm.test",
            Command::Libraries => "libraries",
            Command::LibraryAdd { .. } => "library.add",
            Command::LibraryRemove { .. } => "library.remove",
            Command::Scan { .. } => "scan",
            Command::Browse { .. } => "browse",
            Command::BrowsePillar { .. } => "browse.pillar",
            Command::Search { .. } => "search",
            Command::Item { .. } => "item",
            Command::ItemEnrichment { .. } => "item.enrichment",
            Command::Pages { .. } => "pages",
            Command::PageOffset { .. } => "page_offset",
            Command::PageExport { .. } => "page_export",
            Command::OpenItem { .. } => "open",
            Command::Rtl { .. } => "rtl",
            Command::ProgressGet { .. } => "progress.get",
            Command::ProgressSet { .. } => "progress.set",
            Command::Continue { .. } => "continue",
            Command::Stats => "stats",
            Command::PosterStats => "poster.stats",
            Command::ExportBrowseTsv { .. } => "browse.export_tsv",
            Command::Harvest { .. } => "harvest",
            Command::HarvestStatus => "harvest.status",
            Command::PlexSource { .. } => "plex.source",
            Command::LibraryProblems { .. } => "library.problems",
            Command::Duplicates { .. } => "duplicates",
            Command::Hash { .. } => "hash",
            Command::ManifestWrite { .. } => "manifest.write",
            Command::ManifestVerify { .. } => "manifest.verify",
            Command::Series { .. } => "series",
            Command::SeriesRtl { .. } => "series.rtl",
            Command::Inspect { .. } => "inspect",
            Command::Settings => "settings",
            Command::SettingsSet { .. } => "settings.set",
            Command::Review { .. } => "review",
            Command::VerifyStatus { .. } => "verify.status",
            Command::VerifyRun { .. } => "verify.run",
            Command::BackupStatus => "backup.status",
            Command::BackupRoots { .. } => "backup.roots",
            Command::Lifeboat321 { .. } => "backup.lifeboat321",
            Command::NearDuplicates { .. } => "dupes.near",
            Command::PlanBackup { .. } => "backup.plan",
            Command::Subs { .. } => "subs",
            Command::SubsShift { .. } => "subs.shift",
            Command::SubsConvert { .. } => "subs.convert",
            Command::SubsExtract { .. } => "subs.extract",
            Command::SubsGenerate { .. } => "subs.generate",
            Command::Presets => "presets",
            Command::PlanConvert { .. } => "convert.plan",
            Command::PlanRename { .. } => "plan.rename",
            Command::PlanQuarantine { .. } => "plan.quarantine",
            Command::PlanCleanup { .. } => "plan.cleanup",
            Command::Plans => "plans",
            Command::ApplyPlan { .. } => "apply",
            Command::Journals => "journals",
            Command::Undo { .. } => "undo",
            Command::DriveHealth => "drive.health",
            Command::AppInventory => "onboard.apps",
            Command::QuickDisks => "onboard.disks",
            Command::PosterImport { .. } => "poster.import",
            Command::PosterSweep { .. } => "poster.sweep",
            Command::ProposeLibraries { .. } => "propose.libraries",
            Command::ParseClassical { .. } => "parse.classical",
            Command::CdIdentify { .. } => "cd.identify",
        }
    }
}

/// Run one command and encode the outcome. Never panics, never returns `Err`.
pub fn dispatch(catalog: &mut Catalog, cmd: Command) -> Value {
    let id = cmd.id();
    match run(catalog, cmd) {
        Ok(value) => match value {
            Value::Object(mut map) => {
                map.insert("ok".to_string(), Value::Bool(true));
                map.insert("command".to_string(), Value::String(id.to_string()));
                Value::Object(map)
            }
            other => json!({ "ok": true, "command": id, "value": other }),
        },
        Err(e) => {
            let mut map = Map::new();
            map.insert("ok".to_string(), Value::Bool(false));
            map.insert("command".to_string(), Value::String(id.to_string()));
            map.insert("error".to_string(), Value::String(e.to_string()));
            map.insert(
                "error_type".to_string(),
                Value::String(e.kind().to_string()),
            );
            Value::Object(map)
        }
    }
}

fn to_value<T: serde::Serialize>(value: T) -> MagpieResult<Value> {
    serde_json::to_value(value).map_err(|e| MagpieError::invalid(format!("serialize: {e}")))
}

/// Redacted LLM status: provider, model, endpoint and key presence flags.
/// No network, so Settings and agents can call it freely. The key values
/// never leave the config file.
fn llm_status() -> MagpieResult<Value> {
    let config = crate::llm::load_config();
    let provider = config.provider_enum();
    Ok(json!({
        "provider": provider.id(),
        "provider_label": provider.label(),
        "model": config.model,
        "endpoint": config.endpoint(),
        "local": provider.local(),
        "keys_present": config.keys_present().into_iter().map(|(id, present)| {
            json!({"provider": id, "present": present})
        }).collect::<Vec<_>>(),
        "tools_enabled": config.tools_enabled,
        "save_transcripts": config.save_transcripts,
        "config_file": crate::llm::config_path(),
    }))
}

/// Live model list for one provider (or the configured one). Anthropic and
/// Gemini have no list API and return their curated names.
fn llm_list_models(provider: Option<&str>) -> MagpieResult<Value> {
    use crate::llm::{
        probe_ollama, probe_openai_models, LlmProvider, ANTHROPIC_MODELS, GEMINI_MODELS,
    };
    let name = provider.unwrap_or("").trim();
    let selected = if name.is_empty() {
        crate::llm::load_config().provider_enum()
    } else {
        LlmProvider::parse(name)
            .ok_or_else(|| MagpieError::invalid(format!("unknown provider: {name}")))?
    };
    if !selected.has_list_api() {
        let curated = match selected {
            LlmProvider::Anthropic => ANTHROPIC_MODELS,
            _ => GEMINI_MODELS,
        };
        return Ok(json!({
            "provider": selected.id(),
            "live": false,
            "models": curated.iter().map(|m| json!({"name": m})).collect::<Vec<_>>(),
        }));
    }
    let full = crate::llm::load_config();
    let models = match selected {
        LlmProvider::Ollama => probe_ollama(&full)?,
        _ => {
            let endpoint = match selected {
                LlmProvider::LmStudio => full.lmstudio_endpoint.clone(),
                _ => full.endpoint(),
            };
            probe_openai_models(&endpoint)?
        }
    };
    Ok(json!({
        "provider": selected.id(),
        "live": true,
        "models": models.iter().map(|m| {
            json!({"name": m.name, "size_gb": m.size_gb, "resident": m.resident})
        }).collect::<Vec<_>>(),
    }))
}

/// Persist the provider and model, switching Ollama VRAM to the pick.
/// An empty model refuses: there is no fallback model. With slot "classify"
/// the pair is stored as the classifier override instead of the chat pair,
/// and no VRAM switch happens (classification warms nothing on its own).
fn llm_select(provider: &str, model: &str, slot: Option<&str>) -> MagpieResult<Value> {
    use crate::llm::{load_config, save_config, switch_ollama_model, LlmProvider};
    let selected = LlmProvider::parse(provider)
        .ok_or_else(|| MagpieError::invalid(format!("unknown provider: {provider}")))?;
    if model.trim().is_empty() {
        return Err(MagpieError::invalid(
            "model is empty: discovery lists installed models",
        ));
    }
    let classify = slot
        .map(str::trim)
        .is_some_and(|s| s.eq_ignore_ascii_case("classify"));
    let mut config = load_config();
    if classify {
        config.classify_provider = selected.id().to_string();
        config.classify_model = model.trim().to_string();
        save_config(&config).map_err(MagpieError::llm)?;
        return Ok(json!({
            "slot": "classify",
            "provider": selected.id(),
            "model": config.classify_model,
        }));
    }
    config.provider = selected.id().to_string();
    config.model = model.trim().to_string();
    save_config(&config).map_err(MagpieError::llm)?;
    let vram = if selected == LlmProvider::Ollama {
        switch_ollama_model(&config, config.model.trim()).map_err(crate::MagpieError::from)?
    } else {
        json!({"evicted": [], "warmed": model.trim(), "warm_ok": true})
    };
    Ok(json!({
        "provider": selected.id(),
        "model": config.model,
        "vram": vram,
    }))
}

/// Store one provider key locally. The reply carries presence, never the key.
/// `clear` forgets the stored key. Empty input without clear keeps storage.
fn llm_set_key(provider: &str, api_key: &str, clear: bool) -> MagpieResult<Value> {
    use crate::llm::{load_config, save_config, LlmProvider};
    let selected = LlmProvider::parse(provider)
        .ok_or_else(|| MagpieError::invalid(format!("unknown provider: {provider}")))?;
    if selected.local() {
        return Err(MagpieError::invalid(format!(
            "{} is local and takes no key",
            selected.id()
        )));
    }
    let mut config = load_config();
    let slot = match selected {
        LlmProvider::OpenAi => &mut config.openai_key,
        LlmProvider::Anthropic => &mut config.anthropic_key,
        LlmProvider::DeepSeek => &mut config.deepseek_key,
        LlmProvider::Meta => &mut config.meta_key,
        LlmProvider::OpenRouter => &mut config.openrouter_key,
        LlmProvider::Custom => &mut config.custom_key,
        LlmProvider::Gemini => &mut config.gemini_key,
        _ => return Err(MagpieError::invalid("no key slot for a local provider")),
    };
    if clear {
        slot.clear();
    } else if !api_key.trim().is_empty() {
        *slot = api_key.trim().to_string();
    }
    save_config(&config).map_err(MagpieError::llm)?;
    Ok(json!({
        "provider": selected.id(),
        "key_present": !config.resolve_key(selected).is_empty(),
    }))
}

/// Evict resident Ollama models, optionally keeping one.
fn llm_evict(keep: Option<&str>) -> MagpieResult<Value> {
    use crate::llm::{load_config, switch_ollama_model};
    let config = load_config();
    switch_ollama_model(&config, keep.unwrap_or("").trim()).map_err(crate::MagpieError::from)
}

/// One live completion through the selected provider. Ok only on a reply.
fn llm_test(prompt: Option<&str>) -> MagpieResult<Value> {
    use crate::llm::{load_config, test_completion};
    let config = load_config();
    test_completion(&config, prompt).map_err(crate::MagpieError::from)
}

fn run(catalog: &mut Catalog, cmd: Command) -> MagpieResult<Value> {
    match cmd {
        Command::Status => catalog.status(),
        Command::Tools => Ok(catalog.tools_report()),
        Command::Sources => Ok(catalog.source_registry()),
        Command::Libraries => to_value(catalog.libraries()?),
        Command::LibraryAdd {
            name,
            root,
            kind,
            mature,
            rtl_default,
        } => to_value(catalog.add_library(&name, &root, &kind, mature, rtl_default)?),
        Command::LibraryRemove { name, confirm } => catalog.remove_library(&name, confirm),
        Command::Scan { library, full } => to_value(catalog.scan(library.as_deref(), full)?),
        Command::Browse { key } => to_value(catalog.browse(key.as_deref())?),
        Command::BrowsePillar { pillar } => {
            let p = MediaPillar::parse(&pillar).ok_or_else(|| {
                MagpieError::invalid(format!(
                    "unknown pillar {pillar:?}; use video, audio, pictures or text"
                ))
            })?;
            to_value(catalog.browse_pillar(p)?)
        }
        Command::Search { query, limit, mode } => to_value(catalog.search(&query, limit, mode)?),
        Command::Item { key } => to_value(catalog.item(&key)?),
        Command::ItemEnrichment { key } => {
            let rows = catalog.item_external_metadata(&key);
            let enrichment: Vec<Value> = rows
                .into_iter()
                .map(|(field, value)| json!({ "field": field, "value": value }))
                .collect();
            Ok(json!({ "key": key, "enrichment": enrichment }))
        }
        Command::Pages { key } => to_value(catalog.pages(&key)?),
        Command::PageOffset { key, offset } => catalog.set_page_offset(&key, offset),
        Command::PageExport { key, page, out } => catalog.export_page(&key, page, &out),
        Command::OpenItem { key } => catalog.open_item(&key),
        Command::Rtl { key, rtl } => catalog.set_item_rtl(&key, rtl),
        Command::ProgressGet { key } => to_value(catalog.progress_get(&key)?),
        Command::ProgressSet {
            key,
            page,
            total,
            finished,
        } => to_value(catalog.progress_set(&key, page, total, finished)?),
        Command::Continue { limit } => catalog.continue_reading(limit),
        Command::Stats => to_value(catalog.stats()?),
        Command::PosterStats => to_value(catalog.poster_stats()?),
        Command::ExportBrowseTsv { key } => {
            let path = catalog.export_browse_tsv(key.as_deref(), true)?;
            to_value(json!({ "ok": true, "path": path.display().to_string() }))
        }
        Command::Harvest { source } => to_value(catalog.harvest(&source)?),
        Command::HarvestStatus => to_value(catalog.harvest_status()?),
        Command::PlexSource {
            action,
            section,
            query,
        } => catalog.plex_source(&action, section.as_deref(), query.as_deref()),
        Command::LibraryProblems { limit } => {
            let limit = if limit == 0 { 200 } else { limit };
            to_value(catalog.library_problems(limit)?)
        }
        Command::Duplicates { library, limit } => {
            to_value(catalog.duplicates(library.as_deref(), limit)?)
        }
        Command::Hash { key } => catalog.hash_item(&key),
        Command::ManifestWrite { library, out } => catalog.manifest_write(&library, out.as_deref()),
        Command::ManifestVerify { library, manifest } => {
            catalog.manifest_verify(&library, manifest.as_deref())
        }
        Command::Series { library } => to_value(catalog.series_list(library.as_deref())?),
        Command::SeriesRtl {
            library,
            series,
            rtl,
        } => catalog.series_set_rtl(&library, &series, rtl),
        Command::Inspect { path } => catalog.inspect(&path),
        Command::SkillRead { name } => crate::skills::read(name.as_deref()),
        Command::LlmStatus => llm_status(),
        Command::LlmListModels { provider } => llm_list_models(provider.as_deref()),
        Command::LlmSelect {
            provider,
            model,
            slot,
        } => llm_select(&provider, &model, slot.as_deref()),
        Command::LlmSetKey {
            provider,
            api_key,
            clear,
        } => llm_set_key(&provider, &api_key, clear),
        Command::LlmEvict { keep } => llm_evict(keep.as_deref()),
        Command::LlmTest { prompt } => llm_test(prompt.as_deref()),
        Command::Settings => to_value(catalog.settings().clone()),
        Command::SettingsSet {
            mature_visible,
            imgdir_min_pages,
            theme,
            skin,
            zoom,
            drive_roots,
            media_folder,
            butterchurn_web_url,
            visualizer_engine,
            visualizer_scene,
            card_decor,
            backdrop,
            browse_layout,
            browse_sort,
        } => {
            let mut settings = catalog.settings().clone();
            if let Some(v) = mature_visible {
                settings.mature_visible = v;
            }
            if let Some(v) = imgdir_min_pages {
                settings.imgdir_min_pages = v;
            }
            // The skin wins when both are given; a bare theme maps to the default
            // skin of that mode so the old flag keeps working.
            if let Some(v) = skin {
                settings.skin = v;
            } else if let Some(v) = theme {
                match v.trim().to_ascii_lowercase().as_str() {
                    "light" | "paper" => settings.skin = "paper-library".to_string(),
                    "dark" | "ink" => settings.skin = "magpie-ink".to_string(),
                    "neon" => settings.skin = "neon-shelf".to_string(),
                    _ => {}
                }
            }
            if let Some(v) = zoom {
                settings.zoom = v;
            }
            if let Some(roots) = drive_roots {
                settings.drive_roots = roots;
            }
            if let Some(folder) = media_folder {
                settings.media_folder = folder;
            }
            if let Some(v) = butterchurn_web_url {
                settings.butterchurn_web_url = v;
            }
            if let Some(v) = visualizer_engine {
                settings.visualizer_engine = v;
            }
            if let Some(v) = visualizer_scene {
                settings.visualizer_scene = v;
            }
            if let Some(v) = card_decor {
                settings.card_decor = v;
            }
            if let Some(v) = backdrop {
                settings.backdrop = v;
            }
            if let Some(v) = browse_layout {
                settings.browse_layout = v;
            }
            if let Some(v) = browse_sort {
                settings.browse_sort = v;
            }
            to_value(catalog.set_settings(settings.sanitised())?)
        }
        Command::Review { library, limit } => catalog.review(library.as_deref(), limit),
        Command::VerifyStatus { every_days } => catalog.verify_status(every_days),
        Command::VerifyRun {
            library,
            every_days,
            force,
        } => catalog.verify_run(library.as_deref(), every_days, force),
        Command::BackupStatus => catalog.backup_status(),
        Command::BackupRoots { roots, clear } => catalog.set_backup_roots(&roots, clear),
        Command::Lifeboat321 {
            library,
            local,
            nas,
            cloud,
            cloud_opts,
            password_env,
        } => {
            let opts = crate::lifeboat::parse_opts(&cloud_opts)
                .map_err(crate::error::MagpieError::Invalid)?;
            crate::lifeboat::plan_321(&library, &local, &nas, &cloud, &opts, &password_env)
                .map_err(crate::error::MagpieError::Invalid)
        }
        Command::NearDuplicates { limit } => catalog.near_duplicates(limit),
        Command::PlanBackup {
            library,
            to,
            verify,
            limit,
        } => catalog.plan_backup(library.as_deref(), &to, verify, limit),
        Command::Subs { key } => catalog.subs_list(&key),
        Command::SubsShift { path, seconds, out } => {
            catalog.subs_shift(&path, seconds, out.as_deref())
        }
        Command::SubsConvert { path, to, out } => catalog.subs_convert(&path, &to, out.as_deref()),
        Command::SubsExtract {
            key,
            subtitle_index,
            out,
        } => catalog.subs_extract(&key, subtitle_index, &out),
        Command::SubsGenerate {
            key,
            model,
            lang,
            out,
        } => catalog.subs_generate(&key, model.as_deref(), lang.as_deref(), out.as_deref()),
        Command::Presets => Ok(catalog.presets()),
        Command::PlanConvert { key, preset, out } => {
            catalog.plan_convert(&key, &preset, out.as_deref())
        }
        Command::PlanRename {
            library,
            preset,
            limit,
        } => catalog.plan_rename(library.as_deref(), &preset, limit),
        Command::PlanQuarantine { key } => catalog.plan_quarantine(&key),
        Command::PlanCleanup { library } => catalog.plan_cleanup(library.as_deref()),
        Command::Plans => catalog.plans(),
        Command::ApplyPlan { id, confirm } => catalog.apply_plan(&id, confirm),
        Command::Journals => catalog.journals(),
        Command::Undo { id, confirm } => catalog.undo(&id, confirm),
        Command::DriveHealth => drive_health_report(catalog),
        Command::AppInventory => Ok(catalog.apps_report()),
        Command::QuickDisks => Ok(json!({ "volumes": magpiecraft_tools::apps::volume_layout()? })),
        Command::PosterImport { key } => {
            let home = catalog.plex_home();
            let plex = home
                .as_ref()
                .map(|h| magpiecraft_tools::plex::PlexIndex::open(h));
            match plex {
                Some(index) => to_value(catalog.import_poster(&index, &key)?),
                None => to_value(catalog.import_poster_without_plex(&key)?),
            }
        }
        Command::PosterSweep { library, limit } => {
            to_value(catalog.poster_sweep(library.as_deref(), limit)?)
        }
        Command::ParseClassical { name, parent } => {
            let info =
                crate::classical::parse_classical_filename(&name, parent.as_deref().unwrap_or(""));
            to_value(info)
        }
        Command::CdIdentify { key } => catalog.identify_cd(&key),
        Command::ProposeLibraries {
            roots,
            media_folder,
        } => {
            let settings = catalog.settings().clone();
            let folder = media_folder
                .as_deref()
                .map(str::trim)
                .filter(|f| !f.is_empty())
                .unwrap_or(&settings.media_folder)
                .to_string();
            let resolved = match roots {
                Some(explicit) if !explicit.is_empty() => explicit,
                _ => settings.drive_roots.clone(),
            };
            if resolved.is_empty() {
                return Err(MagpieError::invalid(
                    "no drive roots: set them in Settings or pass roots".to_string(),
                ));
            }
            to_value(crate::drives::propose_libraries(&resolved, &folder))
        }
    }
}

/// Physical disks behind every library root, with warnings for anything that
/// looks sick or nearly full. A slow or missing counter set degrades to
/// unknown, never to invented zeros.
fn drive_health_report(catalog: &mut Catalog) -> MagpieResult<Value> {
    let libraries = catalog
        .libraries()?
        .into_iter()
        .map(|lib| (lib.name, lib.root))
        .collect::<Vec<_>>();
    let report = magpiecraft_health::smart::drive_health(&libraries)?;
    to_value(report)
}

/// Names accepted by the CLI and MCP for a search mode.
pub fn parse_search_mode(s: &str) -> MagpieResult<SearchMode> {
    SearchMode::parse(s).ok_or_else(|| {
        MagpieError::invalid(format!(
            "unknown search mode {s}: use auto, fts or substring"
        ))
    })
}

/// Split a key argument, accepting either `lib:3|rel` or a bare relative path
/// when a library id was supplied separately.
pub fn key_with_library(key: &str, library_id: Option<i64>) -> MagpieResult<String> {
    if ItemKey::parse(key).is_some() {
        return Ok(key.to_string());
    }
    match library_id {
        Some(id) => Ok(ItemKey::new(id, key).as_string()),
        None => Err(MagpieError::invalid(format!(
            "not an item key: {key} (expected lib:<id>|<path>)"
        ))),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::config::Paths;

    /// Both poster tests rewrite one process-wide env var; the harness runs
    /// tests in parallel, so they take turns.
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn catalog() -> Catalog {
        let home = std::env::temp_dir().join(format!(
            "magpie-cmd-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        Catalog::open_in_memory(Paths::at(home)).unwrap()
    }

    #[test]
    fn browse_pillar_rejects_unknown_pillar() {
        let mut c = catalog();
        let bad = dispatch(
            &mut c,
            Command::BrowsePillar {
                pillar: "games".to_string(),
            },
        );
        assert_eq!(bad["ok"], json!(false));
        assert_eq!(bad["command"], json!("browse.pillar"));
    }

    #[test]
    fn every_result_carries_ok_and_the_command_id() {
        let mut c = catalog();
        let status = dispatch(&mut c, Command::Status);
        assert_eq!(status["ok"], json!(true));
        assert_eq!(status["command"], json!("status"));
        assert_eq!(status["app"], json!("magpiecraft"));
        let libs = dispatch(&mut c, Command::Libraries);
        assert_eq!(libs["ok"], json!(true));
        assert!(
            libs["value"].is_array(),
            "a list result is wrapped under value"
        );
    }

    #[test]
    fn errors_are_encoded_with_a_kind_and_never_panic() {
        let mut c = catalog();
        let missing = dispatch(
            &mut c,
            Command::Item {
                key: "lib:9|nope.cbz".to_string(),
            },
        );
        assert_eq!(missing["ok"], json!(false));
        assert_eq!(missing["error_type"], json!("not_found"));
        let bad_key = dispatch(
            &mut c,
            Command::Pages {
                key: "nonsense".to_string(),
            },
        );
        assert_eq!(bad_key["error_type"], json!("invalid"));
        let remove = dispatch(
            &mut c,
            Command::LibraryRemove {
                name: "x".to_string(),
                confirm: false,
            },
        );
        assert_eq!(remove["error_type"], json!("confirm_required"));
    }

    #[test]
    fn commands_have_stable_ids() {
        assert_eq!(
            Command::Search {
                query: "a".into(),
                limit: 1,
                mode: SearchMode::Auto
            }
            .id(),
            "search"
        );
        assert_eq!(
            Command::ParseClassical {
                name: "x".into(),
                parent: None
            }
            .id(),
            "parse.classical"
        );
        assert_eq!(
            Command::CdIdentify {
                key: "lib:1|x.mp3".into()
            }
            .id(),
            "cd.identify"
        );
        assert_eq!(
            Command::SeriesRtl {
                library: "l".into(),
                series: "s".into(),
                rtl: Some(true)
            }
            .id(),
            "series.rtl"
        );
    }

    #[test]
    fn search_mode_parsing_is_strict() {
        assert_eq!(parse_search_mode("auto").unwrap(), SearchMode::Auto);
        assert_eq!(parse_search_mode("fts").unwrap(), SearchMode::Fts);
        assert!(parse_search_mode("fuzzy").is_err());
        assert_eq!(
            key_with_library("a/b.cbz", Some(2)).unwrap(),
            "lib:2|a/b.cbz"
        );
        assert!(key_with_library("a/b.cbz", None).is_err());
    }

    #[test]
    fn llm_failure_paths_refuse_before_writing() {
        let mut c = catalog();
        // Unknown provider: refused, nothing persisted.
        let bad = dispatch(
            &mut c,
            Command::LlmSelect {
                provider: "nope".to_string(),
                model: "x".to_string(),
                slot: None,
            },
        );
        assert_eq!(bad["ok"], json!(false));
        assert_eq!(bad["error_type"], json!("invalid"));
        // Local providers take no key.
        let local = dispatch(
            &mut c,
            Command::LlmSetKey {
                provider: "ollama".to_string(),
                api_key: "k".to_string(),
                clear: false,
            },
        );
        assert_eq!(local["ok"], json!(false));
        // Empty model: refused, so there is never a fallback model.
        let empty = dispatch(
            &mut c,
            Command::LlmSelect {
                provider: "ollama".to_string(),
                model: "  ".to_string(),
                slot: None,
            },
        );
        assert_eq!(empty["ok"], json!(false));
        // Classify slot writes the override, never the chat pair.
        let cls = dispatch(
            &mut c,
            Command::LlmSelect {
                provider: "ollama".to_string(),
                model: "  ".to_string(),
                slot: Some("classify".to_string()),
            },
        );
        assert_eq!(cls["ok"], json!(false));
    }

    #[test]
    fn subs_generate_refuses_unknown_keys_without_a_binary() {
        let mut c = catalog();
        // No library, no file, no whisper binary involved: resolution fails first.
        let missing = dispatch(
            &mut c,
            Command::SubsGenerate {
                key: "lib:9|nope.mkv".to_string(),
                model: None,
                lang: Some("en".to_string()),
                out: None,
            },
        );
        assert_eq!(missing["ok"], json!(false));
        let empty = dispatch(
            &mut c,
            Command::SubsGenerate {
                key: "".to_string(),
                model: None,
                lang: None,
                out: None,
            },
        );
        assert_eq!(empty["ok"], json!(false));
    }

    /// Tests that set MAGPIECRAFT_PLEX_HOME (or read it through the app inventory)
    /// must not run at the same time: the variable is process-wide.
    static PLEX_ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn onboard_inventory_lists_seven_apps_and_volumes() {
        let _env = PLEX_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let mut c = catalog();
        let apps = dispatch(&mut c, Command::AppInventory);
        assert_eq!(apps["apps"].as_array().map(|a| a.len()), Some(7));
        assert!(apps["ready"].as_u64().is_some());
        let ids: Vec<String> = apps["apps"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|a| a.get("id").and_then(|v| v.as_str()).map(str::to_string))
            .collect();
        for id in [
            "plex", "jellyfin", "calibre", "immich", "komga", "kavita", "digibib5",
        ] {
            assert!(ids.contains(&id.to_string()), "{ids:?}");
        }
        let disks = dispatch(&mut c, Command::QuickDisks);
        // The drive query is a Windows one; where it fails the answer says so.
        assert!(disks["volumes"].is_array() || !cfg!(windows));
        assert_eq!(disks["ok"], json!(disks["volumes"].is_array()));
    }

    #[test]
    fn poster_import_uses_plex_bundle_then_cache() {
        let _env = PLEX_ENV.lock().unwrap_or_else(|e| e.into_inner());
        use std::io::Write as _;
        let _guard = ENV_LOCK.lock().unwrap();
        // Fixture collection with one video file.
        let base = std::env::temp_dir().join(format!(
            "magpie-poster-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let videos = base.join("media");
        std::fs::create_dir_all(&videos).unwrap();
        let film = videos.join("ep01.mkv");
        std::fs::write(&film, b"not a real video").unwrap();
        // The catalogue stores canonical roots. On a CI runner TEMP is an 8.3
        // path (RUNNER~1), so the Plex row has to carry the long form too.
        let film = crate::paths::normalize_media_path(&film);
        let mut c = catalog();
        let lib = c
            .add_library("Vids", videos.to_str().unwrap(), "video", false, None)
            .unwrap();
        c.scan(None, false).unwrap();
        let key = format!("lib:{}|ep01.mkv", lib.id);
        // Fixture Plex home whose database points at the same file.
        let plex_home = base.join("plex");
        let db_dir = plex_home.join("Plug-in Support/Databases");
        std::fs::create_dir_all(&db_dir).unwrap();
        let conn =
            rusqlite::Connection::open(db_dir.join("com.plexapp.plugins.library.db")).unwrap();
        conn.execute_batch(&format!(
            "CREATE TABLE media_parts (id INTEGER PRIMARY KEY, media_item_id integer, file varchar(255));
             CREATE TABLE media_items (id INTEGER PRIMARY KEY, metadata_item_id integer);
             CREATE TABLE metadata_items (id INTEGER PRIMARY KEY, parent_id integer, user_thumb_url varchar(255));
             INSERT INTO metadata_items (id, parent_id, user_thumb_url) VALUES (5, NULL, 'metadata://posters/fixture_abc');
             INSERT INTO media_items (id, metadata_item_id) VALUES (6, 5);
             INSERT INTO media_parts (id, media_item_id, file) VALUES (7, 6, '{}');",
            film.display().to_string().replace('\'', "''")
        ))
        .unwrap();
        drop(conn);
        let poster_dir =
            plex_home.join("Metadata/Movies/0/deadbeef.bundle/Contents/_combined/posters");
        std::fs::create_dir_all(&poster_dir).unwrap();
        let rgba =
            image::RgbaImage::from_fn(16, 16, |x, y| image::Rgba([x as u8, y as u8, 128, 255]));
        let jpeg = crate::images::encode_jpeg(&image::DynamicImage::ImageRgba8(rgba), 80).unwrap();
        let mut f = std::fs::File::create(poster_dir.join("fixture_abc")).unwrap();
        f.write_all(&jpeg).unwrap();
        std::env::set_var("MAGPIECRAFT_PLEX_HOME", &plex_home);
        let first = dispatch(&mut c, Command::PosterImport { key: key.clone() });
        assert_eq!(first["ok"], json!(true), "poster.import answered {first}");
        assert_eq!(first["source"], json!("plex"));
        assert_eq!(first["cached"], json!(false));
        let second = dispatch(&mut c, Command::PosterImport { key: key.clone() });
        assert_eq!(second["cached"], json!(true));
        let sweep = dispatch(
            &mut c,
            Command::PosterSweep {
                library: None,
                limit: 0,
            },
        );
        assert_eq!(sweep["imported"], json!(0));
        assert_eq!(sweep["skipped_cached"], json!(1));
        std::env::remove_var("MAGPIECRAFT_PLEX_HOME");
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn poster_import_covers_photos_and_audio_sidecars() {
        let _env = PLEX_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let _guard = ENV_LOCK.lock().unwrap();
        let base = std::env::temp_dir().join(format!(
            "magpie-poster-pa-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let photos = base.join("photos");
        let music = base.join("music");
        std::fs::create_dir_all(&photos).unwrap();
        std::fs::create_dir_all(&music).unwrap();
        let rgba =
            image::RgbaImage::from_fn(24, 16, |x, y| image::Rgba([x as u8, y as u8, 77, 255]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(rgba)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        std::fs::write(photos.join("painting.png"), &png).unwrap();
        std::fs::write(music.join("track.mp3"), b"not real audio").unwrap();
        let jpeg = crate::images::encode_jpeg(
            &image::DynamicImage::ImageRgba8(image::RgbaImage::from_fn(16, 16, |x, y| {
                image::Rgba([x as u8, y as u8, 9, 255])
            })),
            80,
        )
        .unwrap();
        std::fs::write(music.join("folder.jpg"), &jpeg).unwrap();
        let mut c = catalog();
        c.add_library("Pics", photos.to_str().unwrap(), "photo", false, None)
            .unwrap();
        c.add_library("Jazz", music.to_str().unwrap(), "audio", false, None)
            .unwrap();
        c.scan(None, false).unwrap();
        std::env::set_var("MAGPIECRAFT_PLEX_HOME", base.join("no-plex-here"));
        let photo = dispatch(
            &mut c,
            Command::PosterImport {
                key: "lib:1|painting.png".to_string(),
            },
        );
        assert_eq!(photo["ok"], json!(true));
        assert_eq!(photo["source"], json!("content"));
        let audio = dispatch(
            &mut c,
            Command::PosterImport {
                key: "lib:2|track.mp3".to_string(),
            },
        );
        assert_eq!(audio["ok"], json!(true));
        assert_eq!(audio["source"], json!("sidecar"));
        let sweep = dispatch(
            &mut c,
            Command::PosterSweep {
                library: None,
                limit: 0,
            },
        );
        assert_eq!(sweep["imported"], json!(0));
        assert_eq!(sweep["skipped_cached"], json!(2));
        std::env::remove_var("MAGPIECRAFT_PLEX_HOME");
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn propose_libraries_needs_roots_and_warns_on_missing() {
        let mut c = catalog();
        let none = dispatch(
            &mut c,
            Command::ProposeLibraries {
                roots: None,
                media_folder: None,
            },
        );
        assert_eq!(none["ok"], json!(false));
        assert_eq!(none["error_type"], json!("invalid"));
        let missing = dispatch(
            &mut c,
            Command::ProposeLibraries {
                roots: Some(vec!["Z:/Nope".to_string()]),
                media_folder: None,
            },
        );
        assert_eq!(missing["ok"], json!(true));
        assert!(!missing["warnings"].as_array().unwrap().is_empty());
        assert!(missing["proposals"].as_array().unwrap().is_empty());
    }

    #[test]
    fn llm_status_is_redacted_and_lists_skills() {
        let mut c = catalog();
        let status = dispatch(&mut c, Command::LlmStatus);
        assert_eq!(status["ok"], json!(true));
        let text = status.to_string();
        assert!(!text.contains("sk-"), "no key material in status");
        assert!(status["keys_present"].is_array());
        let list = dispatch(&mut c, Command::SkillRead { name: None });
        assert_eq!(list["ok"], json!(true));
        let names: Vec<&str> = list["skills"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| s.get("name").and_then(Value::as_str))
            .collect();
        assert!(names.contains(&"magpiecraft-video"));
        assert!(names.contains(&"magpiecraft-verify"));
        // Unknown skill is an invalid error, never an empty success.
        let missing = dispatch(
            &mut c,
            Command::SkillRead {
                name: Some("nope".to_string()),
            },
        );
        assert_eq!(missing["ok"], json!(false));
        assert_eq!(missing["error_type"], json!("invalid"));
    }
}
