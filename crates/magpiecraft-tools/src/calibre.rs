//! Calibre on-disk layout: `cover.jpg`, `metadata.opf`, and read-only `metadata.db`.
//!
//! Every access is read-only. MagpieCraft never writes to Calibre libraries.

use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};

/// JPEG/PNG cover sitting next to the book (Calibre convention).
pub fn cover_for(abs_file: &Path) -> Option<PathBuf> {
    let dir = abs_file.parent()?;
    for name in ["cover.jpg", "cover.jpeg", "cover.png"] {
        let p = dir.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// `metadata.opf` in the same folder as the book, when present.
pub fn opf_path_for(abs_file: &Path) -> Option<PathBuf> {
    let dir = abs_file.parent()?;
    let opf = dir.join("metadata.opf");
    if opf.is_file() {
        Some(opf)
    } else {
        None
    }
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct CalibreOpf {
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub publisher: Option<String>,
    pub published: Option<String>,
    pub language: Option<String>,
    pub description: Option<String>,
    pub subjects: Vec<String>,
    pub identifiers: Vec<String>,
    pub series: Option<String>,
    pub series_index: Option<String>,
}

/// Parse Dublin Core and a few Calibre `meta` tags from an OPF file.
pub fn read_opf(path: &Path) -> Result<CalibreOpf, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut out = CalibreOpf::default();
    out.title = dc_first(&text, "title");
    out.authors = dc_all(&text, "creator");
    out.publisher = dc_first(&text, "publisher");
    out.published = dc_first(&text, "date");
    out.language = dc_first(&text, "language");
    out.description = dc_first(&text, "description").map(|s| collapse_ws(&s));
    out.subjects = dc_all(&text, "subject");
    out.identifiers = dc_all(&text, "identifier");
    out.series = meta_content(&text, "calibre:series");
    out.series_index = meta_content(&text, "calibre:series_index");
    Ok(out)
}

fn dc_first(xml: &str, local: &str) -> Option<String> {
    dc_all(xml, local).into_iter().next()
}

fn dc_all(xml: &str, local: &str) -> Vec<String> {
    let open = format!("<dc:{local}");
    let close = format!("</dc:{local}>");
    let mut out = Vec::new();
    let lower = xml.to_ascii_lowercase();
    let mut search_from = 0usize;
    while let Some(start) = lower[search_from..].find(&open) {
        let abs = search_from + start;
        let after_open = xml[abs..].find('>').map(|i| abs + i + 1).unwrap_or(abs);
        if let Some(end_rel) = lower[after_open..].find(&close) {
            let body = xml[after_open..after_open + end_rel].trim();
            if !body.is_empty() {
                out.push(decode_entities(body));
            }
            search_from = after_open + end_rel + close.len();
        } else {
            break;
        }
    }
    out
}

fn meta_content(xml: &str, name: &str) -> Option<String> {
    let needle = format!("name=\"{name}\"");
    let lower = xml.to_ascii_lowercase();
    let idx = lower.find(&needle.to_ascii_lowercase())?;
    let slice = &xml[idx..];
    let content_key = "content=\"";
    let start = slice.find(content_key)? + content_key.len();
    let rest = &slice[start..];
    let end = rest.find('"')?;
    Some(decode_entities(&rest[..end]))
}

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

/// Calibre content-library folders that contain `metadata.db`.
pub fn discover_library_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(raw) = std::env::var("MAGPIECRAFT_CALIBRE_LIBRARY") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            push_library_root(&mut out, PathBuf::from(trimmed));
        }
    }
    if let Ok(raw) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        push_library_root(&mut out, PathBuf::from(raw).join("Calibre Library"));
    }
    out.sort_by(|a, b| a.display().to_string().cmp(&b.display().to_string()));
    out.dedup();
    out
}

