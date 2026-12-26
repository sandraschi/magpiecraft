//! Browse view: breadcrumbs, folders, items, continue-reading row and search
//! results, laid out like the prototype (folders first, then volumes).
//!
//! Cover thumbnails are requested lazily for cards that are actually drawn, so a
//! library with 12,000 items opens as fast as one with twelve.

use crate::covers::CoverCache;
use crate::posters::PosterCache;
use crate::skins::SkinPalette;
use crate::theme;
use egui::Color32;
use magpiecraft_core::{
    config::Settings, i18n::Lang, BrowseView, Catalog, FolderView, ItemEnrichmentSummary, ItemKey,
    ItemView, MediaKind, MediaPillar, SearchView,
};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

const CARD_WIDTH: f32 = 158.0;
const CARD_GAP: f32 = 12.0;
/// Card height fits the content exactly: cover + gap + title box + gap + subtitle.
/// Nothing overflows, so no row layout can ever stagger the cards.
const CARD_HEIGHT: f32 = 237.0 + 3.0 + 34.0 + 4.0 + 16.0 + 6.0;

pub enum Nav {
    /// Open a folder (None goes to the libraries overview).
    Open(Option<String>),
    /// Open the reader for one item (comics, manga, magazines).
    Read(String),
    /// Hand an item to the player or the OS handler (video, audio, book, photo).
    Launch(String),
    /// Photo folder slideshow (autoplay advances on a timer).
    PhotoSlideshow {
        key: String,
        autoplay: bool,
    },
    /// Select a card without opening it. Single click selects; double-click
    /// and Enter open. The inspector shows whatever is selected.
    Select(Selection),
    None,
}

/// How a selection opens: decided where the kind is known so Enter and
/// double-click behave exactly like the card's own open action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelOpen {
    Folder,
    Read,
    Launch,
}

#[derive(Debug, Clone)]
pub struct Selection {
    pub open: SelOpen,
    pub key: String,
    pub title: String,
    pub subtitle: String,
    pub library: Option<String>,
}

pub fn sel_open_for_kind(kind: MediaKind) -> SelOpen {
    if kind.is_comicish() {
        SelOpen::Read
    } else {
        SelOpen::Launch
    }
}

pub fn nav_open_for_kind(key: String, kind: MediaKind) -> Nav {
    if kind.is_comicish() {
        Nav::Read(key)
    } else {
        Nav::Launch(key)
    }
}

pub struct BrowseState {
    pub browse: BrowseView,
    pub filter: String,
    /// Enrichment filters (year, series, tags/subjects/albums/people) when present.
    pub year_filter: String,
    pub series_filter: String,
    pub tag_filter: String,
    pub enrichment: HashMap<String, ItemEnrichmentSummary>,
    pub search: Option<SearchView>,
    /// Set when the user opened a dashboard media pillar (cross-library grid).
    pub pillar_filter: Option<MediaPillar>,
    pub continue_row: Vec<Value>,
    pub load_error: Option<String>,
}

impl BrowseState {
    pub fn load(catalog: &mut Catalog, key: Option<String>) -> (Self, Option<String>) {
        let mut error = None;
        let browse = match catalog.browse(key.as_deref()) {
            Ok(b) => b,
            Err(e) => {
                error = Some(format!(
                    "cannot list {}: {e}",
                    key.as_deref().unwrap_or("libraries")
                ));
                catalog.browse(None).unwrap_or_else(|_| BrowseView {
                    kind: None,
                    library: None,
                    mature: false,
                    crumbs: Vec::new(),
                    folders: Vec::new(),
                    items: Vec::new(),
                    total_folders: 0,
                    total_items: 0,
                })
            }
        };
        let lib_id = key
            .as_deref()
            .and_then(ItemKey::parse)
            .map(|k| k.library_id)
            .or_else(|| browse.items.first().map(|i| i.library_id));
        let enrichment = lib_id
            .and_then(|id| catalog.enrichment_summaries_for_library(id).ok())
            .unwrap_or_default();
        let continue_row = catalog
            .continue_reading(12)
            .ok()
            .and_then(|v| v.get("entries").and_then(Value::as_array).cloned())
            .unwrap_or_default();
        (
            BrowseState {
                browse,
                filter: String::new(),
                year_filter: String::new(),
                series_filter: String::new(),
                tag_filter: String::new(),
                enrichment,
                search: None,
                pillar_filter: None,
                continue_row,
                load_error: error.clone(),
            },
            error,
        )
    }

    fn matches(&self, name: &str) -> bool {
        let needle = self.filter.trim().to_lowercase();
        needle.is_empty() || name.to_lowercase().contains(&needle)
    }

    pub fn has_enrichment_filters(&self) -> bool {
        !self.year_filter.trim().is_empty()
            || !self.series_filter.trim().is_empty()
            || !self.tag_filter.trim().is_empty()
    }

