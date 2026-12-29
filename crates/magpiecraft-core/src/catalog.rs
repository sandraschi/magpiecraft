//! The catalogue engine: the only place that talks to the database, the file
//! system and the external tools together.
//!
//! Everything the CLI, the MCP server and the desktop app can do is a method here,
//! and the command bus in `command.rs` is a thin typed wrapper over these methods.
//!
//! Rules that the code must keep:
//! - scanning never writes into a library;
//! - an unchanged file is not opened again (incremental by size and mtime);
//! - an item that vanished is marked missing, never deleted;
//! - a container this build cannot read reports `not_implemented`, not an empty list.

use crate::config::{load_settings, save_settings, Paths, Settings};
use crate::cover::{cache_file_for, CoverSource};
use crate::error::{MagpieError, MagpieResult};
use crate::images;
use crate::model::*;
use crate::paths::{self, normalize_library_root};
use chrono::{SecondsFormat, Utc};
use magpiecraft_comics::{
    self, display_title, parse_volume_name, zip_comic_info, ComicInfo, PageSet,
};
use magpiecraft_health::{self as health, DupGroup};
use magpiecraft_scan::{self as scan, WalkOptions};
use magpiecraft_store::{ItemRow, LibraryRow, NewItem, Store, Upsert};
use magpiecraft_tools::{self, Player, Toolchain};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Progress of a running scan, sent to the UI about every 25 files.
/// `done` counts classified files so far, `total` the walk size.
#[derive(Debug, Clone)]
pub struct ScanProgress {
    pub library: String,
    pub done: usize,
    pub total: usize,
    pub current: String,
}

fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// How a search should match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchMode {
    /// FTS5 prefix matching only.
    Fts,
    /// Substring matching over title, series and path.
    Substring,
    /// FTS5 first, substring if that finds nothing.
    Auto,
}

impl SearchMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "fts" => Some(SearchMode::Fts),
            "substring" | "like" => Some(SearchMode::Substring),
            "auto" | "" => Some(SearchMode::Auto),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            SearchMode::Fts => "fts",
            SearchMode::Substring => "substring",
            SearchMode::Auto => "auto",
        }
    }
}

/// One open catalogue. Cheap to construct, holds one SQLite connection.
pub struct Catalog {
    paths: Paths,
    settings: Settings,
    store: Store,
    tools: Toolchain,
    /// Player used by `open_item`. Tests point it at a script.
    player_override: Option<Player>,
}

impl Catalog {
    pub fn open(paths: Paths) -> MagpieResult<Self> {
        paths.ensure()?;
        let mut store = Store::open(&paths.db_file())?;
        Self::repair_library_roots(&mut store)?;
        let settings = load_settings(&paths);
        let tools = Toolchain::detect_with(Some(&paths.tools_dir()));
        Ok(Catalog {
            paths,
            settings,
            store,
            tools,
            player_override: None,
        })
    }

    /// Fix Windows drive-relative roots (`E:Media`) left in older catalogues.
    fn repair_library_roots(store: &mut Store) -> MagpieResult<()> {
        let libs = store.libraries()?;
        for lib in libs {
            let normalized = normalize_library_root(&lib.root);
            if normalized != lib.root {
                store.set_library_root(lib.id, &normalized)?;
            }
        }
        Ok(())
    }

    pub fn open_default() -> MagpieResult<Self> {
        Catalog::open(Paths::discover())
    }

    /// In-memory catalogue for tests and `--smoke`. Covers still go to a temp
    /// directory under the given home so nothing is written to a real library.
    pub fn open_in_memory(home: Paths) -> MagpieResult<Self> {
        Ok(Catalog {
            paths: home,
            settings: Settings::default(),
            store: Store::open_in_memory()?,
            tools: Toolchain::detect(),
            player_override: None,
        })
    }

    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn tools(&self) -> &Toolchain {
        &self.tools
    }

    /// Hand an ebook that is not read in-app (MOBI, AZW, etc.) to the OS default handler.
    ///
    /// Comics, photos, video and audio are opened in the desktop app, not here.
    /// Progress for video and audio is stored via `set_position` / the in-app viewers.
    pub fn open_item(&mut self, key: &str) -> MagpieResult<Value> {
        let (lib, row) = self.resolve_item(key)?;
        let kind = MediaKind::parse(&row.media_kind)
            .unwrap_or_else(|| MediaKind::parse(&lib.kind).unwrap_or(MediaKind::Other));
        if kind.is_comicish() {
            return Err(MagpieError::invalid(
                "comics are read in the reader, not handed to a player",
            ));
        }
        if kind == MediaKind::Photo {
            return Err(MagpieError::invalid(
                "photos are viewed in the in-app viewer, not handed to a player",
            ));
        }
        if kind == MediaKind::Video {
            return Err(MagpieError::invalid(
                "video is played in the in-app viewer (ffmpeg), not handed to VLC or mpv",
            ));
        }
        if kind == MediaKind::Audio {
            return Err(MagpieError::invalid(
                "audio is played in the in-app audio bar, not handed to an external player",
            ));
        }
        if !kind.is_handed_off() {
            return Err(MagpieError::invalid(format!(
                "nothing opens a {} item",
                kind.as_str()
            )));
        }
        let path = paths::item_file_path(&lib.root, &row.rel)?;
        // Duration is probed once, then cached on the row.
        let duration = match self.store.item_duration(row.id)? {
            Some(secs) if secs > 0 => Some(secs),
            _ => match magpiecraft_tools::ffprobe(&self.tools, &path) {
                Ok(info) => {
                    let secs = info
                        .duration_seconds
                        .map(|d| d.round() as i64)
                        .filter(|d| *d > 0);
                    if let Some(secs) = secs {
                        self.store.set_item_duration(row.id, secs)?;
                    }
                    secs
                }
                Err(_) => None,
            },
        };
        let position = self
            .store
            .progress_get(&row.key())?
            .and_then(|p| p.position_secs)
            .filter(|p| *p > 0);
        let player = Player::os_default();
        debug_assert_eq!(kind, MediaKind::Ebook);
        // Record the open before launching: if the player takes the process name,
        // the catalogue still knows which film was started and when.
        self.store.progress_set_position(
            &row.key(),
            position.unwrap_or(0),
            duration,
            Some(&row.title),
        )?;
        // An override means a test: record the open but never spawn the OS handler.
        // A detached `cmd /C start` on a temp file the test then deletes pops a
        // Windows "file not found" dialog on every test run.
        if self.player_override.is_none() {
            magpiecraft_tools::launch(
                &player,
                &path,
                position.map(|p| u64::try_from(p).unwrap_or(0)),
            )
            .map_err(MagpieError::Tool)?;
        }
        Ok(json!({
            "ok": true,
            "key": row.key(),
            "title": row.title,
            "kind": kind.as_str(),
            "path": path.display().to_string(),
            "player": player.kind.label(),
            "exe": player.exe.as_ref().map(|p| p.display().to_string()),
            "start_secs": position,
            "duration_secs": duration,
            "note": "MagpieCraft opened this ebook with the OS handler",
        }))
    }

    /// Remember a playback position that was read from somewhere else (a shortcut,
    /// or the player's own watch-later file).
    pub fn set_position(&mut self, key: &str, position_secs: u64) -> MagpieResult<Value> {
        let (_, row) = self.resolve_item(key)?;
        let duration = self.store.item_duration(row.id)?;
        let position = i64::try_from(position_secs).unwrap_or(i64::MAX);
        self.store
            .progress_set_position(&row.key(), position, duration, Some(&row.title))?;
        Ok(json!({
            "key": row.key(),
            "position_secs": position,
            "duration_secs": duration,
        }))
    }

    /// Every applyable change goes through the store; this is for tests and for the
    /// app's status line.
    pub fn set_tools(&mut self, tools: Toolchain) {
        self.tools = tools;
    }

    pub(crate) fn store(&self) -> &Store {
        &self.store
    }

    /// Test hook: with an override set, `open_item` records the open but launches nothing.
    pub fn set_player_override(&mut self, player: Option<Player>) {
        self.player_override = player;
    }

    /// Which player "open with player" will use right now.
    pub fn player(&self) -> Player {
        self.player_override.clone().unwrap_or_else(Player::detect)
    }

    pub(crate) fn store_mut(&mut self) -> &mut Store {
        &mut self.store
    }

    /// One library by name or id, or every library when `library` is `None`.
    pub fn target_libraries(&self, library: Option<&str>) -> MagpieResult<Vec<LibraryRow>> {
        match library {
            Some(key) => Ok(vec![self.library_row(key)?]),
            None => Ok(self.store.libraries()?),
        }
    }

    /// Live items of one library, in path order, capped.
    pub fn store_items_in_library(
        &self,
        library_id: i64,
        limit: usize,
    ) -> MagpieResult<Vec<ItemRow>> {
        Ok(self.store.items_in_library(library_id, limit)?)
    }

    /// Absolute file path behind an item key (the first readable item when
    /// the key is a folder). Used by playback and posters, which never touch
    /// the catalogue beyond resolving the path.
    pub fn item_file(&self, key: &str) -> MagpieResult<PathBuf> {
        let abs = self.item_abs_path(key)?;
        if !abs.is_file() {
            return Err(MagpieError::not_found(format!(
                "{} is not on disk",
                abs.display()
            )));
        }
        Ok(paths::normalize_media_path(&abs))
    }

    /// Resolve an item key to its library row and item row.
    pub fn resolve_item(&self, key: &str) -> MagpieResult<(LibraryRow, ItemRow)> {
        let ik = ItemKey::parse(key)
            .ok_or_else(|| MagpieError::invalid(format!("not an item key: {key}")))?;
        let lib = self.library_row(&ik.library_id.to_string())?;
        let row = self
            .store
            .item_by_rel(lib.id, &ik.rel)?
            .ok_or_else(|| MagpieError::not_found(format!("no item at {key}")))?;
        Ok((lib, row))
    }

