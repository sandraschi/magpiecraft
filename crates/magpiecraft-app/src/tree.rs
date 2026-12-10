//! Left sidebar: drive and folder hierarchy.
//!
//! Libraries group under their drive letter (parsed from the root path, so
//! `L:\Multimedia Files\Comics` hangs under `L:`). Folders load lazily on a
//! background thread via `browse_sidebar` so expanding a huge anime folder does
//! not block the UI. Single click navigates and selects; the inspector shows
//! whatever was selected last.

use crate::library::{SelOpen, Selection};
use egui::Ui;
use magpiecraft_core::i18n::Lang;
use magpiecraft_core::{BrowseView, Catalog, FolderView, ItemView, Library};
use std::collections::{HashMap, HashSet};

/// At most this many rows render under one tree node per page. An anime
/// folder with 10,000 subfolders pages through 100 at a time instead of
/// freezing the sidebar; the filter narrows it further.
const TREE_PAGE_SIZE: usize = 100;

/// All per-node sidebar state in one place: expansion, cached browse views,
/// errors, page index, filter text and sort direction, keyed by node key.
#[derive(Default)]
pub struct TreeUi {
    pub expanded: HashMap<String, bool>,
    pub kids: HashMap<String, BrowseView>,
    pub errors: HashMap<String, String>,
    pub page: HashMap<String, usize>,
    pub filter: HashMap<String, String>,
    pub sort_desc: HashMap<String, bool>,
    /// Keys currently being loaded off the UI thread.
    pub browse_pending: HashSet<String>,
    /// Keys queued for the app to start loading after this frame's tree paint.
    pub browse_queue: Vec<String>,
}

/// What the tree wants the app to do after a click.
pub enum TreeOut {
    None,
    Open {
        key: Option<String>,
        select: Selection,
    },
    /// Select without navigating: leaf items have no children, so the grid
    /// stays where it is and the inspector shows the item.
    Select(Selection),
}

/// Expand every drive and library row (screenshot automation).
pub fn expand_all_libraries(tree: &mut TreeUi, libraries: &[Library]) {
    let mut groups: HashMap<String, Vec<&Library>> = HashMap::new();
    for lib in libraries {
        groups.entry(drive_of(&lib.root)).or_default().push(lib);
    }
    for (drive, libs) in &groups {
        tree.expanded.insert(format!("drive:{drive}"), true);
        for lib in libs {
            tree.expanded.insert(lib.key.clone(), true);
        }
    }
}

fn drive_of(root: &str) -> String {
    let mut chars = root.chars();
    match (chars.next(), chars.next()) {
        (Some(letter), Some(':')) if letter.is_ascii_alphabetic() => {
            format!("{}:", letter.to_ascii_uppercase())
        }
        _ => "Other drives".to_string(),
    }
}

/// Shorten a tree label with an ellipsis so long file names cannot paint
/// past the sidebar into the browser area. Width is approximated at 7 px
/// per glyph; CJK-heavy names truncate earlier rather than spilling.
pub fn truncate_leaf_label(text: &str, width: f32) -> String {
    let max_chars = ((width / 7.0) as usize).max(8);
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let keep = max_chars.saturating_sub(1);
    let head: String = text.chars().take(keep).collect();
    format!("{head}…")
}

/// Strip a redundant parent prefix from a child label (`Rachmaninov - Concerto` -> `Concerto`).
pub fn scrub_child_label(parent_name: &str, raw: &str) -> String {
    let parent = parent_name.trim();
    if parent.is_empty() {
        return raw.to_string();
    }
    for sep in [" - ", "- ", " -"] {
        let pref = format!("{parent}{sep}");
        // get() instead of slicing: a byte length can end inside a multibyte char.
        if let (Some(head), Some(rest)) = (raw.get(..pref.len()), raw.get(pref.len()..)) {
            if head.eq_ignore_ascii_case(&pref) {
                return rest.trim_start().to_string();
            }
        }
    }
    raw.to_string()
}

fn empty_view() -> BrowseView {
    BrowseView {
        kind: None,
        library: None,
        mature: false,
        crumbs: Vec::new(),
        folders: Vec::new(),
        items: Vec::new(),
        total_folders: 0,
        total_items: 0,
    }
}

fn request_browse(
    tree: &mut TreeUi,
    parent_key: &str,
    ui: &mut Ui,
    palette: &crate::skins::SkinPalette,
    loc: Lang,
) {
    if !tree.browse_pending.contains(parent_key) {
        tree.browse_pending.insert(parent_key.to_string());
        tree.browse_queue.push(parent_key.to_string());
    }
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(
            egui::RichText::new(tl!(loc, "Loading..."))
                .small()
                .color(palette.text_dim),
        );
    });
}