    pub fn matches_item(&self, item: &ItemView) -> bool {
        if !self.matches(&item.title) {
            return false;
        }
        let year_q = self.year_filter.trim();
        let series_q = self.series_filter.trim().to_lowercase();
        let tag_q = self.tag_filter.trim().to_lowercase();
        if year_q.is_empty() && series_q.is_empty() && tag_q.is_empty() {
            return true;
        }
        let summary = self.enrichment.get(&item.key);
        if !year_q.is_empty() {
            let Some(year) = summary.and_then(|s| s.year) else {
                return false;
            };
            if !year.to_string().contains(year_q) {
                return false;
            }
        }
        if !series_q.is_empty() {
            let item_series = item
                .series
                .as_deref()
                .is_some_and(|s| s.to_lowercase().contains(&series_q));
            let enriched_series = summary
                .and_then(|s| s.series.as_deref())
                .is_some_and(|s| s.to_lowercase().contains(&series_q));
            if !item_series && !enriched_series {
                return false;
            }
        }
        if !tag_q.is_empty() {
            let has_tag = summary.is_some_and(|s| s.tags.iter().any(|tag| tag.contains(&tag_q)));
            if !has_tag {
                return false;
            }
        }
        true
    }
}

/// Photo item keys in the same order as the browse grid (filter + sort).
pub fn photo_slideshow_keys(state: &BrowseState, catalog: &Catalog, sort: &str) -> Vec<String> {
    use magpiecraft_core::MediaKind;
    if let Some(search) = &state.search {
        let mut keys: Vec<String> = search
            .hits
            .iter()
            .filter_map(|h| {
                catalog
                    .item(&h.key)
                    .ok()
                    .filter(|i| i.kind == MediaKind::Photo)
                    .map(|_| h.key.clone())
            })
            .collect();
        keys.sort_by(|a, b| {
            let title = |k: &str| {
                search
                    .hits
                    .iter()
                    .find(|h| h.key == k)
                    .map(|h| h.title.to_lowercase())
                    .unwrap_or_default()
            };
            title(a).cmp(&title(b))
        });
        return keys;
    }
    let mut visible: Vec<_> = state
        .browse
        .items
        .iter()
        .filter(|i| state.matches_item(i) && i.kind == MediaKind::Photo)
        .cloned()
        .collect();
    sort_items(&mut visible, sort);
    visible.into_iter().map(|i| i.key).collect()
}

fn rel_from_key(key: &str) -> &str {
    key.split_once('|').map(|(_, r)| r).unwrap_or(key)
}

use std::cmp::Reverse;

fn sort_folders(folders: &mut [FolderView], sort: &str) {
    match sort {
        "title_desc" => folders.sort_by_cached_key(|f| Reverse(f.name.to_lowercase())),
        "size_desc" => folders.sort_by_key(|f| Reverse(f.items)),
        _ => folders.sort_by_cached_key(|f| f.name.to_lowercase()),
    }
}

fn sort_items(items: &mut [ItemView], sort: &str) {
    match sort {
        "title_desc" => items.sort_by_cached_key(|i| Reverse(i.title.to_lowercase())),
        "size_desc" => items.sort_by_key(|i| Reverse(i.size)),
        "mtime_desc" => items.sort_by_key(|i| Reverse(i.mtime)),
        _ => items.sort_by_cached_key(|i| i.title.to_lowercase()),
    }
}

/// Export one library root (all folders and items at top level) to manifests/.
pub fn export_library_root_tsv(catalog: &Catalog, library_key: &str) -> Result<PathBuf, String> {
    let browse = catalog
        .browse(Some(library_key))
        .map_err(|e| e.to_string())?;
    let state = BrowseState {
        browse,
        filter: String::new(),
        year_filter: String::new(),
        series_filter: String::new(),
        tag_filter: String::new(),
        enrichment: HashMap::new(),
        search: None,
        pillar_filter: None,
        continue_row: Vec::new(),
        load_error: None,
    };
    export_filtered_tsv(catalog, &state, Some(library_key))
}

/// Export the currently filtered folder contents to a TSV under manifests/.
pub fn export_filtered_tsv(
    catalog: &Catalog,
    state: &BrowseState,
    browse_key: Option<&str>,
) -> Result<PathBuf, String> {
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let path = catalog
        .paths()
        .manifests_dir()
        .join(format!("browse-export-{stamp}.tsv"));
    std::fs::create_dir_all(catalog.paths().manifests_dir()).map_err(|e| e.to_string())?;
    let mut lines = vec!["kind\tkey\ttitle\trel\tsize_bytes".to_string()];
    let mut folders: Vec<_> = state
        .browse
        .folders
        .iter()
        .filter(|f| state.matches(&f.name))
        .cloned()
        .collect();
    sort_folders(&mut folders, "title_asc");
    for folder in &folders {
        lines.push(format!(
            "folder\t{}\t{}\t{}\t0",
            folder.key,
            folder.name,
            rel_from_key(&folder.key)
        ));
    }
    let mut items: Vec<_> = state
        .browse
        .items
        .iter()
        .filter(|i| state.matches_item(i))
        .cloned()
        .collect();
    sort_items(&mut items, "title_asc");
    for item in &items {
        lines.push(format!(
            "item\t{}\t{}\t{}\t{}",
            item.key, item.title, item.rel, item.size
        ));
    }
    if lines.len() == 1 {
        return Err("nothing visible to export".to_string());
    }
    std::fs::write(&path, lines.join("\n")).map_err(|e| e.to_string())?;
    let _ = browse_key;
    Ok(path)
}