    /// Tool paths and cache root for containers that go through an external tool.
    pub fn helpers(&self) -> magpiecraft_comics::Helpers {
        let mut helpers = magpiecraft_comics::Helpers::new(
            self.tools.seven_zip.clone(),
            self.tools.pdfcraft.clone(),
            self.paths.cache_dir(),
        );
        helpers.pdf_dpi = self.settings.pdf_dpi;
        helpers.extract_cap_bytes = self.settings.extract_cache_mb.saturating_mul(1024 * 1024);
        helpers.render_cap_bytes = self.settings.render_cache_mb.saturating_mul(1024 * 1024);
        helpers
    }

    /// Whether this build can read the container *with the tools present right
    /// now*. A CBR without 7-Zip is not readable, and says so.
    pub fn container_readable(&self, container: ContainerKind) -> bool {
        match container {
            ContainerKind::Rar => self.helpers().has_seven_zip(),
            ContainerKind::Pdf => self.helpers().has_pdfcraft(),
            other => other.readable_now(),
        }
    }

    pub fn set_settings(&mut self, settings: Settings) -> MagpieResult<Settings> {
        self.settings = settings.sanitised();
        save_settings(&self.paths, &self.settings)?;
        Ok(self.settings.clone())
    }

    // ------------------------------------------------------------ libraries
    pub fn libraries(&self) -> MagpieResult<Vec<Library>> {
        Ok(self
            .store
            .libraries()?
            .into_iter()
            .map(library_view)
            .collect())
    }

    fn library_row(&self, name_or_id: &str) -> MagpieResult<LibraryRow> {
        let trimmed = name_or_id.trim();
        if trimmed.is_empty() {
            return Err(MagpieError::invalid("library name is empty"));
        }
        if let Ok(id) = trimmed.parse::<i64>() {
            if let Some(row) = self.store.library(id)? {
                return Ok(row);
            }
        }
        self.store
            .library_by_name(trimmed)?
            .ok_or_else(|| MagpieError::not_found(format!("library {trimmed} is not configured")))
    }

    pub fn add_library(
        &mut self,
        name: &str,
        root: &str,
        kind: &str,
        mature: bool,
        rtl_default: Option<bool>,
    ) -> MagpieResult<Library> {
        let name = name.trim();
        if name.is_empty() {
            return Err(MagpieError::invalid("library name is empty"));
        }
        let root_path = PathBuf::from(root.trim());
        if root.trim().is_empty() {
            return Err(MagpieError::invalid("library root is empty"));
        }
        if !root_path.is_dir() {
            return Err(MagpieError::invalid(format!(
                "library root {} is not a directory",
                root_path.display()
            )));
        }
        let media_kind = MediaKind::parse(kind)
            .ok_or_else(|| MagpieError::invalid(format!("unknown library kind {kind}")))?;
        let absolute = if root_path.is_absolute() {
            root_path
        } else {
            let cwd =
                std::env::current_dir().map_err(|e| MagpieError::Io(".".into(), e.to_string()))?;
            cwd.join(root_path)
        };
        let root_text = normalize_library_root(&absolute.display().to_string());
        if self.store.library_by_name(name)?.is_some() {
            return Err(MagpieError::invalid(format!(
                "a library named {name} already exists"
            )));
        }
        let id =
            self.store
                .add_library(name, &root_text, media_kind.as_str(), mature, rtl_default)?;
        let row = self.store.library(id)?.ok_or_else(|| {
            MagpieError::not_found(format!("library {name} vanished after insert"))
        })?;
        Ok(library_view(row))
    }

    pub fn remove_library(&mut self, name_or_id: &str, confirm: bool) -> MagpieResult<Value> {
        if !confirm {
            return Err(MagpieError::ConfirmRequired(format!(
                "removing library {name_or_id} deletes its index (the files are untouched); pass confirm=true"
            )));
        }
        let row = self.library_row(name_or_id)?;
        let items = self.store.count_items_under(row.id, "")?;
        self.store.remove_library(row.id)?;
        Ok(json!({
            "removed": row.name,
            "library_id": row.id,
            "items_dropped_from_index": items,
            "files_deleted": 0,
        }))
    }

    // ---------------------------------------------------------------- scan
    pub fn scan(&mut self, library: Option<&str>, full: bool) -> MagpieResult<ScanReportView> {
        self.scan_with_hook(library, full, &|_| true)
    }

    /// Scan with a progress hook. The hook gets the current library, files
    /// done and total, and the file being probed; returning false cancels
    /// the run with a `cancelled` error so the UI can stop a big first scan.
    pub fn scan_with_hook(
        &mut self,
        library: Option<&str>,
        full: bool,
        hook: &dyn Fn(&ScanProgress) -> bool,
    ) -> MagpieResult<ScanReportView> {
        let rows: Vec<LibraryRow> = match library {
            Some(key) => vec![self.library_row(key)?],
            None => self.store.libraries()?,
        };
        let started = Instant::now();
        let mut report = ScanReportView {
            full,
            libraries: Vec::new(),
            added: 0,
            updated: 0,
            unchanged: 0,
            missing: 0,
            ms: 0,
        };
        for row in rows {
            let entry = self.scan_library_with_hook(&row, full, hook)?;
            report.added += entry.added;
            report.updated += entry.updated;
            report.unchanged += entry.unchanged;
            report.missing += entry.missing;
            report.libraries.push(entry);
        }
        report.ms = started.elapsed().as_millis();
        Ok(report)
    }

    /// Progress-aware scan of one library. `hook` runs about every 25 files;
    /// false stops the run with `cancelled` so a stuck first scan can be cut.
    /// Writes commit every 500 files instead of every row.
    fn scan_library_with_hook(
        &mut self,
        lib: &LibraryRow,
        full: bool,
        hook: &dyn Fn(&ScanProgress) -> bool,
    ) -> MagpieResult<ScanItemReport> {
        let started = Instant::now();
        let root = PathBuf::from(&lib.root);
        let mut entry = ScanItemReport {
            library: lib.name.clone(),
            library_id: lib.id,
            root: lib.root.clone(),
            added: 0,
            updated: 0,
            unchanged: 0,
            missing: 0,
            dirs: 0,
            items: 0,
            ms: 0,
            skipped: false,
            note: None,
        };
        if !root.is_dir() {
            entry.skipped = true;
            entry.note = Some(format!(
                "root is not reachable (an unplugged drive keeps its index): {}",
                lib.root
            ));
            entry.ms = started.elapsed().as_millis();
            return Ok(entry);
        }
        let walk = scan::walk(
            &root,
            &WalkOptions {
                min_pages: self.settings.imgdir_min_pages,
                follow_links: false,
                limit: 0,
            },
        )?;
        self.store.clear_dirs(lib.id)?;
        for dir in &walk.dirs {
            self.store
                .upsert_dir(lib.id, &dir.rel, &dir.parent, &dir.name, dir.volume)?;
        }
        entry.dirs = walk.dirs.len();

        let mut seen: HashSet<String> = HashSet::new();
        let mut added = 0usize;
        let mut updated = 0usize;
        let mut unchanged = 0usize;

        let library_kind = MediaKind::parse(&lib.kind).unwrap_or(MediaKind::Other);
        let comicish = matches!(
            library_kind,
            MediaKind::Comics | MediaKind::Manga | MediaKind::Magazines
        );

        let _ = self.store.begin_batch();
        for file in &walk.files {
            let done = seen.len();
            if done.is_multiple_of(25) {
                let go_on = hook(&ScanProgress {
                    library: lib.name.clone(),
                    done,
                    total: walk.files.len(),
                    current: file.rel.clone(),
                });
                if !go_on {
                    let _ = self.store.commit_batch();
                    return Err(magpiecraft_scan::ScanError::Cancelled.into());
                }
            }
            if done.is_multiple_of(500) && done > 0 {
                let _ = self.store.commit_batch();
                let _ = self.store.begin_batch();
            }
            let (container, item_kind) = match classify_item(&file.name, library_kind) {
                Some(pair) => pair,
                None => continue,
            };
            let existing = self.store.item_by_rel(lib.id, &file.rel)?;
            let page_container = !matches!(container, ContainerKind::File);
            let needs_open = page_container
                && (full
                    || match &existing {
                        None => true,
                        Some(row) => {
                            row.size != i64::try_from(file.size).unwrap_or(i64::MAX)
                                || row.mtime != file.mtime
                                || row.page_count.is_none()
                        }
                    });
            let (page_count, comic) = if needs_open {
                self.probe_container(&container, item_kind, &root.join(rel_to_path(&file.rel)))
            } else {
                (existing.as_ref().and_then(|r| r.page_count), None)
            };
            let new_item = {
                let mut item =
                    build_file_item(lib, file, container, item_kind, page_count, comic.as_ref());
                // When the file was not reopened, ComicInfo is not in hand, so keep
                // what the first scan learned instead of downgrading it. A row that
                // has ComicInfo is certain by definition.
                if !needs_open {
                    if let Some(row) = existing.as_ref() {
                        if row.comic_info {
                            item.confidence = 1.0;
                            item.needs_review = false;
                            item.volume = row.volume.clone().or(item.volume);
                        }
                    }
                }
                item
            };
            let (_, state) = self.store.upsert_item(&new_item).inspect_err(|_| {
                let _ = self.store.commit_batch();
            })?;
            match state {
                Upsert::Added => added += 1,
                Upsert::Updated => updated += 1,
                Upsert::Unchanged => unchanged += 1,
            }
            seen.insert(file.rel.clone());
        }
        let _ = self.store.commit_batch();

        for dir in walk.dirs.iter().filter(|d| d.volume && comicish) {
            let parsed = parse_volume_name(&dir.name);
            let series_title = series_title_for(&dir.parent, &dir.name, None, &parsed);
            let new_item = NewItem {
                library_id: lib.id,
                rel: dir.rel.clone(),
                parent: dir.parent.clone(),
                name: dir.name.clone(),
                title: dir.name.clone(),
                container: ContainerKind::ImageFolder.as_str().to_string(),
                size: 0,
                mtime: 0,
                page_count: Some(i64::try_from(dir.images).unwrap_or(i64::MAX)),
                series_rel: Some(series_rel(&dir.parent, &series_title)),
                series_title: Some(series_title),
                volume: parsed.volume.clone(),
                rtl: None,
                comic_info: false,
                confidence: f64::from(parsed.confidence.clamp(0.0, 1.0)),
                needs_review: parsed.needs_review,
                media_kind: library_kind.as_str().to_string(),
            };
            let (_, state) = self.store.upsert_item(&new_item)?;
            match state {
                Upsert::Added => added += 1,
                Upsert::Updated => updated += 1,
                Upsert::Unchanged => unchanged += 1,
            }
            seen.insert(dir.rel.clone());
        }

        entry.missing = self.store.mark_missing_except(lib.id, &seen)?;
        entry.added = added;
        entry.updated = updated;
        entry.unchanged = unchanged;
        entry.items = added + updated + unchanged;
        entry.ms = started.elapsed().as_millis();
        let _ = self.store.record_scan(&magpiecraft_store::ScanRecord {
            id: 0,
            library_id: Some(lib.id),
            started_at: now(),
            finished_at: Some(now()),
            added,
            updated,
            missing: entry.missing,
            total: entry.items,
            ms: usize::try_from(entry.ms).unwrap_or(usize::MAX),
            full,
        });
        Ok(entry)
    }

