//! MusicBrainz release lookup for classical CDs, read-only.
//!
//! Given a work, a conductor (or composer) and a year from the filename
//! parse, this searches MusicBrainz `recording` entries and reports the
//! releases (CDs) they appear on. One HTTP request per lookup through
//! `curl.exe`, at most one request per 1.1 seconds process-wide, with the
//! fleet's user agent. Nothing is written to MusicBrainz, ever.
//!
//! Rules from the registry and the fleet standards:
//! - transport is `curl.exe`, sync, like `magpiecraft-core::llm`;
//! - no network in tests: URL building, Lucene escaping and response parsing
//!   are pure and pinned by fixtures; only `search_recordings` touches the
//!   wire and has no test;
//! - a failed lookup is a typed `ToolError`, never invented metadata.

use crate::{ToolError, ToolResult};
use serde::{Deserialize, Serialize};

/// Base URL, overridable for a local mirror (`MAGPIECRAFT_MUSICBRAINZ_BASE`).
pub fn base_url() -> String {
    std::env::var("MAGPIECRAFT_MUSICBRAINZ_BASE")
        .ok()
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "https://musicbrainz.org".to_string())
}

/// Fleet user agent, as MusicBrainz requires: product, version, contact URL.
pub fn user_agent() -> String {
    format!(
        "MagpieCraft/{version} ( https://github.com/sandraschi/magpiecraft )",
        version = env!("CARGO_PKG_VERSION")
    )
}

/// Minimum gap between two MusicBrainz requests: 1.1 seconds. MusicBrainz
/// allows one request per second per IP; the stamp file keeps the gap even
/// across processes (CLI one-shots in a row).
fn throttle_stamp_file() -> Option<std::path::PathBuf> {
    std::env::var("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .ok()
        .map(|p| p.join("magpiecraft").join("musicbrainz_last_query"))
}

/// Sleep until 1.1 seconds passed since the last query, then stamp now.
fn throttle() {
    let Some(file) = throttle_stamp_file() else {
        return;
    };
    if let Some(parent) = file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let last: u64 = std::fs::read_to_string(&file)
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);
    if now.saturating_sub(last) < 1100 {
        std::thread::sleep(std::time::Duration::from_millis(
            1100 - now.saturating_sub(last),
        ));
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(now);
    let _ = std::fs::write(&file, stamp.to_string());
}

/// Escape Lucene special characters in one query term.
pub fn escape_lucene(term: &str) -> String {
    let mut out = String::with_capacity(term.len());
    for ch in term.chars() {
        if matches!(
            ch,
            '+' | '-'
                | '='
                | '!'
                | '('
                | ')'
                | '{'
                | '}'
                | '['
                | ']'
                | '^'
                | '"'
                | '~'
                | '*'
                | '?'
                | ':'
                | '\\'
                | '/'
        ) || ch == '&'
            || ch == '|'
        {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// Percent-encode one URL query value (`%20` for spaces, capitals kept).
pub fn percent_encode(value: &str) -> String {
    const HEX: &[u8] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 15) as usize] as char);
        }
    }
    out
}

/// Pure query string for a recording search: work plus artist. Empty artist
/// searches the work alone.
pub fn recording_query(work: &str, artist: Option<&str>) -> String {
    let w = escape_lucene(work.trim());
    match artist.map(str::trim).filter(|a| !a.is_empty()) {
        Some(a) => format!("recording:\"{w}\" AND artist:\"{a}\"", a = escape_lucene(a)),
        None => format!("recording:\"{w}\""),
    }
}

/// One release (CD) a recording appears on, plus what the search scored it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MbCandidate {
    pub recording: String,
    pub recording_id: String,
    pub artist: String,
    pub release: String,
    pub release_id: String,
    pub date: Option<String>,
    pub year: Option<i32>,
    pub score: i64,
}