#[allow(clippy::too_many_arguments)] // egui view: borrows app state piecewise to keep the borrow checker happy
pub fn show(
    ui: &mut egui::Ui,
    state: &mut BrowseState,
    covers: &mut CoverCache,
    posters: &mut PosterCache,
    catalog: &mut Catalog,
    palette: &SkinPalette,
    decor: &theme::DecorOpts,
    selected: Option<&str>,
    settings: &mut Settings,
    toast: &mut Option<String>,
    save_settings: &mut bool,
    loc: Lang,
) -> Nav {
    let mut nav = Nav::None;
    let mut slideshow_start: Option<(String, bool)> = None;
    crumbs(ui, state, palette, &mut nav);
    ui.add_space(4.0);

    ui.horizontal(|ui| {
        ui.label(tl!(loc, "Filter"));
        ui.add(
            egui::TextEdit::singleline(&mut state.filter)
                .desired_width(200.0)
                .hint_text(tl!(loc, "narrow this folder")),
        );
        if !state.filter.is_empty() && ui.small_button(tl!(loc, "clear")).clicked() {
            state.filter.clear();
        }
        ui.separator();
        ui.label(tl!(loc, "View"));
        if ui
            .selectable_label(settings.browse_layout == "cards", tl!(loc, "Cards"))
            .clicked()
        {
            settings.browse_layout = "cards".to_string();
            *save_settings = true;
        }
        if ui
            .selectable_label(settings.browse_layout == "list", tl!(loc, "List"))
            .clicked()
        {
            settings.browse_layout = "list".to_string();
            *save_settings = true;
        }
        ui.separator();
        ui.label(tl!(loc, "Sort"));
        let sorts = [
            ("title_asc", tl!(loc, "Title A-Z")),
            ("title_desc", tl!(loc, "Title Z-A")),
            ("size_desc", tl!(loc, "Size")),
            ("mtime_desc", tl!(loc, "Modified")),
        ];
        for (id, label) in sorts {
            if ui
                .selectable_label(settings.browse_sort == id, label)
                .clicked()
            {
                settings.browse_sort = id.to_string();
                *save_settings = true;
            }
        }
        if ui.small_button(tl!(loc, "Export list")).clicked() {
            match export_filtered_tsv(catalog, state, None) {
                Ok(path) => {
                    *toast = Some(
                        tlf!(loc, "Exported {path}", "path" => path.display().to_string().as_str()),
                    )
                }
                Err(e) => {
                    let detail = if e == "nothing visible to export" {
                        tl!(loc, "nothing visible to export")
                    } else {
                        e
                    };
                    *toast = Some(tlf!(loc, "Export failed: {err}", "err" => detail.as_str()));
                }
            }
        }
        let sort_probe = settings.browse_sort.clone();
        let folder_photos = photo_slideshow_keys(state, catalog, &sort_probe);
        if !folder_photos.is_empty() && ui.small_button(tl!(loc, "Slideshow")).clicked() {
            let start = selected
                .filter(|k| folder_photos.iter().any(|p| p.as_str() == *k))
                .map(str::to_string)
                .unwrap_or_else(|| folder_photos[0].clone());
            slideshow_start = Some((start, true));
        }
        if state.search.is_some() && ui.small_button(tl!(loc, "Back to browsing")).clicked() {
            state.search = None;
            state.pillar_filter = None;
        }
        if let Some(pillar) = state.pillar_filter {
            ui.separator();
            ui.label(
                egui::RichText::new(tlf!(loc, "Pillar: {label}", "label" => pillar.label()))
                    .strong(),
            );
            if ui.small_button(tl!(loc, "Clear pillar")).clicked() {
                state.search = None;
                state.pillar_filter = None;
            }
        }
    });
    if !state.enrichment.is_empty() || state.has_enrichment_filters() {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(tl!(loc, "Enrichment"))
                    .size(12.0)
                    .color(theme::dim_text(ui)),
            );
            ui.add(
                egui::TextEdit::singleline(&mut state.year_filter)
                    .desired_width(64.0)
                    .hint_text(tl!(loc, "Year")),
            );
            ui.add(
                egui::TextEdit::singleline(&mut state.series_filter)
                    .desired_width(130.0)
                    .hint_text(tl!(loc, "Series")),
            );
            ui.add(
                egui::TextEdit::singleline(&mut state.tag_filter)
                    .desired_width(130.0)
                    .hint_text(tl!(loc, "Tag / subject")),
            );
            if state.has_enrichment_filters()
                && ui.small_button(tl!(loc, "Clear filters")).clicked()
            {
                state.year_filter.clear();
                state.series_filter.clear();
                state.tag_filter.clear();
            }
        });
    }
    if let Some((key, autoplay)) = slideshow_start {
        nav = Nav::PhotoSlideshow { key, autoplay };
    }
    ui.add_space(6.0);
    let list_mode = settings.browse_layout == "list";
    let sort = settings.browse_sort.clone();

    if let Some(search) = state.search.clone() {
        search_results(
            ui, &search, covers, posters, catalog, palette, decor, selected, &mut nav, loc,
        );
        return nav;
    }

    if state.browse.crumbs.len() <= 1 && !state.continue_row.is_empty() {
        section(ui, palette, &tl!(loc, "Continue reading"));
        let entries = state.continue_row.clone();
        grid(
            ui,
            &entries,
            palette.accent,
            selected,
            |entry: &Value| entry.get("key").and_then(Value::as_str).unwrap_or(""),
            |ui, entry, width| {
                let key = entry.get("key").and_then(Value::as_str).unwrap_or("");
                let title = entry.get("title").and_then(Value::as_str).unwrap_or("");
                let label_text = entry.get("label").and_then(Value::as_str).unwrap_or("");
                let kind = entry.get("kind").and_then(Value::as_str).unwrap_or("other");
                let comicish = matches!(kind, "comics" | "manga" | "magazines");
                let face = if comicish {
                    CoverFace::Page(Some(palette.kind_color_by_name(kind)))
                } else {
                    CoverFace::Label(kind)
                };
                let sub_kind = magpiecraft_core::MediaKind::parse(kind);
                let art = cover(
                    ui, width, key, covers, posters, catalog, palette, decor, face, sub_kind, loc,
                );
                let label = format!("{title}  {label_text}");
                let response = card_label(ui, &label, kind, sub_kind, palette);
                let open = if comicish {
                    SelOpen::Read
                } else {
                    SelOpen::Launch
                };
                if response.double_clicked() || art.double_clicked() {
                    nav = if comicish {
                        Nav::Read(key.to_string())
                    } else {
                        Nav::Launch(key.to_string())
                    };
                } else if response.clicked() || art.clicked() {
                    nav = Nav::Select(Selection {
                        open,
                        key: key.to_string(),
                        title: title.to_string(),
                        subtitle: label_text.to_string(),
                        library: entry
                            .get("library")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                    });
                }
            },
        );
        ui.add_space(10.0);
    }

    if !state.browse.folders.is_empty() {
        let mut visible: Vec<_> = state
            .browse
            .folders
            .iter()
            .filter(|f| state.matches(&f.name))
            .cloned()
            .collect();
        sort_folders(&mut visible, &sort);
        section(
            ui,
            palette,
            &tlf!(loc, "Folders ({n})", "n" => visible.len().to_string().as_str()),
        );
        if list_mode {
            for folder in &visible {
                let sub = if folder.items == 1 {
                    tln!(loc, "{n} volume", "{n} volumes", 1)
                } else {
                    tln!(loc, "{n} volume", "{n} volumes", folder.items as i64)
                };
                let label = format!("{}  ({sub})", folder.name);
                let is_sel = selected == Some(folder.key.as_str());
                let response = ui.selectable_label(is_sel, label);
                if response.double_clicked() {
                    nav = Nav::Open(Some(folder.key.clone()));
                } else if response.clicked() {
                    nav = Nav::Select(Selection {
                        open: SelOpen::Folder,
                        key: folder.key.clone(),
                        title: folder.name.clone(),
                        subtitle: sub,
                        library: state.browse.library.clone(),
                    });
                }
            }
        } else {
            grid(
                ui,
                &visible,
                palette.accent,
                selected,
                |folder: &FolderView| folder.key.as_str(),
                |ui, folder, width| {
                    let art = match &folder.cover_key {
                        Some(cover_key) => cover(
                            ui,
                            width,
                            cover_key,
                            covers,
                            posters,
                            catalog,
                            palette,
                            decor,
                            CoverFace::Page(None),
                            state.browse.kind,
                            loc,
                        ),
                        None => placeholder(ui, width, palette, decor, loc),
                    };
                    let label = folder.name.clone();
                    let sub = if folder.items == 1 {
                        tln!(loc, "{n} volume", "{n} volumes", 1)
                    } else {
                        tln!(loc, "{n} volume", "{n} volumes", folder.items as i64)
                    };
                    let response = card_label(ui, &label, &sub, None, palette);
                    if response.double_clicked() || art.double_clicked() {
                        nav = Nav::Open(Some(folder.key.clone()));
                    } else if response.clicked() || art.clicked() {
                        nav = Nav::Select(Selection {
                            open: SelOpen::Folder,
                            key: folder.key.clone(),
                            title: folder.name.clone(),
                            subtitle: sub,
                            library: state.browse.library.clone(),
                        });
                    }
                },
            );
        }
    }

    if !state.browse.items.is_empty() {
        let mut visible: Vec<_> = state
            .browse
            .items
            .iter()
            .filter(|i| state.matches_item(i))
            .cloned()
            .collect();
        sort_items(&mut visible, &sort);
        section(
            ui,
            palette,
            &items_heading(state.browse.kind, visible.len(), loc),
        );
        if list_mode {
            for item in &visible {
                let sub = item_subtitle(item, loc);
                let is_sel = selected == Some(item.key.as_str());
                let response = ui.selectable_label(is_sel, format!("{}  ({sub})", item.title));
                let open = if item.kind.is_comicish() {
                    SelOpen::Read
                } else {
                    SelOpen::Launch
                };
                if response.double_clicked() {
                    nav = if item.kind.is_comicish() {
                        Nav::Read(item.key.clone())
                    } else {
                        Nav::Launch(item.key.clone())
                    };
                } else if response.clicked() {
                    nav = Nav::Select(Selection {
                        open,
                        key: item.key.clone(),
                        title: item.title.clone(),
                        subtitle: sub,
                        library: Some(item.library.clone()),
                    });
                }
            }
        } else {
            grid(
                ui,
                &visible,
                palette.accent,
                selected,
                |item: &ItemView| item.key.as_str(),
                |ui, item, width| {
                    let comicish = matches!(
                        item.kind,
                        magpiecraft_core::MediaKind::Comics
                            | magpiecraft_core::MediaKind::Manga
                            | magpiecraft_core::MediaKind::Magazines
                    );
                    let art = if comicish {
                        cover(
                            ui,
                            width,
                            &item.key,
                            covers,
                            posters,
                            catalog,
                            palette,
                            decor,
                            CoverFace::Page(Some(palette.kind_color(item.kind))),
                            Some(item.kind),
                            loc,
                        )
                    } else {
                        // A film or a book has no page to use as a cover, so the card
                        // says what it is instead of asking for an image that cannot exist.
                        cover(
                            ui,
                            width,
                            &item.key,
                            covers,
                            posters,
                            catalog,
                            palette,
                            decor,
                            CoverFace::Label(item.kind.as_str()),
                            Some(item.kind),
                            loc,
                        )
                    };
                    let sub = item_subtitle(item, loc);
                    let response = card_label(ui, &item.title, &sub, Some(item.kind), palette);
                    let open = if item.kind.is_comicish() {
                        SelOpen::Read
                    } else {
                        SelOpen::Launch
                    };
                    if response.double_clicked() || art.double_clicked() {
                        nav = if item.kind.is_comicish() {
                            Nav::Read(item.key.clone())
                        } else {
                            Nav::Launch(item.key.clone())
                        };
                    } else if response.clicked() || art.clicked() {
                        nav = Nav::Select(Selection {
                            open,
                            key: item.key.clone(),
                            title: item.title.clone(),
                            subtitle: sub,
                            library: Some(item.library.clone()),
                        });
                    }
                },
            );
        }
    }

    if state.browse.folders.is_empty() && state.browse.items.is_empty() {
        ui.add_space(16.0);
        let filter_active = !state.filter.trim().is_empty();
        if filter_active {
            ui.label(
                egui::RichText::new(tlf!(
                    loc,
                    "Filter \"{raw}\" hides everything in this folder. Clear the filter box above.",
                    "raw" => state.filter.trim()
                ))
                .color(palette.accent),
            );
        } else if let Some(err) = state.load_error.clone() {
            ui.label(egui::RichText::new(err).color(palette.accent));
            ui.label(
                egui::RichText::new(
                    tl!(loc, "The drive may be unplugged or the folder moved. Plug it back and run File > Scan all libraries."),
                )
                .color(palette.text_dim),
            );
        } else {
            ui.label(
                egui::RichText::new(tl!(loc, "Nothing readable here.")).color(palette.text_dim),
            );
            if state.browse.crumbs.len() <= 1 {
                ui.label(
                    egui::RichText::new(
                        tl!(loc, "Add a library folder in File > Add library..., then run File > Scan all libraries."),
                    )
                    .color(palette.text_dim),
                );
            } else {
                ui.label(
                    egui::RichText::new(
                        tl!(loc, "This folder holds no indexed items. If files are there, run File > Scan all libraries."),
                    )
                    .color(palette.text_dim),
                );
            }
        }
    }
    nav
}