    /// Page count and ComicInfo for a container, without failing the scan when the
    /// file is broken: a corrupt archive is still indexed so the user can see it.
    fn probe_container(
        &self,
        container: &ContainerKind,
        kind: MediaKind,
        path: &Path,
    ) -> (Option<i64>, Option<ComicInfo>) {
        let helpers = self.helpers();
        let to_count = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
        let comicish = matches!(
            kind,
            MediaKind::Comics | MediaKind::Manga | MediaKind::Magazines
        );
        match container {
            ContainerKind::Zip if comicish => {
                let pages = PageSet::open(path, ContainerKind::Zip, &helpers)
                    .ok()
                    .map(|s| to_count(s.len()));
                let comic = zip_comic_info(path).ok().flatten();
                (pages, comic)
            }
            ContainerKind::Rar if comicish => {
                // An index read through 7-Zip, no extraction. Costs about 150 ms per
                // archive, once, when the item is new.
                let pages = magpiecraft_comics::rar::list(path, &helpers)
                    .ok()
                    .map(|p| to_count(p.len()));
                (pages, None)
            }
            // A book PDF does not need a page count: the book reader is not here.
            ContainerKind::Pdf if comicish => {
                let pages = magpiecraft_comics::pdf::count(path, &helpers)
                    .ok()
                    .map(to_count);
                (pages, None)
            }
            _ => (None, None),
        }
    }

    // -------------------------------------------------------------- browse
    pub fn browse(&self, key: Option<&str>) -> MagpieResult<BrowseView> {
        self.browse_inner(key, true)
    }

    /// Left-tree listing: one query for child dirs plus items at this level only.
    /// Skips per-subfolder cover and volume counts so huge folders do not freeze the UI.
    pub fn browse_sidebar(&self, key: Option<&str>) -> MagpieResult<BrowseView> {
        self.browse_inner(key, false)
    }

    fn browse_inner(
        &self,
        key: Option<&str>,
        enrich_child_folders: bool,
    ) -> MagpieResult<BrowseView> {
        let mature_visible = self.settings.mature_visible;
        match key {
            None => {
                let libs = self.store.libraries()?;
                let mut folders = Vec::new();
                for lib in libs.iter().filter(|l| mature_visible || !l.mature) {
                    let (items, cover) = if enrich_child_folders {
                        (
                            self.store.count_items_under(lib.id, "")?,
                            self.store.first_item_under(lib.id, "")?.map(|i| i.key()),
                        )
                    } else {
                        (self.store.count_items_under(lib.id, "")?, None)
                    };
                    folders.push(FolderView {
                        key: ItemKey::root(lib.id).as_string(),
                        library_id: lib.id,
                        rel: String::new(),
                        name: lib.name.clone(),
                        cover_key: cover,
                        items,
                    });
                }
                Ok(BrowseView {
                    kind: None,
                    library: None,
                    mature: mature_visible,
                    crumbs: vec![Crumb {
                        key: None,
                        name: "Libraries".to_string(),
                    }],
                    total_folders: folders.len(),
                    total_items: 0,
                    folders,
                    items: Vec::new(),
                })
            }
            Some(raw) => {
                let key = ItemKey::parse(raw)
                    .ok_or_else(|| MagpieError::invalid(format!("not an item key: {raw}")))?;
                let lib = self.library_row(&key.library_id.to_string())?;
                if lib.mature && !mature_visible {
                    return Err(MagpieError::not_found(
                        "this library is flagged mature; enable mature content in Settings to browse it",
                    ));
                }
                let mut crumbs = vec![
                    Crumb {
                        key: None,
                        name: "Libraries".to_string(),
                    },
                    Crumb {
                        key: Some(ItemKey::root(lib.id).as_string()),
                        name: lib.name.clone(),
                    },
                ];
                let mut acc = String::new();
                for part in key.rel.split('/').filter(|p| !p.is_empty()) {
                    acc = if acc.is_empty() {
                        part.to_string()
                    } else {
                        format!("{acc}/{part}")
                    };
                    crumbs.push(Crumb {
                        key: Some(ItemKey::new(lib.id, &acc).as_string()),
                        name: part.to_string(),
                    });
                }
                let dir_rows = self.store.dirs_under(lib.id, &key.rel)?;
                let child_counts = if enrich_child_folders {
                    std::collections::HashMap::new()
                } else {
                    self.store.count_items_under_children(lib.id, &key.rel)?
                };
                let mut folders = Vec::with_capacity(dir_rows.len());
                for dir in &dir_rows {
                    let (cover_key, items) = if enrich_child_folders {
                        (
                            self.store
                                .first_item_under(lib.id, &dir.rel)?
                                .map(|i| i.key()),
                            self.store.count_items_under(lib.id, &dir.rel)?,
                        )
                    } else {
                        (None, child_counts.get(&dir.rel).copied().unwrap_or(0))
                    };
                    folders.push(FolderView {
                        key: ItemKey::new(lib.id, &dir.rel).as_string(),
                        library_id: lib.id,
                        rel: dir.rel.clone(),
                        name: dir.name.clone(),
                        cover_key,
                        items,
                    });
                }
                let item_rows = self.store.items_under(lib.id, &key.rel)?;
                let items = item_rows
                    .iter()
                    .map(|row| self.item_view(&lib, row))
                    .collect::<Vec<_>>();
                Ok(BrowseView {
                    kind: MediaKind::parse(&lib.kind),
                    library: Some(lib.name.clone()),
                    mature: lib.mature,
                    crumbs,
                    total_folders: folders.len(),
                    total_items: items.len(),
                    folders,
                    items,
                })
            }
        }
    }

    // -------------------------------------------------------------- search
    pub fn search(&self, query: &str, limit: usize, mode: SearchMode) -> MagpieResult<SearchView> {
        let query = query.trim().to_string();
        let limit = if limit == 0 {
            self.settings.search_limit
        } else {
            limit
        };
        let mut used = mode;
        let mut rows: Vec<ItemRow> = Vec::new();
        if !query.is_empty() {
            if mode != SearchMode::Substring {
                rows = self.store.search_fts(&query, limit)?;
            }
            if rows.is_empty() && mode != SearchMode::Fts {
                rows = self.store.search_like(&query, limit)?;
                used = SearchMode::Substring;
            } else if mode == SearchMode::Auto {
                used = SearchMode::Fts;
            }
        }
        let libs = self.store.libraries()?;
        let hits = rows
            .iter()
            .map(|row| self.search_hit_from_row(row, &libs))
            .collect::<Vec<_>>();
        Ok(SearchView {
            count: hits.len(),
            truncated: hits.len() >= limit,
            mode: used.as_str().to_string(),
            query,
            hits,
        })
    }

    /// Cross-library item list for a dashboard media pillar (browse grid).
    pub fn browse_pillar(&self, pillar: crate::model::MediaPillar) -> MagpieResult<SearchView> {
        use crate::model::MediaPillar;
        let limit = self.settings.search_limit;
        let rows = self.store.items_of_media_kinds(pillar.kinds(), limit)?;
        let libs = self.store.libraries()?;
        let hits = rows
            .iter()
            .map(|row| self.search_hit_from_row(row, &libs))
            .collect::<Vec<_>>();
        let label = match pillar {
            MediaPillar::Video => "Video",
            MediaPillar::Audio => "Audio",
            MediaPillar::Picture => "Pictures",
            MediaPillar::Text => "Text",
        };
        Ok(SearchView {
            count: hits.len(),
            truncated: hits.len() >= limit,
            mode: "pillar".to_string(),
            query: format!("All {label}"),
            hits,
        })
    }

    // ---------------------------------------------------------------- item
    pub fn item(&self, key: &str) -> MagpieResult<ItemView> {
        let ik = ItemKey::parse(key)
            .ok_or_else(|| MagpieError::invalid(format!("not an item key: {key}")))?;
        let lib = self.library_row(&ik.library_id.to_string())?;
        let row = self
            .store
            .item_by_rel(lib.id, &ik.rel)?
            .ok_or_else(|| MagpieError::not_found(format!("no item at {key}")))?;
        Ok(self.item_view(&lib, &row))
    }

    fn item_view(&self, lib: &LibraryRow, row: &ItemRow) -> ItemView {
        let container = ContainerKind::parse(&row.container).unwrap_or(ContainerKind::File);
        let kind = MediaKind::parse(&row.media_kind)
            .unwrap_or_else(|| MediaKind::parse(&lib.kind).unwrap_or(MediaKind::Other));
        let on_disk = paths::library_path(&lib.root, &row.rel).is_file();
        let readable = if kind.is_handed_off() {
            on_disk
        } else {
            self.container_readable(container)
        };
        ItemView {
            key: row.key(),
            library_id: row.library_id,
            library: lib.name.clone(),
            rel: row.rel.clone(),
            parent: row.parent.clone(),
            name: row.name.clone(),
            title: row.title.clone(),
            kind,
            container,
            readable,
            size: row.size,
            mtime: row.mtime,
            page_count: row.page_count,
            series: row.series_title.clone(),
            series_id: row.series_id,
            volume: row.volume.clone(),
            classical: if kind == MediaKind::Audio {
                let info = crate::classical::parse_classical_filename(&row.name, &row.parent);
                if info.is_empty() {
                    None
                } else {
                    Some(info)
                }
            } else {
                None
            },
            rtl: effective_rtl(lib, row),
            page_offset: row.page_offset,
            confidence: row.confidence,
            needs_review: row.needs_review,
            comic_info: row.comic_info,
            progress: self.progress_view(&row.key()),
        }
    }