/// Parse a MusicBrainz `recording` search reply (fmt=json) into candidates,
/// one per attached release, most relevant first. Recordings without
/// releases are skipped: the question is always "which CD is this on".
pub fn parse_recordings(json: &str) -> ToolResult<Vec<MbCandidate>> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| ToolError::Parse(e.to_string()))?;
    if let Some(msg) = value.get("error").and_then(|v| v.as_str()) {
        // The search tier refuses with HTTP 200 plus this body when it is
        // throttling: a server refusal, not a malformed reply.
        return Err(ToolError::Failed(
            "musicbrainz".to_string(),
            msg.to_string(),
        ));
    }
    let recordings = value
        .get("recordings")
        .and_then(|v| v.as_array())
        .ok_or_else(|| ToolError::Parse("no recordings array in reply".to_string()))?;
    let mut out: Vec<MbCandidate> = Vec::new();
    for rec in recordings {
        let recording = rec
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let recording_id = rec
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let score = rec.get("score").and_then(|v| v.as_i64()).unwrap_or(0);
        let artist = rec
            .get("artist-credit")
            .and_then(|v| v.as_array())
            .map(|credits| {
                credits
                    .iter()
                    .filter_map(|c| c.get("name").and_then(|n| n.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let releases = rec.get("releases").and_then(|v| v.as_array());
        let Some(releases) = releases else {
            continue;
        };
        for rel in releases {
            let date = rel
                .get("date")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .filter(|d| !d.is_empty());
            let year = date
                .as_deref()
                .and_then(|d| d.get(..4))
                .and_then(|y| y.parse::<i32>().ok());
            out.push(MbCandidate {
                recording: recording.clone(),
                recording_id: recording_id.clone(),
                artist: artist.clone(),
                release: rel
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                release_id: rel
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                date,
                year,
                score,
            });
        }
    }
    out.sort_by_key(|c| std::cmp::Reverse(c.score));
    Ok(out)
}

/// Pick the release closest to the recording year on the file. Candidates
/// naming the queried artist (conductor or composer) win over higher-scored
/// strangers: a top hit for the wrong podium is a worse answer than a
/// lower-scored right one. Without a year the top search hit of the winning
/// group wins. Pure, so the tie rules are testable.
pub fn pick_release<'a>(
    candidates: &'a [MbCandidate],
    year: Option<i32>,
    artist: Option<&str>,
) -> Option<&'a MbCandidate> {
    let pool: Vec<&MbCandidate> = match artist.map(str::trim).filter(|a| !a.is_empty()) {
        Some(wanted) => {
            let lower = wanted.to_ascii_lowercase();
            let hit: Vec<&MbCandidate> = candidates
                .iter()
                .filter(|c| c.artist.to_ascii_lowercase().contains(&lower))
                .collect();
            if hit.is_empty() {
                candidates.iter().collect()
            } else {
                hit
            }
        }
        None => candidates.iter().collect(),
    };
    let Some(year) = year else {
        return pool.into_iter().next().or(candidates.first());
    };
    pool.into_iter()
        .min_by_key(|c| {
            c.year
                .map(|y| (y - year).unsigned_abs())
                .unwrap_or(u32::MAX)
        })
        .or(candidates.first())
}

/// One throttled recording search over the wire. At most ~10 releases come
/// back; the caller picks and persists.
pub fn search_recordings(work: &str, artist: Option<&str>) -> ToolResult<Vec<MbCandidate>> {
    let query = recording_query(work, artist);
    throttle();
    let url = format!(
        "{base}/ws/2/recording/?query={q}&fmt=json&limit=10",
        base = base_url(),
        q = percent_encode(&query)
    );
    let out = std::process::Command::new("curl.exe")
        .args([
            "-sS",
            &url,
            "-A",
            &user_agent(),
            "--connect-timeout",
            "8",
            "--max-time",
            "30",
        ])
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                ToolError::Missing("curl.exe is not on PATH".to_string())
            } else {
                ToolError::Io(e.to_string())
            }
        })?;
    if !out.status.success() {
        return Err(ToolError::Failed(
            "musicbrainz".to_string(),
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ));
    }
    let body = String::from_utf8_lossy(&out.stdout).into_owned();
    match parse_recordings(&body) {
        Err(ToolError::Failed(who, _)) if who == "musicbrainz" => {
            // The search tier throttles with HTTP 200 plus an error body.
            // One patient retry: the tier usually clears within seconds, and
            // an explicit lookup may wait where a bulk sweep never would.
            throttle();
            let retry = std::process::Command::new("curl.exe")
                .args([
                    "-sS",
                    &url,
                    "-A",
                    &user_agent(),
                    "--connect-timeout",
                    "8",
                    "--max-time",
                    "30",
                ])
                .output()
                .map_err(|e| {
                    if e.kind() == std::io::ErrorKind::NotFound {
                        ToolError::Missing("curl.exe is not on PATH".to_string())
                    } else {
                        ToolError::Io(e.to_string())
                    }
                })?;
            if !retry.status.success() {
                return Err(ToolError::Failed(
                    "musicbrainz".to_string(),
                    String::from_utf8_lossy(&retry.stderr).trim().to_string(),
                ));
            }
            parse_recordings(&String::from_utf8_lossy(&retry.stdout))
        }
        other => other,
    }
}