fn item_subtitle(item: &magpiecraft_core::ItemView, loc: Lang) -> String {
    let mut parts: Vec<String> = Vec::new();
    match item.kind {
        magpiecraft_core::MediaKind::Comics
        | magpiecraft_core::MediaKind::Manga
        | magpiecraft_core::MediaKind::Magazines => {
            parts.push(match item.page_count {
                Some(p) => format!("{p} p"),
                None => tl!(loc, "unknown pages"),
            });
            if let Some(series) = &item.series {
                if !series.is_empty() {
                    parts.push(series.clone());
                }
            }
            if !item.readable {
                parts.push(
                    tlf!(loc, "{kind} (not readable yet)", "kind" => item.container.as_str()),
                );
            }
        }
        other => {
            parts.push(other.as_str().to_string());
            if other == magpiecraft_core::MediaKind::Audio {
                if let Some(info) = &item.classical {
                    if let Some(display) = info.short_display() {
                        parts.push(display);
                    }
                    if let Some(work) = &info.work {
                        if !work.is_empty() {
                            parts.push(work.clone());
                        }
                    }
                }
            }
            parts.push(crate::app::human_bytes(item.size));
        }
    }
    if let Some(progress) = &item.progress {
        parts.push(format!("p.{}", progress.page));
    }
    parts.join("  ")
}

