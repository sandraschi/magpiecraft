//! Plex poster harvest: find the artwork Plex already holds for a file.
//!
//! Read-only throughout. The Plex library database is opened read-only
//! (`SQLITE_OPEN_READ_ONLY`, no lock contention with the running server) and
//! posters are plain files under the Metadata tree. Matching is by exact
//! file path, because Plex indexes the same folders MagpieCraft does.
//!
//! Chain for one file: `media_parts.file` -> `media_items.metadata_item_id`
//! -> `metadata_items` (`user_thumb_url`, `parent_id` walk for episodes) ->
//! `metadata://posters/<name>` -> `Metadata/*/*.bundle/Contents/_combined/posters/<name>`.
//! Preview thumbnails live gzipped in the blobs database; only direct JPEG
//! payloads are used, anything else is skipped with a reason.

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::{ToolError, ToolResult};

/// Selected Plex library fields for one file (read-only database lookup).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlexItemMetadata {
    pub title: Option<String>,
    pub year: Option<i32>,
    pub summary: Option<String>,
    pub rating: Option<f64>,
    pub studio: Option<String>,
    pub content_rating: Option<String>,
}

/// Home of a Plex Media Server installation. `MAGPIECRAFT_PLEX_HOME`
/// overrides; otherwise `%LOCALAPPDATA%\Plex Media Server`.
pub fn plex_home() -> Option<PathBuf> {
    if let Ok(value) = std::env::var("MAGPIECRAFT_PLEX_HOME") {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Plex Media Server"))
}

fn library_db(home: &Path) -> PathBuf {
    home.join("Plug-in Support/Databases/com.plexapp.plugins.library.db")
}

fn blobs_db(home: &Path) -> PathBuf {
    home.join("Plug-in Support/Databases/com.plexapp.plugins.library.blobs.db")
}

fn open_ro(path: &Path) -> ToolResult<Connection> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| ToolError::Failed(path.display().to_string(), e.to_string()))
}

/// Canonical Windows path for cross-database matching: backslashes, and a
/// real root (`E:` -> `E:\`). Old catalogue roots sometimes lack the slash
/// after the drive letter, which still opens files but never matches Plex.
fn canon(path: &str) -> String {
    let mut s = path.replace('/', "\\");
    let b = s.as_bytes();
    if b.len() > 2 && b[1] == b':' && b[2] != b'\\' && b[0].is_ascii_alphabetic() {
        s.insert(2, '\\');
    }
    s
}

/// An open Plex installation: poster file map plus read-only database
/// handles. Built once per sweep or worker, then reused for every file.
pub struct PlexIndex {
    posters: HashMap<String, PathBuf>,
    library: Option<Connection>,
    blobs: Option<Connection>,
}

impl PlexIndex {
    /// Walk the Metadata tree once and open both databases read-only.
    /// Missing pieces stay `None` so every lookup degrades to "not found"
    /// instead of failing the run.
    pub fn open(home: &Path) -> Self {
        let mut posters = HashMap::new();
        let meta = home.join("Metadata");
        if meta.is_dir() {
            collect_posters(&meta, &mut posters);
        }
        let library = open_ro(&library_db(home)).ok();
        let blobs = open_ro(&blobs_db(home)).ok();
        PlexIndex {
            posters,
            library,
            blobs,
        }
    }

    pub fn poster_count(&self) -> usize {
        self.posters.len()
    }