    fn search_hit_from_row(&self, row: &ItemRow, libs: &[LibraryRow]) -> SearchHit {
        let lib = libs.iter().find(|l| l.id == row.library_id);
        let library = lib.map(|l| l.name.clone()).unwrap_or_default();
        let kind = MediaKind::parse(&row.media_kind).unwrap_or_else(|| {
            lib.and_then(|l| MediaKind::parse(&l.kind))
                .unwrap_or(MediaKind::Other)
        });
        SearchHit {
            key: row.key(),
            title: row.title.clone(),
            library,
            where_: row.parent.clone(),
            container: ContainerKind::parse(&row.container).unwrap_or(ContainerKind::File),
            page_count: row.page_count,
            kind,
        }
    }

    // --------------------------------------------------------------- pages
    pub fn pages(&self, key: &str) -> MagpieResult<PageSetInfo> {
        let ik = ItemKey::parse(key)
            .ok_or_else(|| MagpieError::invalid(format!("not an item key: {key}")))?;
        let lib = self.library_row(&ik.library_id.to_string())?;
        let row = self
            .store
            .item_by_rel(lib.id, &ik.rel)?
            .ok_or_else(|| MagpieError::not_found(format!("no item at {key}")))?;
        let container = ContainerKind::parse(&row.container).unwrap_or(ContainerKind::File);
        let path = library_path(&lib, &row.rel);
        let (readable, count, preview, reason) =
            match PageSet::open(&path, container, &self.helpers()) {
                Ok(set) => {
                    let preview: Vec<String> =
                        set.pages().iter().take(3).cloned().collect::<Vec<_>>();
                    (true, set.len(), preview, None)
                }
                Err(e) => (
                    false,
                    usize::try_from(row.page_count.unwrap_or(0)).unwrap_or(0),
                    Vec::new(),
                    Some(if matches!(container, ContainerKind::File) {
                        no_pages_reason(MediaKind::parse(&row.media_kind).unwrap_or_else(|| {
                            MediaKind::parse(&lib.kind).unwrap_or(MediaKind::Other)
                        }))
                        .to_string()
                    } else {
                        e.to_string()
                    }),
                ),
            };
        let back = ItemKey::new(lib.id, &row.parent).as_string();
        Ok(PageSetInfo {
            key: row.key(),
            title: row.title.clone(),
            container,
            readable,
            reason,
            count,
            rtl: effective_rtl(&lib, &row),
            page_offset: row.page_offset,
            fit: "width".to_string(),
            preview,
            progress: self.progress_view(&row.key()),
            back_key: back,
        })
    }

    /// Open a page set for the desktop reader. Decoding happens in the app.
    pub fn page_set(&self, key: &str) -> MagpieResult<PageSet> {
        let ik = ItemKey::parse(key)
            .ok_or_else(|| MagpieError::invalid(format!("not an item key: {key}")))?;
        let lib = self.library_row(&ik.library_id.to_string())?;
        let row = self
            .store
            .item_by_rel(lib.id, &ik.rel)?
            .ok_or_else(|| MagpieError::not_found(format!("no item at {key}")))?;
        let container = ContainerKind::parse(&row.container).unwrap_or(ContainerKind::File);
        Ok(PageSet::open(
            &library_path(&lib, &row.rel),
            container,
            &self.helpers(),
        )?)
    }

    /// Resolve the cover for an item or folder without touching the image.
    pub fn cover_source(&self, key: &str) -> MagpieResult<CoverSource> {
        let ik = ItemKey::parse(key)
            .ok_or_else(|| MagpieError::invalid(format!("not an item key: {key}")))?;
        let lib = self.library_row(&ik.library_id.to_string())?;
        let row = match self.store.item_by_rel(lib.id, &ik.rel)? {
            Some(row) => row,
            None => self
                .store
                .first_item_under(lib.id, &ik.rel)?
                .ok_or_else(|| MagpieError::not_found(format!("no readable item at {key}")))?,
        };
        let container = ContainerKind::parse(&row.container).unwrap_or(ContainerKind::File);
        Ok(CoverSource {
            cache_file: cache_file_for(&self.paths.covers_dir(), &row.key()),
            item_path: library_path(&lib, &row.rel),
            container,
            helpers: self.helpers(),
        })
    }

    /// Render a cover now (CLI, MCP, tests). The app uses `cover_source` plus a
    /// worker thread instead.
    pub fn cover_path(&self, key: &str) -> MagpieResult<PathBuf> {
        let source = self.cover_source(key)?;
        crate::cover::render_cover(
            &source,
            self.settings.cover_width,
            self.settings.cover_height,
            self.settings.cover_quality,
        )
    }

    /// Plex installation for poster harvest, or `None` when Plex is absent.
    /// Auto-detected under `%LOCALAPPDATA%`, overridable with
    /// `MAGPIECRAFT_PLEX_HOME`.
    pub fn plex_home(&self) -> Option<PathBuf> {
        magpiecraft_tools::plex::plex_home().filter(|h| h.is_dir())
    }

    /// Absolute file path behind an item key (the first readable item when
    /// the key is a folder).
    pub(crate) fn item_abs_path(&self, key: &str) -> MagpieResult<PathBuf> {
        let ik = ItemKey::parse(key)
            .ok_or_else(|| MagpieError::invalid(format!("not an item key: {key}")))?;
        let lib = self.library_row(&ik.library_id.to_string())?;
        let row = match self.store.item_by_rel(lib.id, &ik.rel)? {
            Some(row) => row,
            None => self
                .store
                .first_item_under(lib.id, &ik.rel)?
                .ok_or_else(|| MagpieError::not_found(format!("no readable item at {key}")))?,
        };
        Ok(library_path(&lib, &row.rel))
    }

    /// Where the cached poster for an item key lives (same hash as covers).
    pub fn poster_cache_for(&self, key: &str) -> PathBuf {
        cache_file_for(&self.paths.covers_dir(), key)
    }

    /// Fast poster source for one item: Plex bundle art or a sidecar next to
    /// the file. No subprocesses, no writes; the worker and the sweep build
    /// on this before falling back to extraction.
    pub fn poster_source_for(
        &self,
        plex: &magpiecraft_tools::plex::PlexIndex,
        key: &str,
    ) -> MagpieResult<Option<PathBuf>> {
        let abs = self.item_abs_path(key)?;
        if let Some(found) = plex.poster_for_file(&abs) {
            return Ok(Some(found));
        }
        Ok(magpiecraft_tools::plex::sidecar_for(&abs))
    }