fn section(ui: &mut egui::Ui, palette: &SkinPalette, title: &str) {
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(title.to_uppercase())
            .size(14.0)
            .strong()
            .color(palette.text_dim),
    );
    let width = ui.available_width().max(40.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 3.0), egui::Sense::hover());
    ui.painter().rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(rect.width().min(220.0), 1.0)),
        0.0,
        palette.border,
    );
    ui.add_space(2.0);
}

/// Section heading for the items on screen, in the words of the kind on screen.
fn items_heading(kind: Option<magpiecraft_core::MediaKind>, count: usize, loc: Lang) -> String {
    let noun = match kind {
        Some(magpiecraft_core::MediaKind::Comics)
        | Some(magpiecraft_core::MediaKind::Manga)
        | Some(magpiecraft_core::MediaKind::Magazines) => tl!(loc, "Volumes and issues"),
        Some(magpiecraft_core::MediaKind::Video) => tl!(loc, "Videos"),
        Some(magpiecraft_core::MediaKind::Audio) => tl!(loc, "Tracks"),
        Some(magpiecraft_core::MediaKind::Ebook) => tl!(loc, "Books"),
        Some(magpiecraft_core::MediaKind::Photo) => tl!(loc, "Photos"),
        _ => tl!(loc, "Items"),
    };
    tlf!(loc, "{noun} ({count})", "noun" => noun.as_str(), "count" => count.to_string().as_str())
}