/// Identify the CD for one track: query by conductor first (a podium credit
/// names the release), fall back to the composer when that finds nothing.
/// Returns every candidate plus the pick. Two throttled requests at most.
pub fn identify_cd(
    work: &str,
    conductor: Option<&str>,
    composer: Option<&str>,
    year: Option<i32>,
) -> ToolResult<(Vec<MbCandidate>, Option<MbCandidate>)> {
    let mut artists: Vec<&str> = [conductor, composer]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .collect();
    artists.dedup();
    let mut candidates: Vec<MbCandidate> = Vec::new();
    let mut used_artist: Option<&str> = None;
    for artist in artists.iter().take(2) {
        let found = search_recordings(work, Some(artist))?;
        if !found.is_empty() {
            candidates = found;
            used_artist = Some(artist);
            break;
        }
    }
    if candidates.is_empty() {
        let found = search_recordings(work, None)?;
        candidates = found;
    }
    let pick = pick_release(&candidates, year, used_artist).cloned();
    Ok((candidates, pick))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    const RECORDINGS: &str = r#"{
      "recordings": [
        {"id": "rec-1", "title": "Symphony No. 5 in C minor, Op. 67: I. Allegro con brio",
         "score": 100,
         "artist-credit": [{"name": "Ludwig van Beethoven"}, {"name": "Berliner Philharmoniker"}],
         "releases": [
           {"id": "rel-1", "title": "Beethoven: Symphonies Nos. 4 & 5", "date": "1977-03-01"},
           {"id": "rel-2", "title": "Karajan conducts Beethoven", "date": "1984"}
         ]},
        {"id": "rec-2", "title": "Allegro con brio", "score": 60,
         "artist-credit": [{"name": "Some Orchestra"}],
         "releases": []},
        {"id": "rec-3", "title": "Symphony No. 5", "score": 90,
         "artist-credit": [{"name": "Vienna Philharmonic"}],
         "releases": [{"id": "rel-3", "title": "Beethoven 5 & 7", "date": "1975"}]}
      ]}"#;

    #[test]
    fn lucene_terms_escape_and_encode() {
        // `#` and `'` are not Lucene specials: they pass through untouched.
        assert_eq!(
            recording_query("Symphony #3 'Eroica'", Some("Karajan")),
            "recording:\"Symphony #3 'Eroica'\" AND artist:\"Karajan\""
        );
        assert!(recording_query("A \"Quoted\" Work", None).contains("\\\"Quoted\\\""));
        assert_eq!(percent_encode("a b/c"), "a%20b%2Fc");
        assert_eq!(
            recording_query("  Op 67  ", Some("  ")),
            "recording:\"Op 67\""
        );
    }

    #[test]
    fn recordings_parse_to_one_candidate_per_release() {
        let cands = parse_recordings(RECORDINGS).unwrap();
        // rec-2 has no releases and is skipped; the rest yield 3 candidates.
        assert_eq!(cands.len(), 3);
        assert_eq!(cands[0].release_id, "rel-1");
        assert_eq!(cands[0].year, Some(1977));
        assert_eq!(
            cands[0].artist,
            "Ludwig van Beethoven, Berliner Philharmoniker"
        );
        assert!(parse_recordings("not json").is_err());
        assert!(parse_recordings(r#"{"count": 0}"#).is_err());
    }

    #[test]
    fn a_busy_server_is_a_failure_not_a_parse_error() {
        let err = parse_recordings(r#"{"error": "The MusicBrainz web server is currently busy"}"#)
            .unwrap_err();
        assert!(matches!(err, ToolError::Failed(_, _)), "got {err:?}");
        assert_eq!(err.kind(), "tool");
    }

    #[test]
    fn pick_prefers_the_year_closest_release() {
        let cands = parse_recordings(RECORDINGS).unwrap();
        assert_eq!(
            pick_release(&cands, Some(1975), None).unwrap().release_id,
            "rel-3"
        );
        assert_eq!(
            pick_release(&cands, Some(1984), None).unwrap().release_id,
            "rel-2"
        );
        assert_eq!(
            pick_release(&cands, None, None).unwrap().release_id,
            "rel-1"
        );
        assert!(pick_release(&[], Some(1975), None).is_none());
    }

    #[test]
    fn pick_prefers_the_queried_artist_over_higher_scores() {
        let cands = parse_recordings(RECORDINGS).unwrap();
        let mut kleiber = cands[1].clone();
        kleiber.artist = "Carlos Kleiber, Vienna Philharmonic".to_string();
        kleiber.score = 70;
        let mut mixed = vec![cands[0].clone(), kleiber];
        mixed.extend(cands.iter().skip(1).cloned());
        let won = pick_release(&mixed, None, Some("Carlos Kleiber")).unwrap();
        assert_eq!(won.artist, "Carlos Kleiber, Vienna Philharmonic");
        let fallback = pick_release(&cands, None, Some("Carlos Kleiber")).unwrap();
        assert_eq!(fallback.release_id, "rel-1");
    }
}