    fn sidecar_source_tag(path: &Path) -> &'static str {
        path.file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.to_ascii_lowercase())
            .map(|n| {
                if n.starts_with("cover.") {
                    "calibre"
                } else {
                    "sidecar"
                }
            })
            .unwrap_or("sidecar")
    }

    fn store_poster_jpeg(&self, key: &str, source: &str, bytes: &[u8]) -> MagpieResult<()> {
        let cache = self.poster_cache_for(key);
        crate::cover::render_poster(
            &cache,
            bytes,
            self.settings.cover_width,
            self.settings.cover_height,
            self.settings.cover_quality,
        )?;
        crate::cover::write_poster_source(&self.paths.covers_dir(), key, source)?;
        Ok(())
    }

    fn read_sidecar_bytes(abs: &Path) -> MagpieResult<Option<(&'static str, Vec<u8>)>> {
        if let Some(path) = magpiecraft_tools::calibre::cover_for(abs) {
            let bytes = std::fs::read(&path).map_err(|e| MagpieError::io(&path, e))?;
            return Ok(Some(("calibre", bytes)));
        }
        if let Some(path) = magpiecraft_tools::plex::sidecar_for(abs) {
            let tag = Self::sidecar_source_tag(&path);
            let bytes = std::fs::read(&path).map_err(|e| MagpieError::io(&path, e))?;
            return Ok(Some((tag, bytes)));
        }
        Ok(None)
    }

    /// Fast poster layers only: cached file, own image content, Calibre cover,
    /// sidecar. No Plex database, no bundle walk, no ffmpeg.
    pub fn import_poster_fast(&self, key: &str) -> MagpieResult<bool> {
        let cache = self.poster_cache_for(key);
        if cache.is_file() {
            return Ok(true);
        }
        let abs = self.item_abs_path(key)?;
        let found = if let Some(bytes) = Self::self_thumbnail(&abs)? {
            Some(("content", bytes))
        } else if let Some((tag, bytes)) = Self::read_sidecar_bytes(&abs)? {
            Some((tag, bytes))
        } else {
            None
        };
        let Some((source, bytes)) = found else {
            return Ok(false);
        };
        self.store_poster_jpeg(key, source, &bytes)?;
        Ok(cache.is_file())
    }

    /// Import the best available poster for one item into the cover cache.
    pub fn import_poster(
        &self,
        plex: &magpiecraft_tools::plex::PlexIndex,
        key: &str,
    ) -> MagpieResult<Value> {
        let item = self.item(key)?;
        let abs = self.item_abs_path(key)?;
        let cache = self.poster_cache_for(key);
        if cache.is_file() {
            return Ok(json!({ "ok": true, "key": key, "cached": true, "source": "cache" }));
        }
        let (source, bytes) = if let Some(bytes) = Self::self_thumbnail(&abs)? {
            ("content", bytes)
        } else if let Some(path) = plex.poster_for_file(&abs) {
            let bytes = std::fs::read(&path).map_err(|e| MagpieError::io(&path, e))?;
            ("plex", bytes)
        } else if let Some((tag, bytes)) = Self::read_sidecar_bytes(&abs)? {
            (tag, bytes)
        } else if item.kind == MediaKind::Ebook {
            return Err(MagpieError::not_found(format!(
                "no Calibre cover for {key}"
            )));
        } else if let Some(bytes) = plex.preview_for_file(&abs) {
            ("plex_preview", bytes)
        } else {
            let frame = cache.with_extension("frame.jpg");
            magpiecraft_tools::video_frame(&self.tools, &abs, &frame, 90)?;
            let bytes = std::fs::read(&frame).map_err(|e| MagpieError::io(&frame, e))?;
            let _ = std::fs::remove_file(&frame);
            ("ffmpeg", bytes)
        };
        let size = bytes.len();
        self.store_poster_jpeg(key, source, &bytes)?;
        Ok(json!({ "ok": true, "key": key, "cached": false, "source": source, "bytes": size }))
    }

    /// Thumbnail straight from the file itself, for photos and paintings: the
    /// content is its own cover. Only plain image files under 100 MiB are even
    /// tried, so a film is never slurped into memory to discover it is not one.
    fn self_thumbnail(abs: &Path) -> MagpieResult<Option<Vec<u8>>> {
        let is_image = abs
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| {
                magpiecraft_scan::IMAGE_EXTENSIONS
                    .iter()
                    .any(|x| x.eq_ignore_ascii_case(e))
            })
            .unwrap_or(false);
        if !is_image {
            return Ok(None);
        }
        let size = std::fs::metadata(abs).map(|m| m.len()).unwrap_or(u64::MAX);
        if size > 100 * 1024 * 1024 {
            return Ok(None);
        }
        let bytes = std::fs::read(abs).map_err(|e| MagpieError::io(abs, e))?;
        Ok(Some(bytes))
    }

    /// Poster coverage for items that use imported art (not comic page covers).
    pub fn poster_stats(&self) -> MagpieResult<PosterStatsView> {
        use std::collections::HashMap;
        let mut eligible = 0usize;
        let mut cached = 0usize;
        let mut by_source: HashMap<String, usize> = HashMap::new();
        let covers = self.paths.covers_dir();
        for lib in self.store.libraries()? {
            for item in self.store.items_in_library(lib.id, usize::MAX)? {
                if item.missing || !Self::poster_eligible_media_kind(&item.media_kind) {
                    continue;
                }
                eligible += 1;
                let key = item.key();
                if !self.poster_cache_for(&key).is_file() {
                    continue;
                }
                cached += 1;
                let tag = crate::cover::read_poster_source(&covers, &key)
                    .unwrap_or_else(|| "unknown".to_string());
                *by_source.entry(tag).or_insert(0) += 1;
            }
        }
        let mut pairs: Vec<(String, usize)> = by_source.into_iter().collect();
        pairs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        Ok(PosterStatsView {
            eligible,
            cached,
            uncached: eligible.saturating_sub(cached),
            by_source: pairs,
        })
    }

    fn poster_eligible_media_kind(kind: &str) -> bool {
        matches!(kind, "video" | "audio" | "photo" | "ebook")
    }

    /// Inspector metadata from the persisted enrichment store (run Harvest on the dashboard).
    pub fn item_external_metadata(&self, key: &str) -> Vec<(String, String)> {
        let mut rows = self.item_enrichment_rows(key).unwrap_or_default();
        if let Some(src) = crate::cover::read_poster_source(&self.paths.covers_dir(), key) {
            rows.push(("Poster source".to_string(), src));
        }
        if rows.is_empty() {
            rows.push((
                "Metadata".to_string(),
                "Not harvested yet. Use Harvest from Plex, Jellyfin or Calibre on the dashboard."
                    .to_string(),
            ));
        }
        rows
    }

    /// Write a tab-separated file list for the current browse folder.
    pub fn export_browse_tsv(
        &self,
        key: Option<&str>,
        include_folders: bool,
    ) -> MagpieResult<PathBuf> {
        let view = self.browse(key)?;
        let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
        let name = format!("browse-export-{stamp}.tsv");
        let path = self.paths.manifests_dir().join(name);
        let manifests = self.paths.manifests_dir();
        std::fs::create_dir_all(&manifests).map_err(|e| MagpieError::io(&manifests, e))?;
        let mut lines = vec!["kind\tkey\ttitle\trel\tsize_bytes".to_string()];
        if include_folders {
            for folder in &view.folders {
                lines.push(format!(
                    "folder\t{}\t{}\t{}\t0",
                    folder.key,
                    folder.name,
                    folder.key.split_once('|').map(|(_, r)| r).unwrap_or("")
                ));
            }
        }
        for item in &view.items {
            lines.push(format!(
                "item\t{}\t{}\t{}\t{}",
                item.key, item.title, item.rel, item.size
            ));
        }
        let body = lines.join("\n");
        std::fs::write(&path, body).map_err(|e| MagpieError::io(&path, e))?;
        Ok(path)
    }

    /// Import posters for video, audio, photo and ebook items missing a cached
    /// cover. `limit` of 0 means every matching item; otherwise the first
    /// `limit` in path order.
    pub fn poster_sweep(&mut self, library: Option<&str>, limit: usize) -> MagpieResult<Value> {
        let rows: Vec<LibraryRow> = match library {
            Some(key) => vec![self.library_row(key)?],
            None => self.store.libraries()?,
        };
        let home = self.plex_home();
        let plex = home
            .as_ref()
            .map(|h| magpiecraft_tools::plex::PlexIndex::open(h));
        let mut imported = 0usize;
        let mut skipped_cached = 0usize;
        let mut failed = 0usize;
        let mut failures: Vec<String> = Vec::new();
        let cap = if limit == 0 { usize::MAX } else { limit };
        'libs: for row in rows {
            let items = self.store.items_in_library(row.id, usize::MAX)?;
            for item in items
                .iter()
                .filter(|i| Self::poster_eligible_media_kind(&i.media_kind))
            {
                if imported + skipped_cached + failed >= cap {
                    break 'libs;
                }
                let key = item.key();
                if self.poster_cache_for(&key).is_file() {
                    skipped_cached += 1;
                    continue;
                }
                // Without Plex there is no bundle or preview layer, but a
                // sidecar or an ffmpeg frame may still exist.
                let outcome = match plex.as_ref() {
                    Some(index) => self.import_poster(index, &key),
                    None => self.import_poster_without_plex(&key),
                };
                match outcome {
                    Ok(_) => imported += 1,
                    Err(e) => {
                        failed += 1;
                        if failures.len() < 10 {
                            failures.push(format!("{key}: {e}"));
                        }
                    }
                }
            }
        }
        Ok(json!({
            "ok": true,
            "imported": imported,
            "skipped_cached": skipped_cached,
            "failed": failed,
            "failures": failures,
        }))
    }

    /// Poster import when Plex is absent: the file itself for photos, then
    /// sidecar, then ffmpeg frame. Built on an empty index so no Plex
    /// database is ever opened.
    pub fn import_poster_without_plex(&self, key: &str) -> MagpieResult<Value> {
        let item = self.item(key)?;
        let abs = self.item_abs_path(key)?;
        let cache = self.poster_cache_for(key);
        if cache.is_file() {
            return Ok(json!({ "ok": true, "key": key, "cached": true, "source": "cache" }));
        }
        let (source, bytes) = if let Some(bytes) = Self::self_thumbnail(&abs)? {
            ("content", bytes)
        } else if let Some((tag, bytes)) = Self::read_sidecar_bytes(&abs)? {
            (tag, bytes)
        } else if item.kind == MediaKind::Ebook {
            return Err(MagpieError::not_found(format!(
                "no Calibre cover for {key}"
            )));
        } else {
            let frame = cache.with_extension("frame.jpg");
            magpiecraft_tools::video_frame(&self.tools, &abs, &frame, 90)?;
            let bytes = std::fs::read(&frame).map_err(|e| MagpieError::io(&frame, e))?;
            let _ = std::fs::remove_file(&frame);
            ("ffmpeg", bytes)
        };
        let size = bytes.len();
        self.store_poster_jpeg(key, source, &bytes)?;
        Ok(json!({ "ok": true, "key": key, "cached": false, "source": source, "bytes": size }))
    }

    /// Decode one page to RGBA at a bound, for callers that do not have a GPU.
    pub fn page_image(
        &self,
        key: &str,
        page: usize,
        max_w: u32,
        max_h: u32,
    ) -> MagpieResult<image::RgbaImage> {
        let set = self.page_set(key)?;
        let bytes = set.read(page)?;
        images::decode_fitted(&bytes, max_w, max_h)
    }

    /// Write one page to a file. The bytes are copied, never re-encoded, so an
    /// exported page is exactly the page in the archive.
    pub fn export_page(&self, key: &str, page: usize, out: &str) -> MagpieResult<Value> {
        if out.trim().is_empty() {
            return Err(MagpieError::invalid("output path is empty"));
        }
        let set = self.page_set(key)?;
        let bytes = set.read(page)?;
        let page_name = set.name(page).unwrap_or("").to_string();
        let target = PathBuf::from(out);
        if let Some(dir) = target.parent() {
            if !dir.as_os_str().is_empty() {
                std::fs::create_dir_all(dir).map_err(|e| MagpieError::io(dir, e))?;
            }
        }
        std::fs::write(&target, &bytes).map_err(|e| MagpieError::io(&target, e))?;
        Ok(json!({
            "ok": true,
            "key": key,
            "page": page,
            "page_name": page_name,
            "out": target.display().to_string(),
            "bytes": bytes.len(),
        }))
    }

    // --------------------------------------------------------------- review
    /// The review queue: items whose filename parse was uncertain. Nothing here was
    /// guessed silently; each one says what it thinks and how sure it is.
    pub fn review(&self, library: Option<&str>, limit: usize) -> MagpieResult<Value> {
        let library_id = match library {
            Some(key) => Some(self.library_row(key)?.id),
            None => None,
        };
        let limit = if limit == 0 { 200 } else { limit };
        let rows = self.store.review_items(library_id, limit)?;
        let libs = self.store.libraries()?;
        let entries: Vec<Value> = rows
            .iter()
            .map(|row| {
                let library = libs
                    .iter()
                    .find(|l| l.id == row.library_id)
                    .map(|l| l.name.clone())
                    .unwrap_or_default();
                json!({
                    "key": row.key(),
                    "title": row.title,
                    "rel": row.rel,
                    "library": library,
                    "series": row.series_title,
                    "volume": row.volume,
                    "confidence": row.confidence,
                    "container": row.container,
                })
            })
            .collect();
        Ok(json!({
            "count": entries.len(),
            "total_in_queue": self.store.review_count().unwrap_or(0),
            "entries": entries,
            "note": "rename the file yourself, or add ComicInfo.xml; the next scan clears the entry",
        }))
    }

    // ------------------------------------------------------------ progress
    pub fn progress_get(&self, key: &str) -> MagpieResult<Option<ProgressView>> {
        Ok(self.progress_view(key))
    }

    fn progress_view(&self, key: &str) -> Option<ProgressView> {
        self.store.progress_get(key).ok().flatten().map(|p| {
            let percent = match (p.position_secs, p.duration_secs) {
                (Some(position), Some(duration)) if duration > 0 => {
                    (position as f32 / duration as f32).clamp(0.0, 1.0) * 100.0
                }
                _ if p.total > 0 => (p.page as f32 / p.total as f32).clamp(0.0, 1.0) * 100.0,
                _ => 0.0,
            };
            ProgressView {
                page: p.page,
                total: p.total,
                position_secs: p.position_secs,
                duration_secs: p.duration_secs,
                finished: p.finished,
                percent,
                updated_at: p.updated_at,
            }
        })
    }

    pub fn progress_set(
        &mut self,
        key: &str,
        page: usize,
        total: Option<usize>,
        finished: bool,
    ) -> MagpieResult<ProgressView> {
        let ik = ItemKey::parse(key)
            .ok_or_else(|| MagpieError::invalid(format!("not an item key: {key}")))?;
        let lib = self.library_row(&ik.library_id.to_string())?;
        let row = self
            .store
            .item_by_rel(lib.id, &ik.rel)?
            .ok_or_else(|| MagpieError::not_found(format!("no item at {key}")))?;
        let total = total
            .map(|t| i64::try_from(t).unwrap_or(i64::MAX))
            .or(row.page_count)
            .unwrap_or(0);
        let page = i64::try_from(page).unwrap_or(i64::MAX);
        self.store
            .progress_set(&row.key(), page, total, finished, Some(&row.title))?;
        self.progress_view(&row.key())
            .ok_or_else(|| MagpieError::invalid("progress could not be read back"))
    }

    pub fn set_page_offset(&mut self, key: &str, offset: i32) -> MagpieResult<Value> {
        let ik = ItemKey::parse(key)
            .ok_or_else(|| MagpieError::invalid(format!("not an item key: {key}")))?;
        let lib = self.library_row(&ik.library_id.to_string())?;
        let row = self
            .store
            .item_by_rel(lib.id, &ik.rel)?
            .ok_or_else(|| MagpieError::not_found(format!("no item at {key}")))?;
        let offset = offset.clamp(-500, 500);
        self.store.set_page_offset(row.id, offset)?;
        Ok(json!({ "key": row.key(), "page_offset": offset }))
    }

    pub fn set_item_rtl(&mut self, key: &str, rtl: Option<bool>) -> MagpieResult<Value> {
        let ik = ItemKey::parse(key)
            .ok_or_else(|| MagpieError::invalid(format!("not an item key: {key}")))?;
        let lib = self.library_row(&ik.library_id.to_string())?;
        let row = self
            .store
            .item_by_rel(lib.id, &ik.rel)?
            .ok_or_else(|| MagpieError::not_found(format!("no item at {key}")))?;
        self.store.set_rtl(row.id, rtl)?;
        Ok(json!({ "key": row.key(), "rtl": rtl }))
    }

    pub fn continue_reading(&self, limit: usize) -> MagpieResult<Value> {
        let rows = self
            .store
            .continue_reading(if limit == 0 { 12 } else { limit })?;
        let entries: Vec<Value> = rows
            .iter()
            .map(|p| {
                let title = p.title.clone().unwrap_or_default();
                // The kind comes from the item the progress key points at; a film
                // and a comic both live in this table.
                let kind = kind_for_key(&p.key, &self.store);
                let percent = match (p.position_secs, p.duration_secs) {
                    (Some(position), Some(duration)) if duration > 0 => {
                        (position as f32 / duration as f32 * 100.0).clamp(0.0, 100.0)
                    }
                    _ if p.total > 0 => (p.page as f32 / p.total as f32 * 100.0).clamp(0.0, 100.0),
                    _ => 0.0,
                };
                let label = match (p.position_secs, p.duration_secs) {
                    (Some(position), Some(duration)) if duration > 0 => format!(
                        "{} / {}",
                        magpiecraft_tools::format_secs(u64::try_from(position).unwrap_or(0)),
                        magpiecraft_tools::format_secs(u64::try_from(duration).unwrap_or(0))
                    ),
                    (Some(position), _) if position > 0 => {
                        magpiecraft_tools::format_secs(u64::try_from(position).unwrap_or(0))
                    }
                    _ => format!("p.{}/{}", p.page, p.total),
                };
                json!({
                    "key": p.key,
                    "title": title,
                    "kind": kind,
                    "page": p.page,
                    "total": p.total,
                    "position_secs": p.position_secs,
                    "duration_secs": p.duration_secs,
                    "label": label,
                    "percent": percent,
                    "updated_at": p.updated_at,
                })
            })
            .collect();
        Ok(json!({ "count": entries.len(), "entries": entries }))
    }

    /// Missing files and containers that could not be opened during scan.
    pub fn library_problems(&self, limit: usize) -> MagpieResult<LibraryProblemsView> {
        let limit = limit.max(1);
        let half = limit / 2;
        let libs = self.store.libraries()?;
        let missing_rows = self.store.missing_items(None, half)?;
        let unopened_rows = self.store.unopened_containers(None, half)?;
        let mut problems = Vec::with_capacity(missing_rows.len() + unopened_rows.len());
        for row in missing_rows {
            let library = libs
                .iter()
                .find(|l| l.id == row.library_id)
                .map(|l| l.name.clone())
                .unwrap_or_default();
            problems.push(LibraryProblem {
                key: row.key(),
                title: row.title.clone(),
                library,
                issue: "missing".to_string(),
                detail: "not found on the last scan (offline drive or deleted file)".to_string(),
            });
        }
        for row in unopened_rows {
            let container = ContainerKind::parse(&row.container).unwrap_or(ContainerKind::File);
            let library = libs
                .iter()
                .find(|l| l.id == row.library_id)
                .map(|l| l.name.clone())
                .unwrap_or_default();
            let detail = if self.container_readable(container) {
                "could not list pages during scan; the file may be corrupt".to_string()
            } else {
                match container {
                    ContainerKind::Rar => "needs 7-Zip on PATH to read CBR/RAR pages".to_string(),
                    ContainerKind::Pdf => "needs PdfCraft to read PDF pages".to_string(),
                    ContainerKind::Zip => "archive could not be opened during scan".to_string(),
                    ContainerKind::ImageFolder => {
                        "image folder could not be counted during scan".to_string()
                    }
                    ContainerKind::File => "not readable in the reader".to_string(),
                }
            };
            problems.push(LibraryProblem {
                key: row.key(),
                title: row.title.clone(),
                library,
                issue: "unopened".to_string(),
                detail,
            });
        }
        let truncated = problems.len() >= limit;
        let cat = self.store.catalogue_stats()?;
        Ok(LibraryProblemsView {
            missing_total: cat.missing,
            unopened_total: self.store.count_unopened_containers()?,
            problems,
            truncated,
        })
    }

    // --------------------------------------------------------------- stats
    pub fn stats(&self) -> MagpieResult<StatsView> {
        let raw = self.store.catalogue_stats()?;
        let libs = self.store.libraries()?;
        let mut drives: Vec<DriveView> = Vec::new();
        for lib in &libs {
            let volume = volume_of(&lib.root);
            let online = Path::new(&lib.root).is_dir();
            let idx = match drives.iter().position(|d| d.volume == volume) {
                Some(i) => i,
                None => {
                    drives.push(DriveView {
                        volume: volume.clone(),
                        online,
                        libraries: Vec::new(),
                        items: 0,
                        bytes: 0,
                    });
                    drives.len().saturating_sub(1)
                }
            };
            let per = raw.per_library.iter().find(|p| p.library_id == lib.id);
            if let Some(bucket) = drives.get_mut(idx) {
                bucket.online = bucket.online || online;
                bucket.libraries.push(lib.name.clone());
                if let Some(per) = per {
                    bucket.items += per.items;
                    bucket.bytes += per.bytes;
                }
            }
        }
        let last = self.store.last_scan(None)?;
        let (by_decade, by_language) =
            enrichment_breakdowns(&self.store.all_enrichment_payloads().unwrap_or_default());
        let series_gaps = compute_series_gaps(&self.store.series_volumes().unwrap_or_default());
        Ok(StatsView {
            libraries: raw.libraries,
            items: raw.items,
            missing: raw.missing,
            series: raw.series,
            dirs: raw.dirs,
            pages: raw.pages,
            bytes: raw.bytes,
            per_library: raw
                .per_library
                .iter()
                .map(|p| LibraryStatsView {
                    library_id: p.library_id,
                    name: p.name.clone(),
                    kind: MediaKind::parse(&p.kind).unwrap_or(MediaKind::Other),
                    mature: p.mature,
                    items: p.items,
                    missing: p.missing,
                    dirs: p.dirs,
                    pages: p.pages,
                    bytes: p.bytes,
                })
                .collect(),
            per_kind: self
                .store
                .kind_totals()?
                .into_iter()
                .map(|(kind, items, bytes, pages)| KindStatsView {
                    kind: MediaKind::parse(&kind).unwrap_or(MediaKind::Other),
                    items,
                    bytes,
                    pages,
                })
                .collect(),
            drives,
            by_decade,
            by_language,
            series_gaps,
            last_scan_ms: last.as_ref().map(|s| s.ms),
            last_scan_at: last.and_then(|s| s.finished_at),
        })
    }

    /// Export a list of library hygiene problems to a TSV under `manifests/`.
    pub fn export_library_problems_tsv(
        &self,
        problems: &[crate::model::LibraryProblem],
    ) -> MagpieResult<PathBuf> {
        if problems.is_empty() {
            return Err(MagpieError::invalid("no problems to export"));
        }
        let dir = self.paths.manifests_dir();
        std::fs::create_dir_all(&dir).map_err(|e| MagpieError::io(&dir, e))?;
        let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
        let path = dir.join(format!("library-problems-{stamp}.tsv"));
        let mut lines = Vec::with_capacity(problems.len() + 1);
        lines.push("issue\tlibrary\tkey\ttitle\tdetail".to_string());
        for p in problems {
            lines.push(format!(
                "{}\t{}\t{}\t{}\t{}",
                p.issue.replace('\t', " "),
                p.library.replace('\t', " "),
                p.key.replace('\t', " "),
                p.title.replace('\t', " "),
                p.detail.replace('\t', " "),
            ));
        }
        std::fs::write(&path, lines.join("\n")).map_err(|e| MagpieError::io(&path, e))?;
        Ok(path)
    }

    // ---------------------------------------------------------- duplicates
    pub fn duplicates(
        &mut self,
        library: Option<&str>,
        limit: usize,
    ) -> MagpieResult<DuplicatesView> {
        let libs: Vec<LibraryRow> = match library {
            Some(key) => vec![self.library_row(key)?],
            None => self.store.libraries()?,
        };
        let limit = if limit == 0 { 200 } else { limit };
        let mut groups: Vec<DupGroupView> = Vec::new();
        let mut total = 0usize;
        let mut hashed = 0usize;
        for lib in &libs {
            let root = PathBuf::from(&lib.root);
            if !root.is_dir() {
                continue;
            }
            for (size, _count) in self.store.duplicate_sizes(Some(lib.id))? {
                let rows = self.store.items_by_size(size)?;
                let candidates: Vec<(String, u64)> = rows
                    .iter()
                    .filter(|r| r.library_id == lib.id)
                    .map(|r| (r.rel.clone(), u64::try_from(r.size).unwrap_or(0)))
                    .collect();
                if candidates.len() < 2 {
                    continue;
                }
                hashed += candidates.len();
                let found: Vec<DupGroup> = health::group_duplicates(&root, &candidates)?;
                for g in found {
                    total += 1;
                    if groups.len() < limit {
                        groups.push(DupGroupView {
                            size: i64::try_from(g.size).unwrap_or(i64::MAX),
                            hash: g.hash,
                            paths: g.paths,
                            libraries: vec![lib.name.clone()],
                        });
                    }
                }
            }
        }
        Ok(DuplicatesView {
            truncated: total > groups.len(),
            groups,
            groups_total: total,
            files_hashed: hashed,
        })
    }

    pub fn hash_item(&mut self, key: &str) -> MagpieResult<Value> {
        let ik = ItemKey::parse(key)
            .ok_or_else(|| MagpieError::invalid(format!("not an item key: {key}")))?;
        let lib = self.library_row(&ik.library_id.to_string())?;
        let row = self
            .store
            .item_by_rel(lib.id, &ik.rel)?
            .ok_or_else(|| MagpieError::not_found(format!("no item at {key}")))?;
        let path = library_path(&lib, &row.rel);
        let started = Instant::now();
        let (hash, size) = health::hash_file(&path)?;
        self.store.set_hash(row.id, &hash)?;
        Ok(json!({
            "key": row.key(),
            "hash": hash,
            "algorithm": "blake3",
            "bytes": size,
            "ms": started.elapsed().as_millis(),
        }))
    }

    // ----------------------------------------------------------- manifests
    pub fn manifest_write(&mut self, library: &str, out: Option<&str>) -> MagpieResult<Value> {
        let lib = self.library_row(library)?;
        let root = PathBuf::from(&lib.root);
        if !root.is_dir() {
            return Err(MagpieError::not_found(format!(
                "library root is not reachable: {}",
                lib.root
            )));
        }
        let target = match out {
            Some(p) if !p.trim().is_empty() => PathBuf::from(p),
            _ => health::manifest_path(&self.paths.manifests_dir(), &lib.name),
        };
        let started = Instant::now();
        let report = health::write_manifest(&root, &target)?;
        Ok(json!({
            "library": lib.name,
            "root": report.root,
            "manifest": report.manifest,
            "files": report.files,
            "bytes": report.bytes,
            "ms": started.elapsed().as_millis(),
        }))
    }

    pub fn manifest_verify(
        &mut self,
        library: &str,
        manifest: Option<&str>,
    ) -> MagpieResult<Value> {
        let lib = self.library_row(library)?;
        let root = PathBuf::from(&lib.root);
        let target = match manifest {
            Some(p) if !p.trim().is_empty() => PathBuf::from(p),
            _ => health::manifest_path(&self.paths.manifests_dir(), &lib.name),
        };
        let started = Instant::now();
        let report = health::verify_manifest(&root, &target)?;
        Ok(json!({
            "library": lib.name,
            "manifest": target.display().to_string(),
            "checked": report.checked,
            "ok": report.ok,
            "missing": report.missing,
            "changed": report.changed,
            "unknown": report.unknown,
            "bad_lines": report.bad_lines,
            "clean": report.clean(),
            "ms": started.elapsed().as_millis(),
        }))
    }

    // -------------------------------------------------------------- series
    pub fn series_list(&self, library: Option<&str>) -> MagpieResult<Vec<Value>> {
        let library_id = match library {
            Some(key) => Some(self.library_row(key)?.id),
            None => None,
        };
        let rows = self.store.series_list(library_id)?;
        Ok(rows
            .into_iter()
            .map(|s| {
                json!({
                    "id": s.id,
                    "library_id": s.library_id,
                    "rel": s.rel,
                    "title": s.title,
                    "rtl": s.rtl,
                })
            })
            .collect())
    }

    pub fn series_set_rtl(
        &mut self,
        library: &str,
        series: &str,
        rtl: Option<bool>,
    ) -> MagpieResult<Value> {
        let lib = self.library_row(library)?;
        let rows = self.store.series_list(Some(lib.id))?;
        let wanted = series.trim();
        let hit = rows
            .iter()
            .find(|s| s.rel == wanted || s.title.eq_ignore_ascii_case(wanted))
            .ok_or_else(|| MagpieError::not_found(format!("no series {series} in {}", lib.name)))?;
        self.store.series_set_rtl(hit.id, rtl)?;
        Ok(json!({ "series": hit.title, "rtl": rtl }))
    }

    // ------------------------------------------------------------- inspect
    pub fn inspect(&self, path: &str) -> MagpieResult<Value> {
        let p = PathBuf::from(path);
        if !p.is_file() {
            return Err(MagpieError::not_found(format!(
                "not a file: {}",
                p.display()
            )));
        }
        let info = magpiecraft_tools::ffprobe(&self.tools, &p)?;
        Ok(json!({
            "path": p.display().to_string(),
            "media": info,
            "tool": "ffprobe",
        }))
    }

    pub fn tools_report(&self) -> Value {
        self.tools.report()
    }

    /// First-run inventory: installed media apps and what MagpieCraft can
    /// harvest from each. Read-only; absent apps are normal, not errors.
    pub fn apps_report(&self) -> Value {
        magpiecraft_tools::apps::apps_report()
    }

    /// Fast volume list for first-run triage. No SMART, no disk counters.
    pub fn quick_disks(&self) -> Value {
        magpiecraft_tools::apps::disks_report()
    }

    pub fn source_registry(&self) -> Value {
        json!({
            "sources": magpiecraft_sources::SOURCES,
            "enabled_by_default": magpiecraft_sources::enabled_by_default()
                .iter()
                .map(|s| s.id)
                .collect::<Vec<_>>(),
            "note": "Remote sources report not_implemented until their transports land in Tier 4.",
        })
    }

    /// Everything `status` needs, in one call.
    pub fn status(&self) -> MagpieResult<Value> {
        let stats = self.stats()?;
        Ok(json!({
            "app": "magpiecraft",
            "version": crate::version(),
            "home": self.paths.home().display().to_string(),
            "database": self.paths.db_file().display().to_string(),
            "settings": self.settings,
            "libraries": stats.libraries,
            "items": stats.items,
            "missing": stats.missing,
            "pages": stats.pages,
            "bytes": stats.bytes,
            "mature_visible": self.settings.mature_visible,
            "last_scan_ms": stats.last_scan_ms,
            "tools": self.tools.report(),
        }))
    }
}