fn push_library_root(out: &mut Vec<PathBuf>, root: PathBuf) {
    if root.join("metadata.db").is_file() {
        out.push(root);
    }
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct CalibreDbMeta {
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub publisher: Option<String>,
    pub published: Option<String>,
    pub description: Option<String>,
    pub series_index: Option<String>,
}

/// Read-only index of one Calibre library for path-prefix matching.
pub struct CalibreLibraryIndex {
    root: PathBuf,
    prefixes: Vec<(PathBuf, i64)>,
    conn: Connection,
}

impl CalibreLibraryIndex {
    /// Opens `metadata.db` read-only and never locks Calibre for write.
    pub fn open(root: &Path) -> Result<Self, String> {
        let db = root.join("metadata.db");
        let conn = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e| e.to_string())?;
        let mut prefixes = Vec::new();
        {
            let mut stmt = conn
                .prepare("SELECT id, path FROM books")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
                .map_err(|e| e.to_string())?;
            for row in rows {
                let (id, rel) = row.map_err(|e| e.to_string())?;
                let folder = root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
                prefixes.push((folder, id));
            }
        }
        prefixes.sort_by(|a, b| b.0.as_os_str().len().cmp(&a.0.as_os_str().len()));
        Ok(CalibreLibraryIndex {
            root: root.to_path_buf(),
            prefixes,
            conn,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Metadata for an absolute file path when it lives under a Calibre book folder.
    pub fn meta_for_abs(&self, abs: &Path) -> Option<CalibreDbMeta> {
        let book_id = self
            .prefixes
            .iter()
            .find(|(folder, _)| abs.starts_with(folder))
            .map(|(_, id)| *id)?;
        self.fetch_book(book_id).ok()
    }

    fn fetch_book(&self, book_id: i64) -> Result<CalibreDbMeta, String> {
        let row: (
            Option<String>,
            Option<String>,
            Option<f64>,
            Option<String>,
            Option<String>,
            Option<String>,
        ) = self
            .conn
            .query_row(
                "SELECT title, author_sort, series_index, pubdate, publisher, comments
                     FROM books WHERE id = ?1",
                rusqlite::params![book_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                },
            )
            .map_err(|e| e.to_string())?;
        let authors = row
            .1
            .as_deref()
            .map(|s| {
                s.split(" & ")
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        Ok(CalibreDbMeta {
            title: row.0,
            authors,
            publisher: row.4,
            published: row.3,
            description: row.5,
            series_index: row.2.map(|n| {
                if (n - n.round()).abs() < f64::EPSILON {
                    format!("{}", n.round() as i64)
                } else {
                    format!("{n:.2}")
                }
            }),
        })
    }
}

pub fn opf_to_db_shape(opf: &CalibreOpf) -> CalibreDbMeta {
    CalibreDbMeta {
        title: opf.title.clone(),
        authors: opf.authors.clone(),
        publisher: opf.publisher.clone(),
        published: opf.published.clone(),
        description: opf.description.clone(),
        series_index: opf.series_index.clone(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    fn tmp() -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "magpie-calibre-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn cover_and_opf_resolve_beside_the_book() {
        let dir = tmp();
        std::fs::write(dir.join("cover.jpg"), b"x").unwrap();
        let book = dir.join("Book.epub");
        std::fs::write(&book, b"epub").unwrap();
        assert!(cover_for(&book).unwrap().ends_with("cover.jpg"));
        let opf = dir.join("metadata.opf");
        std::fs::write(
            &opf,
            r#"<?xml version="1.0"?><package><metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
            <dc:title>Test Title</dc:title>
            <dc:creator>Ada Author</dc:creator>
            <meta name="calibre:series" content="Saga"/>
            </metadata></package>"#,
        )
        .unwrap();
        assert_eq!(opf_path_for(&book).unwrap(), opf);
        let parsed = read_opf(&opf).unwrap();
        assert_eq!(parsed.title.as_deref(), Some("Test Title"));
        assert_eq!(parsed.authors, vec!["Ada Author".to_string()]);
        assert_eq!(parsed.series.as_deref(), Some("Saga"));
    }
}