fn crumbs(ui: &mut egui::Ui, state: &mut BrowseState, palette: &SkinPalette, nav: &mut Nav) {
    let crumbs = state.browse.crumbs.clone();
    ui.horizontal_wrapped(|ui| {
        for (i, crumb) in crumbs.iter().enumerate() {
            let last = i + 1 == crumbs.len();
            if last {
                ui.label(egui::RichText::new(&crumb.name).strong());
            } else if ui.link(&crumb.name).clicked() {
                *nav = Nav::Open(crumb.key.clone());
            }
            if !last {
                ui.label(egui::RichText::new("/").color(palette.text_dim));
            }
        }
        if let Some(kind) = state.browse.kind {
            ui.add_space(8.0);
            kind_chip(ui, palette, kind.as_str(), Some(kind));
        }
        if state.browse.mature {
            ui.add_space(8.0);
            kind_chip(ui, palette, "mature", None);
        }
    });
}

/// A small kind tag: coloured dot plus dim text. The colour carries the meaning,
/// so the text never has to.
fn kind_chip(
    ui: &mut egui::Ui,
    palette: &SkinPalette,
    text: &str,
    kind: Option<magpiecraft_core::MediaKind>,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
        let color = match kind {
            Some(k) => palette.kind_color(k),
            None => palette.accent,
        };
        ui.painter().circle_filled(rect.center(), 4.0, color);
        ui.label(egui::RichText::new(text).size(12.0).color(palette.text_dim));
    });
}

/// A row-major grid with guaranteed top alignment: columns are computed from the
/// available width, each row is its own horizontal strip, and every card has the
/// same fixed height. The old horizontal_wrapped flow staggered card tops.
fn grid<R>(
    ui: &mut egui::Ui,
    items: &[R],
    accent: egui::Color32,
    selected: Option<&str>,
    key_of: impl Fn(&R) -> &str,
    mut add_item: impl FnMut(&mut egui::Ui, &R, f32),
) {
    if items.is_empty() {
        return;
    }
    let avail = ui.available_width().max(CARD_WIDTH + CARD_GAP);
    let columns = ((avail + CARD_GAP) / (CARD_WIDTH + CARD_GAP))
        .floor()
        .max(1.0) as usize;
    for row in items.chunks(columns.max(1)) {
        ui.horizontal(|ui| {
            for item in row {
                with_card(ui, selected == Some(key_of(item)), accent, |ui, width| {
                    add_item(ui, item, width)
                });
            }
        });
        ui.add_space(8.0);
    }
}

fn with_card(
    ui: &mut egui::Ui,
    selected: bool,
    accent: egui::Color32,
    add: impl FnOnce(&mut egui::Ui, f32),
) {
    let response = ui.allocate_ui_with_layout(
        egui::vec2(CARD_WIDTH, CARD_HEIGHT),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            add(ui, CARD_WIDTH);
        },
    );
    if selected {
        ui.painter().rect_stroke(
            response.response.rect,
            3.0,
            egui::Stroke::new(2.0, accent),
            egui::StrokeKind::Outside,
        );
    }
    ui.add_space(CARD_GAP - 12.0);
}

/// What a cover card shows when there is no texture yet. A page container gets an
/// optional kind stripe; anything else gets a text label, because a film has no
/// page to use as a cover.
enum CoverFace<'a> {
    Page(Option<Color32>),
    Label(&'a str),
}