fn tree_selectable_label(
    ui: &mut Ui,
    palette: &crate::skins::SkinPalette,
    text: &str,
    selected: bool,
    label_width: f32,
    accent: bool,
) -> bool {
    let width = label_width.max(48.0);
    ui.scope(|ui| {
        ui.set_width(width);
        let mut rich = egui::RichText::new(text).small();
        if accent {
            rich = rich.strong().color(palette.accent);
        }
        ui.selectable_label(selected, rich).clicked()
    })
    .inner
}

/// Draw the tree. Returns navigation/selection for clicks. The `tree`
/// state persists across frames; `kids`/`errors` are cleared on every
/// refresh. Whole browse views are cached so a node shows both subfolders
/// and leaf items (volumes are items, and a comics library is almost all
/// volumes). Long nodes page (100 rows), filter by name and sort A-Z/Z-A.
#[allow(clippy::too_many_arguments)] // one node view: ui, skin, engine, state, keys, locale
pub fn show_tree(
    ui: &mut Ui,
    palette: &crate::skins::SkinPalette,
    catalog: &Catalog,
    libraries: &[Library],
    tree: &mut TreeUi,
    browse_key: &Option<String>,
    selected_key: Option<&str>,
    loc: Lang,
) -> TreeOut {
    let mut out = TreeOut::None;

    // Group libraries under their drive letter first, so the header buttons
    // can expand or collapse every known drive and library in one click.
    let mut groups: HashMap<String, Vec<&Library>> = HashMap::new();
    for lib in libraries {
        groups.entry(drive_of(&lib.root)).or_default().push(lib);
    }
    let mut drives: Vec<String> = groups.keys().cloned().collect();
    drives.sort();
    for drive in &mut drives {
        if let Some(libs) = groups.get_mut(drive) {
            libs.sort_by(|a, b| a.name.cmp(&b.name));
        }
    }

    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(tl!(loc, "Library")).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button(tl!(loc, "Collapse all")).clicked() {
                tree.expanded.clear();
                for drive in &drives {
                    tree.expanded.insert(format!("drive:{drive}"), false);
                }
                tree.kids.clear();
            }
            if ui.small_button(tl!(loc, "Expand all")).clicked() {
                for drive in &drives {
                    tree.expanded.insert(format!("drive:{drive}"), true);
                    if let Some(libs) = groups.get(drive) {
                        for lib in libs {
                            tree.expanded.insert(lib.key.clone(), true);
                        }
                    }
                }
            }
        });
    });
    let libs_word = tln!(loc, "{n} library", "{n} libraries", libraries.len() as i64);
    let drives_word = tln!(loc, "{n} drive", "{n} drives", drives.len() as i64);
    ui.label(
        egui::RichText::new(tlf!(loc, "{libs} on {drives}", "libs" => libs_word.as_str(), "drives" => drives_word.as_str()))
        .small()
        .color(palette.text_dim),
    );
    ui.add_space(2.0);

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for drive in &drives {
                let libs = match groups.get(drive) {
                    Some(l) => l,
                    None => continue,
                };
                let dkey = format!("drive:{drive}");
                let dexpanded = *tree.expanded.get(&dkey).unwrap_or(&true);
                ui.horizontal(|ui| {
                    let glyph = if dexpanded { "v" } else { ">" };
                    if ui.small_button(glyph).clicked() {
                        tree.expanded.insert(dkey.clone(), !dexpanded);
                    }
                    ui.label(
                        egui::RichText::new(tlf!(
                            loc,
                            "{drive}  ({libs})",
                            "drive" => drive.as_str(),
                            "libs" => tln!(loc, "{n} library", "{n} libraries", libs.len() as i64).as_str()
                        ))
                        .small()
                        .color(palette.text_dim),
                    );
                });
                if !dexpanded {
                    continue;
                }
                ui.indent(format!("indent-{drive}"), |ui| {
                    for lib in libs {
                        let lexpanded = *tree.expanded.get(&lib.key).unwrap_or(&false);
                        let is_current = browse_key.as_deref() == Some(lib.key.as_str());
                        let online = std::path::Path::new(&lib.root).is_dir();
                        ui.horizontal(|ui| {
                            let glyph = if lexpanded { "v" } else { ">" };
                            if ui.small_button(glyph).clicked() {
                                let now = !*tree.expanded.get(&lib.key).unwrap_or(&false);
                                tree.expanded.insert(lib.key.clone(), now);
                            }
                            let row_w = (ui.max_rect().width() - 28.0).max(80.0);
                            if tree_selectable_label(
                                ui,
                                palette,
                                &lib.name,
                                selected_key == Some(lib.key.as_str()),
                                row_w,
                                is_current,
                            ) {
                                out = TreeOut::Open {
                                    key: Some(lib.key.clone()),
                                    select: Selection {
                                        open: SelOpen::Folder,
                                        key: lib.key.clone(),
                                        title: lib.name.clone(),
                                        subtitle: lib.root.clone(),
                                        library: Some(lib.name.clone()),
                                    },
                                };
                            }
                            if !online {
                                ui.label(
                                    egui::RichText::new(tl!(loc, "offline"))
                                        .size(11.0)
                                        .color(palette.accent),
                                );
                            }
                        });
                        if *tree.expanded.get(&lib.key).unwrap_or(&false) {
                            ui.indent(format!("indent-{}", lib.key), |ui| {
                                if let Some(err) = tree.errors.get(&lib.key).cloned() {
                                    ui.label(
                                        egui::RichText::new(tlf!(
                                            loc,
                                            "cannot list {path}: {err}",
                                            "path" => lib.root.as_str(),
                                            "err" => err.as_str()
                                        ))
                                        .size(12.0)
                                        .color(palette.accent),
                                    );
                                }
                                match show_kids(
                                    ui,
                                    palette,
                                    catalog,
                                    tree,
                                    &lib.key,
                                    Some(&lib.name),
                                    browse_key,
                                    selected_key,
                                    loc,
                                ) {
                                    TreeOut::None => {}
                                    other => out = other,
                                }
                            });
                        }
                    }
                });
            }
        });
    out
}