    /// Poster for one absolute file path. Episodes usually carry no poster
    /// of their own, so the `parent_id` chain (episode -> season -> series)
    /// is walked up to four levels for the first `metadata://posters/`
    /// entry. The raw and canonical spellings are both tried against the
    /// parts table.
    pub fn poster_for_file(&self, abs: &Path) -> Option<PathBuf> {
        let conn = self.library.as_ref()?;
        let display = abs.display().to_string();
        let canonical = canon(&display);
        let media_item: Option<i64> = [display.as_str(), canonical.as_str()]
            .iter()
            .filter_map(|p| {
                conn.query_row(
                    "SELECT media_item_id FROM media_parts WHERE file = ?1 LIMIT 1",
                    rusqlite::params![p],
                    |r| r.get(0),
                )
                .ok()
            })
            .next();
        let mut metadata_id: i64 = conn
            .query_row(
                "SELECT metadata_item_id FROM media_items WHERE id = ?1",
                rusqlite::params![media_item?],
                |r| r.get(0),
            )
            .ok()?;
        for _ in 0..4 {
            let row: Option<(Option<String>, Option<i64>)> = conn
                .query_row(
                    "SELECT user_thumb_url, parent_id FROM metadata_items WHERE id = ?1",
                    rusqlite::params![metadata_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .ok();
            let (thumb, parent) = row?;
            if let Some(name) = thumb
                .as_deref()
                .and_then(|t| t.strip_prefix("metadata://posters/"))
                .and_then(|t| t.rsplit('/').next())
                .filter(|n| !n.is_empty())
            {
                if let Some(path) = self.posters.get(name) {
                    return Some(path.clone());
                }
            }
            metadata_id = parent?;
        }
        None
    }

    /// Preview thumbnail for one absolute file path. Plex keeps per-file
    /// preview blobs gzipped; only payloads that gunzip to a JPEG are
    /// returned. Anything else (hash sets, sprite sheets) is skipped.
    pub fn preview_for_file(&self, abs: &Path) -> Option<Vec<u8>> {
        let conn = self.library.as_ref()?;
        let blobs = self.blobs.as_ref()?;
        let display = abs.display().to_string();
        let canonical = canon(&display);
        let part_id: i64 = [display.as_str(), canonical.as_str()]
            .iter()
            .filter_map(|p| {
                conn.query_row(
                    "SELECT id FROM media_parts WHERE file = ?1 LIMIT 1",
                    rusqlite::params![p],
                    |r| r.get(0),
                )
                .ok()
            })
            .next()?;
        let blob: Vec<u8> = blobs
            .query_row(
                "SELECT blob FROM blobs WHERE linked_type = 'media_part' AND linked_id = ?1
                 ORDER BY LENGTH(blob) DESC LIMIT 1",
                rusqlite::params![part_id],
                |r| r.get(0),
            )
            .ok()?;
        if blob.len() > 8 * 1024 * 1024 {
            return None;
        }
        let jpeg = gunzip(&blob)?;
        if is_jpeg(&jpeg) {
            Some(jpeg)
        } else {
            None
        }
    }

    /// Plex titles and tags for one absolute file path (no poster walk).
    pub fn metadata_for_file(&self, abs: &Path) -> Option<PlexItemMetadata> {
        let conn = self.library.as_ref()?;
        let metadata_id = self.metadata_id_for_file(abs)?;
        conn.query_row(
            "SELECT title, year, summary, rating, studio, content_rating
             FROM metadata_items WHERE id = ?1",
            rusqlite::params![metadata_id],
            |r| {
                Ok(PlexItemMetadata {
                    title: r.get(0)?,
                    year: r.get(1)?,
                    summary: r.get(2)?,
                    rating: r.get(3)?,
                    studio: r.get(4)?,
                    content_rating: r.get(5)?,
                })
            },
        )
        .ok()
    }

    fn metadata_id_for_file(&self, abs: &Path) -> Option<i64> {
        let conn = self.library.as_ref()?;
        let display = abs.display().to_string();
        let canonical = canon(&display);
        let media_item: Option<i64> = [display.as_str(), canonical.as_str()]
            .iter()
            .filter_map(|p| {
                conn.query_row(
                    "SELECT media_item_id FROM media_parts WHERE file = ?1 LIMIT 1",
                    rusqlite::params![p],
                    |r| r.get(0),
                )
                .ok()
            })
            .next();
        conn.query_row(
            "SELECT metadata_item_id FROM media_items WHERE id = ?1",
            rusqlite::params![media_item?],
            |r| r.get(0),
        )
        .ok()
    }
}

/// Recursively map poster file name -> full path for every
/// `Contents/_combined/posters/<name>` file under the Metadata tree.
fn collect_posters(dir: &Path, out: &mut HashMap<String, PathBuf>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let is_posters = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                == Some("_combined")
                && path.file_name().and_then(|n| n.to_str()) == Some("posters");
            if is_posters {
                if let Ok(files) = std::fs::read_dir(&path) {
                    for file in files.flatten() {
                        let p = file.path();
                        if p.is_file() {
                            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                                out.entry(name.to_string()).or_insert(p);
                            }
                        }
                    }
                }
            } else {
                collect_posters(&path, out);
            }
        }
    }
}

fn gunzip(data: &[u8]) -> Option<Vec<u8>> {
    use flate2::read::GzDecoder;
    use std::io::Read as _;
    let mut decoder = GzDecoder::new(data);
    let mut out = Vec::new();
    decoder.read_to_end(&mut out).ok()?;
    Some(out)
}

/// JPEG magic: FFD8FF.
pub fn is_jpeg(data: &[u8]) -> bool {
    data.len() > 3 && data[0] == 0xFF && data[1] == 0xD8 && data[2] == 0xFF
}