// ---------------------------------------------------------------- helpers

/// Decide what one file is, given its name and the kind of library it lives in.
///
/// The kind is the first-class axis of the catalogue: a `.mkv` in a comics library
/// is still a video, a `.zip` in a music library is not an item, and a `.jpg` is a
/// page in a comics library and a photo in a photo library.
pub fn classify_item(name: &str, library_kind: MediaKind) -> Option<(ContainerKind, MediaKind)> {
    use magpiecraft_scan::Family;
    let family = magpiecraft_scan::family_of(name)?;
    let comicish = matches!(
        library_kind,
        MediaKind::Comics | MediaKind::Manga | MediaKind::Magazines
    );
    let ext = magpiecraft_scan::extension(name);
    match family {
        Family::ComicArchive => {
            if !comicish && library_kind != MediaKind::Other {
                return None;
            }
            let container = if ext == "zip" || ext == "cbz" {
                ContainerKind::Zip
            } else {
                ContainerKind::Rar
            };
            Some((container, library_kind))
        }
        Family::Pdf => Some((
            ContainerKind::Pdf,
            if comicish {
                library_kind
            } else {
                MediaKind::Ebook
            },
        )),
        // Page folders are collected separately; in a photo library each image is
        // its own item.
        Family::Image => {
            if library_kind == MediaKind::Photo {
                Some((ContainerKind::File, MediaKind::Photo))
            } else {
                None
            }
        }
        Family::Video => Some((ContainerKind::File, MediaKind::Video)),
        Family::Audio => Some((ContainerKind::File, MediaKind::Audio)),
        Family::Ebook => Some((ContainerKind::File, MediaKind::Ebook)),
        Family::Subtitle => None,
    }
}

