//! Media path normalization (Windows drive-relative roots).
//!
//! On Windows, `E:Anime` is drive-relative, not `E:\Anime`. The catalogue can
//! still `is_file()` it in the parent process, but a spawned VLC child does not
//! resolve the same string to your library on E:.

use crate::error::{MagpieError, MagpieResult};
use std::path::{Path, PathBuf};

/// Fix `E:folder` to `E:\folder` on Windows. No-op elsewhere and for proper roots.
pub fn fix_windows_drive_prefix(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let s = path.as_os_str().to_string_lossy();
        let b = s.as_bytes();
        if b.len() >= 3
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && b[2] != b'\\'
            && b[2] != b'/'
        {
            let mut out = String::with_capacity(s.len() + 1);
            out.push(b[0] as char);
            out.push(':');
            out.push('\\');
            out.push_str(&s[2..]);
            return PathBuf::from(out);
        }
    }
    path.to_path_buf()
}

/// Windows `canonicalize` returns a `\\?\` verbatim path. VLC and some other
/// players treat that like a URI and percent-encode spaces (`%20`) instead of
/// opening the real file. Strip the prefix before handoff.
#[cfg(windows)]
pub fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    let s = path.as_os_str().to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        return PathBuf::from(rest);
    }
    path.to_path_buf()
}

#[cfg(not(windows))]
pub fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    path.to_path_buf()
}

fn decode_path_component(component: &str) -> String {
    if !component.bytes().any(|b| b == b'%') {
        return component.to_string();
    }
    let mut out = Vec::with_capacity(component.len());
    let bytes = component.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Best-effort absolute path for handing a file to another program.
pub fn normalize_media_path(path: &Path) -> PathBuf {
    let fixed = fix_windows_drive_prefix(path);
    let canon = std::fs::canonicalize(&fixed).unwrap_or(fixed);
    strip_verbatim_prefix(&canon)
}

/// Text to persist for a library root after normalization.
pub fn normalize_library_root(root: &str) -> String {
    let trimmed = root.trim();
    let fixed = fix_windows_drive_prefix(Path::new(trimmed));
    if fixed.is_dir() {
        std::fs::canonicalize(&fixed)
            .map(|p| strip_verbatim_prefix(&p).display().to_string())
            .unwrap_or_else(|_| fixed.display().to_string())
    } else {
        fixed.display().to_string()
    }
}

/// Join a library root and a catalogue-relative path (slash or backslash).
pub fn library_path(root: &str, rel: &str) -> PathBuf {
    let mut p = fix_windows_drive_prefix(Path::new(root.trim()));
    for part in rel.split(['/', '\\']).filter(|s| !s.is_empty()) {
        p.push(decode_path_component(part));
    }
    p
}

/// Resolved absolute path for one item file on disk.
pub fn item_file_path(root: &str, rel: &str) -> MagpieResult<PathBuf> {
    let path = library_path(root, rel);
    if path.is_file() {
        return Ok(normalize_media_path(&path));
    }
    Err(MagpieError::not_found(format!(
        "{} is not on disk",
        path.display()
    )))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    #[cfg(windows)]
    fn strip_verbatim_prefix_removes_extended_prefix() {
        let raw = PathBuf::from(r"\\?\E:\Multimedia Files\Anime\ep.mkv");
        let stripped = strip_verbatim_prefix(&raw);
        assert_eq!(
            stripped.to_string_lossy(),
            r"E:\Multimedia Files\Anime\ep.mkv"
        );
    }

    #[test]
    fn decode_path_component_turns_percent_twenty_into_space() {
        assert_eq!(decode_path_component("My%20Show"), "My Show");
    }

    #[test]
    fn drive_prefix_inserts_backslash_on_windows() {
        let fixed = fix_windows_drive_prefix(Path::new(r"E:Multimedia Files\Anime"));
        #[cfg(windows)]
        assert_eq!(fixed.to_string_lossy(), r"E:\Multimedia Files\Anime");
        #[cfg(not(windows))]
        assert_eq!(fixed.to_string_lossy(), r"E:Multimedia Files\Anime");
    }

    #[test]
    fn library_join_splits_mixed_slashes() {
        let p = library_path(r"E:\lib", r"Show/episode.mkv");
        assert!(
            p.to_string_lossy().ends_with(r"Show\episode.mkv")
                || p.to_string_lossy().ends_with("Show/episode.mkv")
        );
    }

    #[test]
    fn item_file_path_finds_a_real_temp_file() {
        let dir = std::env::temp_dir().join(format!("magpie-paths-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("clip.mkv");
        fs::write(&file, b"x").unwrap();
        let root = dir.display().to_string();
        let resolved = item_file_path(&root, "clip.mkv").unwrap();
        assert!(resolved.is_file());
        let _ = fs::remove_file(&file);
        let _ = fs::remove_dir(dir);
    }
}