/// Sidecar posters sitting beside the file. First existing file wins:
/// `poster.jpg`, `folder.jpg`, `<stem>.jpg` and their `.jpeg` twins.
pub fn sidecar_for(abs_file: &Path) -> Option<PathBuf> {
    let dir = abs_file.parent()?;
    let mut     names: Vec<String> = vec![
        "cover.jpg".to_string(),
        "cover.jpeg".to_string(),
        "cover.png".to_string(),
        "poster.jpg".to_string(),
        "poster.jpeg".to_string(),
        "folder.jpg".to_string(),
        "folder.jpeg".to_string(),
    ];
    if let Some(stem) = abs_file.file_stem().and_then(|s| s.to_str()) {
        names.push(format!("{stem}.jpg"));
        names.push(format!("{stem}.jpeg"));
        names.push(format!("{stem}-poster.jpg"));
    }
    names.iter().map(|n| dir.join(n)).find(|p| p.is_file())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use std::io::Write as _;

    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "magpie-plex-{}-{}-{}",
            name,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn fixture_home() -> PathBuf {
        let home = tmp("home");
        let db_dir = home.join("Plug-in Support/Databases");
        std::fs::create_dir_all(&db_dir).unwrap();
        let db_path = db_dir.join("com.plexapp.plugins.library.db");
        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE media_parts (id INTEGER PRIMARY KEY, media_item_id integer, file varchar(255));
             CREATE TABLE media_items (id INTEGER PRIMARY KEY, metadata_item_id integer);
             CREATE TABLE metadata_items (id INTEGER PRIMARY KEY, parent_id integer, user_thumb_url varchar(255));
             INSERT INTO metadata_items (id, parent_id, user_thumb_url) VALUES (7, NULL, 'metadata://posters/test_agent_abc123');
             INSERT INTO metadata_items (id, parent_id, user_thumb_url) VALUES (8, 7, NULL);
             INSERT INTO media_items (id, metadata_item_id) VALUES (9, 8);
             INSERT INTO media_parts (id, media_item_id, file) VALUES (10, 9, 'E:\\Films\\Show\\ep01.mkv');",
        )
        .unwrap();
        drop(conn);
        let poster_dir = home.join("Metadata/Movies/0/deadbeef.bundle/Contents/_combined/posters");
        std::fs::create_dir_all(&poster_dir).unwrap();
        let mut f = std::fs::File::create(poster_dir.join("test_agent_abc123")).unwrap();
        f.write_all(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10]).unwrap();
        home
    }

    #[test]
    fn canon_repairs_drive_relative_roots() {
        assert_eq!(canon("E:\\Films\\x.mkv"), "E:\\Films\\x.mkv");
        assert_eq!(canon("E:/Films/x.mkv"), "E:\\Films\\x.mkv");
        assert_eq!(canon("E:Films\\x.mkv"), "E:\\Films\\x.mkv");
        assert_eq!(canon("//server/share/x.mkv"), "\\\\server\\share\\x.mkv");
    }

    #[test]
    fn bundle_poster_matches_by_exact_path_with_series_fallback() {
        let home = fixture_home();
        let index = PlexIndex::open(&home);
        assert_eq!(index.poster_count(), 1);
        let found = index.poster_for_file(Path::new("E:\\Films\\Show\\ep01.mkv"));
        assert!(found.is_some());
        // Forward slashes work too.
        let flipped = index.poster_for_file(Path::new("E:/Films/Show/ep01.mkv"));
        assert_eq!(found, flipped);
        // So does the old drive-relative spelling some roots still carry.
        let relative = index.poster_for_file(Path::new("E:Films/Show/ep01.mkv"));
        assert_eq!(found, relative);
        // Unknown files come back empty, never fatal.
        assert!(index
            .poster_for_file(Path::new("E:\\Nope\\x.mkv"))
            .is_none());
        drop(index);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn missing_home_opens_empty_and_never_fails() {
        let index = PlexIndex::open(Path::new("Z:/no-such-plex-home"));
        assert_eq!(index.poster_count(), 0);
        assert!(index.poster_for_file(Path::new("E:\\x.mkv")).is_none());
        assert!(index.preview_for_file(Path::new("E:\\x.mkv")).is_none());
    }

    #[test]
    fn sidecars_prefer_poster_jpg() {
        let dir = tmp("sidecar");
        std::fs::write(dir.join("film.mkv"), b"x").unwrap();
        std::fs::write(dir.join("folder.jpg"), b"y").unwrap();
        std::fs::write(dir.join("poster.jpg"), b"z").unwrap();
        let found = sidecar_for(&dir.join("film.mkv")).unwrap();
        assert_eq!(found.file_name().unwrap(), "poster.jpg");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn jpeg_sniff_rejects_text() {
        assert!(is_jpeg(&[0xFF, 0xD8, 0xFF, 0xE0]));
        assert!(!is_jpeg(b"1276838408,1275593240"));
        assert!(!is_jpeg(&[]));
    }
}