/// True when Launch should use the in-app text reader (EPUB via rbook, PDF text via pdf-extract).
pub fn ebook_opens_in_app_viewer(item: &ItemView) -> bool {
    if item.kind != MediaKind::Ebook {
        return false;
    }
    match item.container {
        ContainerKind::Pdf => true,
        ContainerKind::File => scan::extension(&item.rel) == "epub",
        _ => false,
    }
}

/// Why an item has no page list, in words a user can act on.
pub fn no_pages_reason(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Video => {
            "video opens in the in-app viewer (needs ffmpeg on PATH); double-click or Enter to launch"
        }
        MediaKind::Audio => {
            "audio plays in the in-app audio bar; double-click or Enter to start playback"
        }
        MediaKind::Ebook => {
            ".epub and text-based PDF open in the text reader; scanned PDF needs PdfCraft page reader; MOBI uses your system reader"
        }
        MediaKind::Photo => "a single photo has no page list",
        _ => "this item has no page list",
    }
}

/// The media kind behind one progress key, so "continue" can tell a film from a
/// comic. Unknown or missing rows fall back to `other`.
fn kind_for_key(key: &str, store: &Store) -> String {
    ItemKey::parse(key)
        .and_then(|ik| store.item_by_rel(ik.library_id, &ik.rel).ok().flatten())
        .map(|row| row.media_kind)
        .filter(|kind| !kind.is_empty())
        .unwrap_or_else(|| "other".to_string())
}