/// Paint a cached texture into a card rect, cover-fit, with an optional
/// kind stripe on top.
fn paint_texture(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    tex: &egui::TextureHandle,
    stripe: Option<Color32>,
) {
    let size = tex.size_vec2();
    if size.x <= 0.0 || size.y <= 0.0 {
        return;
    }
    let scale = (rect.width() / size.x).max(rect.height() / size.y);
    let draw = egui::vec2(size.x * scale, size.y * scale);
    let target = egui::Rect::from_center_size(rect.center(), draw);
    ui.painter_at(rect).image(
        tex.id(),
        target,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
    if let Some(colour) = stripe {
        ui.painter_at(rect).rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 4.0)),
            0.0,
            colour,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn cover(
    ui: &mut egui::Ui,
    width: f32,
    key: &str,
    covers: &mut CoverCache,
    posters: &mut PosterCache,
    catalog: &mut Catalog,
    palette: &SkinPalette,
    decor: &theme::DecorOpts,
    face: CoverFace<'_>,
    kind: Option<magpiecraft_core::MediaKind>,
    loc: Lang,
) -> egui::Response {
    let height = width * 1.5;
    // The whole card art is the click target: single click selects into the
    // inspector, double click opens. The title label below reports the same.
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    theme::paint_cover_chrome(ui, rect, palette, decor);
    let (label, stripe) = match face {
        CoverFace::Page(stripe) => (None, stripe),
        CoverFace::Label(label) => (Some(label), None),
    };
    // An imported poster wins over every face: the sweep fills these in the
    // background and cards upgrade from text to art without a rescan.
    if let Some(tex) = posters.texture(key) {
        paint_texture(ui, rect, tex, stripe);
        return response;
    }
    if label.is_some() {
        // Not a page container (a film, a book, a track): queue a poster
        // import and say what the item is until one arrives.
        if !posters.failed(key) {
            posters.request(key);
        }
        let label = label
            .map(str::to_string)
            .unwrap_or_else(|| tl!(loc, "media"));
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(13.0),
            palette.text_dim,
        );
        return response;
    }
    // A page face over a non-page kind (an audio, video, photo or ebook
    // folder whose cover is a track, film, photo or book) has no pages to
    // render: use the poster pipeline instead of failing out of the page
    // pipeline. Comic kinds fall through to the page renderer below.
    if let Some(k) = kind {
        if !k.is_comicish() {
            if !posters.failed(key) {
                posters.request(key);
            }
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                k.as_str(),
                egui::FontId::proportional(13.0),
                palette.text_dim,
            );
            return response;
        }
    }
    if let Some(tex) = covers.texture(key) {
        paint_texture(ui, rect, tex, stripe);
        return response;
    }
    if covers.failed(key) {
        // The libraries overview does not know the kind, so a film, track or
        // photo reaches the page renderer. Try the poster pipeline before
        // giving up.
        if !posters.failed(key) {
            posters.request(key);
        }
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            tl!(loc, "cover unavailable"),
            egui::FontId::proportional(12.0),
            palette.text_dim,
        );
        return response;
    }
    match catalog.cover_source(key) {
        Ok(source) => covers.request(key, source),
        Err(e) => {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                tlf!(loc, "unavailable: {err}", "err" => e.to_string().as_str()),
                egui::FontId::proportional(11.0),
                palette.text_dim,
            );
            return response;
        }
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "...",
        egui::FontId::proportional(18.0),
        palette.text_dim,
    );
    response
}

fn placeholder(
    ui: &mut egui::Ui,
    width: f32,
    palette: &SkinPalette,
    decor: &theme::DecorOpts,
    loc: Lang,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, width * 1.5), egui::Sense::click());
    placeholder_paint(ui, palette, decor, rect, loc);
    response
}

fn placeholder_paint(
    ui: &egui::Ui,
    palette: &SkinPalette,
    decor: &theme::DecorOpts,
    rect: egui::Rect,
    loc: Lang,
) {
    theme::paint_cover_chrome(ui, rect, palette, decor);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        tl!(loc, "folder"),
        egui::FontId::proportional(12.0),
        palette.text_dim,
    );
}

fn card_label(
    ui: &mut egui::Ui,
    title: &str,
    sub: &str,
    kind: Option<magpiecraft_core::MediaKind>,
    palette: &SkinPalette,
) -> egui::Response {
    ui.add_space(3.0);
    // Two lines are reserved for the title so the subtitle lines up across a row.
    let width = ui.available_width().max(40.0);
    let title_response = ui
        .allocate_ui_with_layout(
            egui::vec2(width, 34.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.add(
                    egui::Label::new(egui::RichText::new(title).size(13.5))
                        .wrap()
                        .sense(egui::Sense::click()),
                )
            },
        )
        .inner;
    match kind {
        Some(k) => {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let (dot, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter()
                    .circle_filled(dot.center(), 3.5, palette.kind_color(k));
                ui.label(egui::RichText::new(sub).size(11.5).color(palette.text_dim));
            });
        }
        None => {
            ui.label(egui::RichText::new(sub).size(11.5).color(palette.text_dim));
        }
    }
    title_response
}