#[allow(clippy::too_many_arguments)] // recursive egui view over one node's children
fn show_kids(
    ui: &mut Ui,
    palette: &crate::skins::SkinPalette,
    _catalog: &Catalog,
    tree: &mut TreeUi,
    parent_key: &str,
    parent_display: Option<&str>,
    browse_key: &Option<String>,
    selected_key: Option<&str>,
    loc: Lang,
) -> TreeOut {
    let mut out = TreeOut::None;
    if !tree.kids.contains_key(parent_key) {
        request_browse(tree, parent_key, ui, palette, loc);
        return out;
    }
    if let Some(err) = tree.errors.get(parent_key).cloned() {
        ui.label(
            egui::RichText::new(tlf!(loc, "cannot list: {err}", "err" => err.as_str()))
                .size(12.0)
                .color(palette.accent),
        );
    }
    let view = tree
        .kids
        .get(parent_key)
        .cloned()
        .unwrap_or_else(empty_view);
    if view.folders.is_empty() && view.items.is_empty() {
        if !tree.errors.contains_key(parent_key) {
            ui.label(
                egui::RichText::new(tl!(loc, "empty"))
                    .small()
                    .color(palette.text_dim),
            );
        }
        return out;
    }
    // Filter and sort row. One text field per node, so the widget id
    // carries the node key; changing either resets to the first page.
    let mut reset_page = false;
    ui.horizontal(|ui| {
        let field = tree.filter.entry(parent_key.to_string()).or_default();
        let filter_w = (ui.max_rect().width() - 56.0).max(60.0);
        if ui
            .add(
                egui::TextEdit::singleline(field)
                    .desired_width(filter_w)
                    .hint_text(tl!(loc, "filter..."))
                    .id_source(format!("tree-filter-{parent_key}")),
            )
            .changed()
        {
            reset_page = true;
        }
        let desc = tree
            .sort_desc
            .entry(parent_key.to_string())
            .or_insert(false);
        if ui.small_button(if *desc { "Z-A" } else { "A-Z" }).clicked() {
            *desc = !*desc;
            reset_page = true;
        }
    });
    if reset_page {
        tree.page.insert(parent_key.to_string(), 0);
    }
    let raw = tree
        .filter
        .get(parent_key)
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let needle = raw.to_lowercase();
    let desc = *tree.sort_desc.get(parent_key).unwrap_or(&false);
    let mut folders: Vec<&FolderView> = view
        .folders
        .iter()
        .filter(|f| needle.is_empty() || f.name.to_lowercase().contains(&needle))
        .collect();
    folders.sort_by_key(|a| a.name.to_lowercase());
    let mut items: Vec<&ItemView> = view
        .items
        .iter()
        .filter(|i| {
            needle.is_empty()
                || i.title.to_lowercase().contains(&needle)
                || i.name.to_lowercase().contains(&needle)
        })
        .collect();
    items.sort_by_key(|a| a.title.to_lowercase());
    if desc {
        folders.reverse();
        items.reverse();
    }
    let total = folders.len() + items.len();
    if total == 0 {
        ui.label(
            egui::RichText::new(tlf!(loc, "no match for \"{raw}\"", "raw" => raw.as_str()))
                .small()
                .color(palette.text_dim),
        );
        return out;
    }
    let pages = total.div_ceil(TREE_PAGE_SIZE);
    let cur = tree
        .page
        .get(parent_key)
        .copied()
        .unwrap_or(0)
        .min(pages.saturating_sub(1));
    let start = cur * TREE_PAGE_SIZE;
    let end = (start + TREE_PAGE_SIZE).min(total);
    let fcount = folders.len();
    let (f_lo, f_hi) = (start.min(fcount), end.min(fcount));
    let (i_lo, i_hi) = (start.saturating_sub(fcount), end.saturating_sub(fcount));
    let scrub_parent = parent_display.unwrap_or("");
    for folder in &folders[f_lo..f_hi] {
        let fkey = folder.key.clone();
        let fexpanded = *tree.expanded.get(&fkey).unwrap_or(&false);
        let is_current = browse_key.as_deref() == Some(fkey.as_str());
        let row_w = (ui.max_rect().width() - 28.0).max(48.0);
        let folder_label =
            truncate_leaf_label(&scrub_child_label(scrub_parent, &folder.name), row_w);
        ui.horizontal(|ui| {
            let glyph = if fexpanded { "v" } else { ">" };
            if ui.small_button(glyph).clicked() {
                tree.expanded.insert(fkey.clone(), !fexpanded);
            }
            let row_w = (ui.max_rect().width() - 28.0).max(48.0);
            if tree_selectable_label(
                ui,
                palette,
                &folder_label,
                selected_key == Some(fkey.as_str()),
                row_w,
                is_current,
            ) {
                out = TreeOut::Open {
                    key: Some(fkey.clone()),
                    select: Selection {
                        open: SelOpen::Folder,
                        key: fkey.clone(),
                        title: folder.name.clone(),
                        subtitle: if folder.items > 0 {
                            tln!(loc, "{n} item", "{n} items", folder.items as i64)
                        } else {
                            tl!(loc, "folder").to_string()
                        },
                        library: None,
                    },
                };
            }
        });
        if *tree.expanded.get(&fkey).unwrap_or(&false) {
            ui.indent(format!("indent-{fkey}"), |ui| {
                match show_kids(
                    ui,
                    palette,
                    _catalog,
                    tree,
                    &fkey,
                    Some(&folder.name),
                    browse_key,
                    selected_key,
                    loc,
                ) {
                    TreeOut::None => {}
                    other => out = other,
                }
            });
        }
    }
    for item in &items[i_lo..i_hi] {
        let open = if item.kind.is_comicish() {
            SelOpen::Read
        } else {
            SelOpen::Launch
        };
        // The label carries the name; a "-" bullet used to sit in front of it
        // and read as a leftover separator once the parent prefix was
        // stripped, so leaves now start flush with a small fixed indent that
        // keeps them aligned with the folder rows above.
        let item_label = scrub_child_label(scrub_parent, &item.title);
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            let row_w = (ui.max_rect().width() - 28.0).max(48.0);
            if tree_selectable_label(
                ui,
                palette,
                &item_label,
                selected_key == Some(item.key.as_str()),
                row_w,
                false,
            ) {
                out = TreeOut::Select(Selection {
                    open,
                    key: item.key.clone(),
                    title: item.title.clone(),
                    subtitle: item.kind.as_str().to_string(),
                    library: None,
                });
            }
        });
    }
    if pages > 1 {
        let mut next = cur;
        ui.horizontal(|ui| {
            if ui.small_button("<").clicked() {
                next = next.saturating_sub(1);
            }
            ui.label(
                egui::RichText::new(tlf!(
                    loc,
                    "{start}-{end} of {total}",
                    "start" => (start + 1).to_string().as_str(),
                    "end" => end.to_string().as_str(),
                    "total" => total.to_string().as_str()
                ))
                .small()
                .color(palette.text_dim),
            );
            if ui.small_button(">").clicked() {
                next = (next + 1).min(pages - 1);
            }
        });
        tree.page.insert(parent_key.to_string(), next);
    } else {
        tree.page.insert(parent_key.to_string(), cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::scrub_child_label;

    #[test]
    fn scrub_prefix_case_insensitive() {
        assert_eq!(
            scrub_child_label("Rachmaninov", "rachmaninov - Piano Concerto No. 2"),
            "Piano Concerto No. 2"
        );
    }

    #[test]
    fn scrub_never_splits_a_multibyte_character() {
        // Byte slicing used to panic here: the prefix length ends inside a kana.
        assert_eq!(scrub_child_label("Anime", "アニメ - x"), "アニメ - x");
        assert_eq!(scrub_child_label("ab", "aé - x"), "aé - x");
        assert_eq!(scrub_child_label("Café", "café - Menu"), "Menu");
    }

    #[test]
    fn scrub_leaves_unrelated_names() {
        assert_eq!(
            scrub_child_label("Anime", "Other - Show Title"),
            "Other - Show Title"
        );
    }
}