fn library_view(row: LibraryRow) -> Library {
    Library {
        key: ItemKey::root(row.id).as_string(),
        id: row.id,
        name: row.name,
        root: row.root,
        kind: MediaKind::parse(&row.kind).unwrap_or(MediaKind::Other),
        mature: row.mature,
        rtl_default: row.rtl_default,
        created_at: row.created_at,
    }
}

/// Effective reading direction: item override, then series override, then the
/// library setting, then the kind's default.
fn effective_rtl(lib: &LibraryRow, row: &ItemRow) -> bool {
    if let Some(rtl) = row.rtl {
        return rtl;
    }
    if let Some(rtl) = row.series_rtl {
        return rtl;
    }
    if let Some(rtl) = lib.rtl_default {
        return rtl;
    }
    MediaKind::parse(&lib.kind)
        .unwrap_or(MediaKind::Other)
        .default_rtl()
}

fn series_rel(parent: &str, series_title: &str) -> String {
    if parent.is_empty() {
        format!("~{series_title}")
    } else {
        parent.to_string()
    }
}

fn series_title_for(
    parent: &str,
    name: &str,
    comic: Option<&ComicInfo>,
    parsed: &magpiecraft_comics::ParsedName,
) -> String {
    let from_comic = comic
        .and_then(|c| c.series.clone())
        .filter(|s| !s.trim().is_empty());
    if let Some(s) = from_comic {
        return s;
    }
    if let Some(last) = parent.rsplit('/').next().filter(|s| !s.is_empty()) {
        return last.to_string();
    }
    if !parsed.series.trim().is_empty() {
        return parsed.series.clone();
    }
    display_title(name, ContainerKind::File)
}

fn build_file_item(
    lib: &LibraryRow,
    file: &magpiecraft_scan::FileInfo,
    container: ContainerKind,
    item_kind: MediaKind,
    page_count: Option<i64>,
    comic: Option<&ComicInfo>,
) -> NewItem {
    let comicish = matches!(
        item_kind,
        MediaKind::Comics | MediaKind::Manga | MediaKind::Magazines
    );
    if !comicish {
        // A film, a track or a book is not a series with a volume number, so the
        // comic filename parser stays out of it: no guessing, no review noise.
        return NewItem {
            library_id: lib.id,
            rel: file.rel.clone(),
            parent: file.parent.clone(),
            name: file.name.clone(),
            title: display_title(&file.name, container),
            container: container.as_str().to_string(),
            size: i64::try_from(file.size).unwrap_or(i64::MAX),
            mtime: file.mtime,
            page_count,
            series_rel: None,
            series_title: None,
            volume: None,
            rtl: None,
            comic_info: false,
            confidence: 1.0,
            needs_review: false,
            media_kind: item_kind.as_str().to_string(),
        };
    }
    let parsed = parse_volume_name(&file.name);
    let series_title = series_title_for(&file.parent, &file.name, comic, &parsed);
    // ComicInfo is an explicit statement by the file, so it counts as certain.
    let confidence = if comic.is_some() {
        1.0
    } else {
        f64::from(parsed.confidence.clamp(0.0, 1.0))
    };
    NewItem {
        library_id: lib.id,
        rel: file.rel.clone(),
        parent: file.parent.clone(),
        name: file.name.clone(),
        title: display_title(&file.name, container),
        container: container.as_str().to_string(),
        size: i64::try_from(file.size).unwrap_or(i64::MAX),
        mtime: file.mtime,
        page_count,
        series_rel: Some(series_rel(&file.parent, &series_title)),
        series_title: Some(series_title),
        volume: comic
            .and_then(|c| c.number.clone())
            .or_else(|| parsed.volume.clone()),
        rtl: comic.and_then(|c| c.rtl()),
        comic_info: comic.is_some(),
        confidence,
        needs_review: comic.is_none() && parsed.needs_review,
        media_kind: item_kind.as_str().to_string(),
    }
}

/// Absolute path of a relative item path inside its library.
pub fn library_path(lib: &LibraryRow, rel: &str) -> PathBuf {
    paths::library_path(&lib.root, rel)
}

fn rel_to_path(rel: &str) -> PathBuf {
    let mut p = PathBuf::new();
    for part in rel.split('/').filter(|s| !s.is_empty()) {
        p.push(part);
    }
    p
}

/// Volume prefix for the drive view: `L:` on Windows, `/mnt/media` style roots
/// elsewhere. Falls back to the whole root when there is no obvious prefix.
pub fn volume_of(root: &str) -> String {
    let path = Path::new(root);
    let mut comps = path.components();
    match comps.next() {
        Some(std::path::Component::Prefix(prefix)) => {
            prefix.as_os_str().to_string_lossy().to_string()
        }
        Some(std::path::Component::RootDir) => {
            let mut out = String::from("/");
            if let Some(std::path::Component::Normal(n)) = comps.next() {
                out.push_str(&n.to_string_lossy());
            }
            out
        }
        Some(std::path::Component::Normal(n)) => n.to_string_lossy().to_string(),
        _ => root.to_string(),
    }
}

/// Sorted `(label, count)` breakdown buckets for decades and languages.
pub type CountBuckets = Vec<(String, usize)>;

/// Compute decade and language counts from harvested enrichment JSON payloads.
pub fn enrichment_breakdowns(payloads: &[String]) -> (CountBuckets, CountBuckets) {
    let mut decades: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut languages: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for raw in payloads {
        let Ok(p) = serde_json::from_str::<crate::enrichment::EnrichmentPayload>(raw) else {
            continue;
        };
        let year = p.year.or_else(|| {
            p.published
                .as_deref()
                .and_then(|s| s.get(..4))
                .and_then(|y| y.parse::<i32>().ok())
        });
        if let Some(y) = year {
            if (1900..=2099).contains(&y) {
                let dec = format!("{}s", (y / 10) * 10);
                *decades.entry(dec).or_insert(0) += 1;
            }
        }
        if let Some(lang) = p.language.as_deref() {
            let norm = lang.trim().to_ascii_lowercase();
            if !norm.is_empty() {
                *languages.entry(norm).or_insert(0) += 1;
            }
        }
    }
    let mut dec_vec: Vec<(String, usize)> = decades.into_iter().collect();
    dec_vec.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut lang_vec: Vec<(String, usize)> = languages.into_iter().collect();
    lang_vec.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    (dec_vec, lang_vec)
}

/// Detect missing volume numbers inside numbered series (1..=max, capped at 500 to
/// avoid false positives on years or catalog IDs).
pub fn compute_series_gaps(pairs: &[(String, String)]) -> Vec<crate::model::SeriesGapView> {
    let mut by_series: std::collections::BTreeMap<String, std::collections::BTreeSet<u32>> =
        std::collections::BTreeMap::new();
    for (series, vol) in pairs {
        let name = series.trim();
        if name.is_empty() {
            continue;
        }
        let digits: String = vol
            .trim()
            .trim_start_matches(['v', 'V', '#'])
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        if let Ok(n) = digits.parse::<u32>() {
            if (1..=500).contains(&n) {
                by_series.entry(name.to_string()).or_default().insert(n);
            }
        }
    }
    let mut out = Vec::new();
    for (series, nums) in by_series {
        if nums.len() < 2 {
            continue;
        }
        let max_vol = nums.iter().copied().max().unwrap_or(0);
        if max_vol <= 1 || max_vol > 500 {
            continue;
        }
        let missing: Vec<u32> = (1..=max_vol).filter(|n| !nums.contains(n)).collect();
        if !missing.is_empty() {
            out.push(crate::model::SeriesGapView {
                series,
                have: nums.len(),
                max_volume: max_vol,
                missing,
            });
        }
    }
    out.sort_by(|a, b| b.have.cmp(&a.have).then_with(|| a.series.cmp(&b.series)));
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod stats_breakdown_tests {
    use super::*;

    #[test]
    fn enrichment_breakdowns_group_decades_and_languages() {
        let payloads = vec![
            r#"{"year":1984,"language":"EN"}"#.to_string(),
            r#"{"published":"1989-02-01","language":"de"}"#.to_string(),
            r#"{"year":2021,"language":"en"}"#.to_string(),
            "not json".to_string(),
        ];
        let (dec, lang) = enrichment_breakdowns(&payloads);
        assert_eq!(
            dec,
            vec![("1980s".to_string(), 2), ("2020s".to_string(), 1)]
        );
        assert_eq!(lang, vec![("en".to_string(), 2), ("de".to_string(), 1)]);
    }

    #[test]
    fn series_gaps_find_missing_volumes_and_skip_complete_or_single() {
        let pairs = vec![
            ("Saga".to_string(), "1".to_string()),
            ("Saga".to_string(), "v02".to_string()),
            ("Saga".to_string(), "4".to_string()),
            ("Complete".to_string(), "1".to_string()),
            ("Complete".to_string(), "2".to_string()),
            ("Single".to_string(), "3".to_string()),
        ];
        let gaps = compute_series_gaps(&pairs);
        assert_eq!(gaps.len(), 1);
        assert_eq!(gaps[0].series, "Saga");
        assert_eq!(gaps[0].have, 3);
        assert_eq!(gaps[0].max_volume, 4);
        assert_eq!(gaps[0].missing, vec![3]);
    }
}