#[allow(clippy::too_many_arguments)]
fn search_results(
    ui: &mut egui::Ui,
    search: &SearchView,
    covers: &mut CoverCache,
    posters: &mut PosterCache,
    catalog: &mut Catalog,
    palette: &SkinPalette,
    decor: &theme::DecorOpts,
    selected: Option<&str>,
    nav: &mut Nav,
    loc: Lang,
) {
    let heading = if search.mode == "pillar" {
        let base = tln!(loc, "{n} item", "{n} items", search.count as i64);
        if search.truncated {
            tlf!(loc, "{base} (list capped)", "base" => base.as_str())
        } else {
            base
        }
    } else {
        let base = tln!(loc, "{n} result", "{n} results", search.count as i64);
        if search.truncated {
            tlf!(loc, "{base}+ via {mode}", "base" => base.as_str(), "mode" => search.mode.as_str())
        } else {
            tlf!(loc, "{base} via {mode}", "base" => base.as_str(), "mode" => search.mode.as_str())
        }
    };
    section(ui, palette, &heading);
    if search.mode == "pillar" {
        ui.label(
            egui::RichText::new(&search.query)
                .size(13.0)
                .color(theme::dim_text(ui)),
        );
        ui.add_space(4.0);
    }
    grid(
        ui,
        &search.hits,
        palette.accent,
        selected,
        |hit: &magpiecraft_core::SearchHit| hit.key.as_str(),
        |ui, hit, width| {
            let comicish = hit.kind.is_comicish();
            let art = if comicish {
                cover(
                    ui,
                    width,
                    &hit.key,
                    covers,
                    posters,
                    catalog,
                    palette,
                    decor,
                    CoverFace::Page(Some(palette.kind_color(hit.kind))),
                    Some(hit.kind),
                    loc,
                )
            } else {
                cover(
                    ui,
                    width,
                    &hit.key,
                    covers,
                    posters,
                    catalog,
                    palette,
                    decor,
                    CoverFace::Label(hit.kind.as_str()),
                    Some(hit.kind),
                    loc,
                )
            };
            let library = if hit.where_.is_empty() {
                hit.library.clone()
            } else {
                format!("{} / {}", hit.library, hit.where_)
            };
            let response = card_label(ui, &hit.title, &library, Some(hit.kind), palette);
            if response.double_clicked() || art.double_clicked() {
                *nav = nav_open_for_kind(hit.key.clone(), hit.kind);
            } else if response.clicked() || art.clicked() {
                *nav = Nav::Select(Selection {
                    open: sel_open_for_kind(hit.kind),
                    key: hit.key.clone(),
                    title: hit.title.clone(),
                    subtitle: library,
                    library: Some(hit.library.clone()),
                });
            }
        },
    );
    if search.count == 0 {
        ui.label(
            egui::RichText::new(tl!(
                loc,
                "No matches. Try fewer words, or the substring mode."
            ))
            .color(palette.text_dim),
        );
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn card_geometry_keeps_a_book_aspect() {
        assert!((CARD_WIDTH * 1.5 - 237.0).abs() < 1.0);
    }

    #[test]
    fn filter_is_case_insensitive_and_trims() {
        let home = std::env::temp_dir().join(format!("magpie-browse-{}", std::process::id()));
        let mut catalog = Catalog::open_in_memory(magpiecraft_core::Paths::at(home)).unwrap();
        let (mut state, error) = BrowseState::load(&mut catalog, None);
        assert!(error.is_none());
        state.filter = "  YOTSU ".to_string();
        assert!(state.matches("Yotsuba v01"));
        assert!(!state.matches("Berserk v01"));
        state.filter.clear();
        assert!(state.matches("anything"));
    }

    #[test]
    fn enrichment_filters_match_year_series_and_tags() {
        let home = std::env::temp_dir().join(format!("magpie-enrich-filt-{}", std::process::id()));
        let mut catalog = Catalog::open_in_memory(magpiecraft_core::Paths::at(home)).unwrap();
        let (mut state, _) = BrowseState::load(&mut catalog, None);
        let item = ItemView {
            key: "lib:1|dune.epub".to_string(),
            library_id: 1,
            library: "Books".to_string(),
            rel: "dune.epub".to_string(),
            parent: String::new(),
            name: "dune.epub".to_string(),
            title: "Dune".to_string(),
            kind: MediaKind::Ebook,
            container: magpiecraft_core::ContainerKind::File,
            readable: true,
            size: 1024,
            mtime: 0,
            page_count: None,
            series: None,
            series_id: None,
            volume: None,
            rtl: false,
            page_offset: 0,
            confidence: 1.0,
            needs_review: false,
            comic_info: false,
            classical: None,
            progress: None,
        };
        state.enrichment.insert(
            item.key.clone(),
            ItemEnrichmentSummary {
                year: Some(1965),
                series: Some("Dune Chronicles".to_string()),
                tags: vec!["sci-fi".to_string(), "desert".to_string()],
            },
        );
        state.year_filter = "1965".to_string();
        assert!(state.matches_item(&item));
        state.year_filter = "1984".to_string();
        assert!(!state.matches_item(&item));
        state.year_filter.clear();
        state.series_filter = "chronicles".to_string();
        assert!(state.matches_item(&item));
        state.tag_filter = "SCI".to_string();
        assert!(state.matches_item(&item));
        state.tag_filter = "fantasy".to_string();
        assert!(!state.matches_item(&item));
    }
}
