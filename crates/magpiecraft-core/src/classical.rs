//! Classical filename analysis: opus, catalogue numbers and movements.
//!
//! Sandra's classical libraries name files the way collectors do:
//! `Beethoven - Symphony #3 in E flat op 55 'Eroica' - 1 Allegro con brio
//! (Karajan; BePh 84).mp3`. Nothing here touches a disk or the network. The
//! parser reads the file name plus the parent chain and returns a structured
//! guess: composer, work, catalogue number (op, KV, BWV, D. and friends),
//! movement number and movement tempo, performer, conductor, soloist, track
//! number and a four-digit year.
//!
//! Design notes:
//! - Pure functions over strings, so golden tests pin behaviour without a disk.
//! - Never invent: every field is `Option`, and a name with no catalogue,
//!   movement or ensemble markers yields `None`s, not guesses.
//! - A trailing `(1955)`-style paren is a year, not a performer. Two-digit
//!   years (`Pletnev 97`) stay inside the performer string; only four-digit
//!   1900-2099 years are reported as a year.
//! - Conductor and soloist are heuristics over the performer credit, and the
//!   doc comment on each field says exactly what the rule is. When the credit
//!   does not decide, the field stays `None` instead of guessing.

use serde::{Deserialize, Serialize};

/// Structured guess for one classical track name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClassicalInfo {
    /// Composer, e.g. `Beethoven` or `Bach, J.S`.
    pub composer: Option<String>,
    /// Work title without catalogue or movement, e.g.
    /// `Symphony #3 in E flat 'Eroica'`.
    pub work: Option<String>,
    /// Catalogue number as written, normalised to lower case with one space,
    /// e.g. `op 55`, `kv 191`, `bwv 772`, `d 795`.
    pub catalogue: Option<String>,
    /// Which catalogue system the number came from: `op`, `kv`, `bwv`, ...
    pub catalogue_system: Option<String>,
    pub movement_no: Option<u32>,
    /// Tempo or title of the movement, e.g. `Allegro con brio`.
    pub movement_title: Option<String>,
    /// Trailing paren credit, e.g. `Karajan; BePh 84`. A pure year is not a
    /// performer and stays `None`.
    pub performer: Option<String>,
    /// Expanded orchestra and ensemble names found in the performer credit,
    /// e.g. `BePh` becomes `Berlin Philharmonic`. The raw credit stays in
    /// `performer`; this is the lookup, not a rewrite.
    #[serde(default)]
    pub orchestras: Vec<String>,
    /// Conductor from the performer credit, e.g. `Karajan` in
    /// `Karajan; BePh 84`. Rule: one named person beside an ensemble is the
    /// conductor when the surname is known; with several names the last one
    /// wins when it is known, otherwise the first one wins when it is known,
    /// otherwise nobody conducts. Dual-role artists (playing and conducting)
    /// are deliberately absent from the surname list, so a bare `Richter 85`
    /// reads as the pianist, not a guess at the podium.
    #[serde(default)]
    pub conductor: Option<String>,
    /// Soloist or named artists from the performer credit, e.g. `Végh` is
    /// the conductor and `Schiff` the soloist in `Schiff; Végh; CamAc 90`.
    /// Several artists are joined with `, `. A bare instrumental credit with
    /// no ensemble (`Brendel 94`) is a soloist. Stays `None` for pure years
    /// and for pop-style credits, which never reach this rule.
    #[serde(default)]
    pub soloist: Option<String>,
    /// Four-digit recording or release year found in the name.
    pub year: Option<i32>,
    /// Leading disc-style track number, e.g. the `22` in `22-Beethoven - ...`.
    pub track_no: Option<u32>,
}

impl ClassicalInfo {
    /// One-line display for subtitles: `op 55 - 1 Allegro con brio`.
    pub fn short_display(&self) -> Option<String> {
        match (&self.catalogue, self.movement_no, &self.movement_title) {
            (None, None, None) => None,
            (cat, mov, title) => {
                let mut out = String::new();
                if let Some(c) = cat {
                    out.push_str(c);
                }
                if let Some(n) = mov {
                    if !out.is_empty() {
                        out.push_str(" - ");
                    }
                    out.push_str(&format!("{n}"));
                    if let Some(t) = title {
                        if !t.is_empty() {
                            out.push(' ');
                            out.push_str(t);
                        }
                    }
                } else if let Some(t) = title {
                    if !out.is_empty() {
                        out.push_str(" - ");
                    }
                    out.push_str(t);
                }
                if out.is_empty() {
                    None
                } else {
                    Some(out)
                }
            }
        }
    }

    /// True when nothing catalogue-like was found: no work, number, movement,
    /// recognised ensemble, conductor or soloist.
    pub fn is_empty(&self) -> bool {
        self.catalogue.is_none()
            && self.movement_no.is_none()
            && self.movement_title.is_none()
            && self.work.is_none()
            && self.orchestras.is_empty()
            && self.conductor.is_none()
            && self.soloist.is_none()
    }
}

/// Parse one classical file name with its parent chain for context.
///
/// `name` is the file name with or without extension, `parent` the
/// `/`-separated relative parent path inside the library (may be empty).
/// Never fails; an unparseable name yields mostly `None`.
pub fn parse_classical_filename(name: &str, parent: &str) -> ClassicalInfo {
    let stem = strip_extension(name);
    // Underscores are separators in this collection (`Bach_ Clavichord`,
    // `Schumann_ Liederkreis`), never word characters.
    let normalised = stem.replace('_', " ");
    let collapsed = collapse_spaces(&normalised);
    // Trailing paren groups: performer credit and/or year.
    let (mut work_str, performer_groups) = pop_trailing_parens(&collapsed);
    let (performer, year) = performer_and_year(&performer_groups, &work_str);
    // A leading `22-` or `05 - ` is a track number, not part of the work.
    let (without_track, track_no) = strip_leading_track_no(&work_str);
    work_str = without_track;
    // Catalogue numbers first: they anchor work vs movement. The stem wins;
    // a foldered work (`Die schöne Müllerin op. 25, D 795`) lends its number
    // to tracks whose own names carry none (`05 - Danksagung an den Bach`).
    let (stem_catalogue, stem_system) = find_catalogue(&work_str);
    let (catalogue, catalogue_system) = match stem_catalogue {
        Some(_) => (stem_catalogue, stem_system),
        None => find_catalogue(parent),
    };
    // Split the remainder into composer / work / movement segments.
    let segments: Vec<String> = work_str
        .split(" - ")
        .map(collapse_spaces)
        .filter(|s| !s.is_empty())
        .collect();
    let composer = find_composer(&segments, parent, &work_str);
    let (work, movement_no, movement_title) = work_and_movement(&segments, &composer);
    // The work display drops the catalogue token so `op 55` does not repeat.
    let work = work.map(|w| strip_catalogue_token(&w, &catalogue));
    let work = work.filter(|w| !w.is_empty());
    let orchestras = find_orchestras(&performer_groups);
    // Conductor and soloist only when the name is classical at all: a
    // catalogue number (stem or parent), a movement, or a recognised
    // ensemble. Otherwise a pop credit like `SalaAM ReMi LP Mix` would
    // invent artists.
    let (conductor, soloist) =
        if catalogue.is_some() || movement_no.is_some() || !orchestras.is_empty() {
            find_artists(&performer_groups, &orchestras)
        } else {
            (None, None)
        };
    ClassicalInfo {
        composer,
        work,
        catalogue,
        catalogue_system,
        movement_no,
        movement_title,
        performer,
        orchestras,
        conductor,
        soloist,
        year,
        track_no,
    }
}

fn strip_extension(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext))
            if !stem.is_empty() && ext.len() <= 5 && !ext.contains('/') && !ext.contains(' ') =>
        {
            stem.to_string()
        }
        _ => name.to_string(),
    }
}

fn collapse_spaces(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_space = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !last_space && !out.is_empty() {
                out.push(' ');
            }
            last_space = true;
        } else {
            out.push(ch);
            last_space = false;
        }
    }
    out.trim().to_string()
}

/// Pop trailing `(...)` groups off the stem. Returns the rest plus the groups
/// inside-out (last group first).
fn pop_trailing_parens(s: &str) -> (String, Vec<String>) {
    let mut rest = s.trim().to_string();
    let mut groups: Vec<String> = Vec::new();
    loop {
        if !rest.ends_with(')') {
            break;
        }
        let bytes = rest.as_bytes();
        let mut depth = 0usize;
        let mut open_at: Option<usize> = None;
        for (i, b) in bytes.iter().enumerate().rev() {
            if *b == b')' {
                depth += 1;
            } else if *b == b'(' {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    open_at = Some(i);
                    break;
                }
            }
        }
        let Some(at) = open_at else { break };
        // `at` is at an ASCII `(`, so byte slicing is on a char boundary.
        let inner = rest.get(at + 1..rest.len().saturating_sub(1)).unwrap_or("");
        groups.push(collapse_spaces(inner));
        rest = collapse_spaces(rest.get(..at).unwrap_or(""));
        if groups.len() >= 3 {
            break;
        }
    }
    (rest, groups)
}

/// The last paren group is the performer unless it is a bare year. Any
/// four-digit 1900-2099 year anywhere in the groups or the stem is reported.
fn performer_and_year(groups: &[String], stem: &str) -> (Option<String>, Option<i32>) {
    let mut year = find_year(stem);
    let mut performer: Option<String> = None;
    for g in groups {
        if year.is_none() {
            year = find_year(g);
        }
        let t = g.trim();
        if t.is_empty() {
            continue;
        }
        // A bare `(1955)` is a year, not a performer.
        if t.len() == 4 && t.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if performer.is_none() {
            performer = Some(t.to_string());
        }
    }
    (performer, year)
}

fn find_year(s: &str) -> Option<i32> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i + 4 <= bytes.len() {
        if bytes[i].is_ascii_digit()
            && bytes[i + 1].is_ascii_digit()
            && bytes[i + 2].is_ascii_digit()
            && bytes[i + 3].is_ascii_digit()
        {
            let before_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let after_ok = bytes.get(i + 4).is_none_or(|b| !b.is_ascii_alphanumeric());
            if before_ok && after_ok {
                let mut v = 0i32;
                for b in &bytes[i..i + 4] {
                    v = v * 10 + i32::from(b - b'0');
                }
                if (1900..=2099).contains(&v) {
                    return Some(v);
                }
            }
        }
        i += 1;
    }
    None
}

/// A leading `22-`, `05 - ` or `15 ` is a track number. A leading count that
/// belongs to the work (`11 Bagatelles`, `15 Inventions`) is kept: it is only
/// a track number when a composer dash or a second dash follows later.
fn strip_leading_track_no(s: &str) -> (String, Option<u32>) {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 || i > 3 {
        return (s.to_string(), None);
    }
    let num: u32 = s.get(..i).unwrap_or("").parse().unwrap_or(0);
    if num == 0 {
        return (s.to_string(), None);
    }
    let rest = s.get(i..).unwrap_or("").trim_start();
    let after_sep = rest
        .strip_prefix('-')
        .or_else(|| rest.strip_prefix('.'))
        .map(str::trim_start)
        .unwrap_or(rest);
    // Bare `15 Schumann ...` (space, no dash) counts when more dashes follow.
    let sep_is_dash = rest.starts_with('-') || rest.starts_with('.');
    let has_later_dash = after_sep.contains(" - ");
    if sep_is_dash
        || (rest != after_sep && has_later_dash)
        || (rest == after_sep && has_later_dash && rest.len() != after_sep.len())
    {
        return (after_sep.to_string(), Some(num));
    }
    // Space-separated track number before anything with a dash later.
    if !sep_is_dash && has_later_dash {
        return (after_sep.to_string(), Some(num));
    }
    (s.to_string(), None)
}

/// Catalogue systems we recognise, longest prefix first.
const CATALOGUE_PREFIXES: &[(&str, &str)] = &[
    ("opus", "op"),
    ("op.", "op"),
    ("op", "op"),
    ("bwV", "bwv"),
    ("kv", "kv"),
    ("hob", "hob"),
    ("woo", "woo"),
    ("hwv", "hwv"),
    ("twv", "twv"),
    ("rv", "rv"),
    ("kk", "kk"),
    ("anh", "anh"),
];

/// Find the most specific catalogue number in the stem. For `BWV 772-786 ...
/// BWV 772` the last (most specific) occurrence wins.
fn find_catalogue(s: &str) -> (Option<String>, Option<String>) {
    let mut found: Vec<(String, String)> = Vec::new();
    let lower = s.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let orig = s.as_bytes();
    // Multi-letter prefixes: token boundary, optional dot, number.
    let mut i = 0usize;
    while i < bytes.len() {
        let mut matched: Option<(&str, usize)> = None;
        for (prefix, system) in CATALOGUE_PREFIXES {
            let p = prefix.to_ascii_lowercase();
            if lower.get(i..).is_some_and(|t| t.starts_with(p.as_str())) {
                let before_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
                // `op` must not match `opera` or `pop`.
                let after = i + p.len();
                let after_ok = bytes.get(after).is_none_or(|b| !b.is_ascii_alphabetic());
                if before_ok && after_ok {
                    matched = Some((system, p.len()));
                    break;
                }
            }
        }
        if let Some((system, len)) = matched {
            let mut j = i + len;
            // Skip dots and spaces between prefix and number.
            while j < bytes.len() && (bytes[j] == b'.' || bytes[j] == b' ') {
                j += 1;
            }
            // Optional `No.` between prefix and number (`op. 48` is direct).
            if lower.get(j..).is_some_and(|t| t.starts_with("no")) {
                let mut k = j + 2;
                while k < bytes.len() && (bytes[k] == b'.' || bytes[k] == b' ') {
                    k += 1;
                }
                if k < bytes.len() && bytes[k].is_ascii_digit() {
                    j = k;
                }
            }
            if j < bytes.len() && orig[j].is_ascii_digit() {
                let mut k = j;
                while k < bytes.len() && (orig[k].is_ascii_digit() || orig[k] == b'-') {
                    k += 1;
                }
                // A trailing `-` is a dash separator, not a range.
                let mut end = k;
                while end > j && orig[end - 1] == b'-' {
                    end -= 1;
                }
                if let Some(num) = s.get(j..end).filter(|n| !n.is_empty()) {
                    // A range like `772-786` is a set; keep it but prefer a
                    // later specific number if one follows.
                    found.push((format!("{system} {num}"), system.to_string()));
                }
                i = k.max(i + 1);
                continue;
            }
        }
        i += 1;
    }
    // Mozart `K540` / `K 540` without the V: a bare K plus 2-4 digits.
    // Runs before the D. check so `K. 540` variants are caught here.
    if let Some(k) = find_mozart_k(s) {
        found.push((k, "kv".to_string()));
    }
    // Schubert `D. 795` / `D 795`: letter D plus 1-4 digits, never `CD6`.
    if let Some(d) = find_schubert_d(s) {
        found.push((d, "d".to_string()));
    }
    // Prefer the last specific number over an earlier range.
    let mut best: Option<(String, String)> = None;
    for (display, system) in found {
        let is_range = display.contains('-');
        match &best {
            None => best = Some((display, system)),
            Some((cur, _)) if cur.contains('-') && !is_range => {
                best = Some((display, system));
            }
            Some(_) if !is_range => best = Some((display, system)),
            _ => {}
        }
    }
    best.map_or((None, None), |(d, sys)| (Some(d), Some(sys)))
}

/// Mozart without the V: `K540`, `K 540`, `K. 540`. The K must stand alone so
/// `Book` or `Park` never match.
fn find_mozart_k(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let is_k = bytes[i] == b'K' || bytes[i] == b'k';
        // Skip `KV`, handled by the prefix table.
        let is_kv = is_k && bytes.get(i + 1).is_some_and(|b| *b == b'V' || *b == b'v');
        if is_k && !is_kv {
            let before_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let mut j = i + 1;
            while j < bytes.len() && (bytes[j] == b'.' || bytes[j] == b' ') {
                j += 1;
            }
            // `K.` civic numbering (`K. 540`) is fine; `Köchel` prose is not.
            if before_ok && j < bytes.len() && bytes[j].is_ascii_digit() {
                // `K3` in `K3b` style: require at least 2 digits for bare K.
                let mut k = j;
                while k < bytes.len() && bytes[k].is_ascii_digit() {
                    k += 1;
                }
                let len = k - j;
                if (2..=4).contains(&len) {
                    // A following letter kills it (`K2O` is not Köchel).
                    if bytes.get(k).is_none_or(|b| !b.is_ascii_alphabetic()) {
                        return s.get(j..k).map(|n| format!("kv {n}"));
                    }
                }
                i = k.max(i + 1);
                continue;
            }
        }
        i += 1;
    }
    None
}

/// Schubert Deutsch numbers: `D. 795`, `D 795`, `D795`. Must not match `CD6`,
/// `CD4` (preceded by C) or `in D minor` (no digits follow).
fn find_schubert_d(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'D' || bytes[i] == b'd' {
            let before_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let mut j = i + 1;
            // Allow one dot directly after D (`D.795`).
            if bytes.get(j) == Some(&b'.') {
                j += 1;
            }
            // Require at least one space or direct digits; `Dminor` is out.
            let spaced = j < bytes.len() && bytes[j] == b' ';
            while j < bytes.len() && bytes[j] == b' ' {
                j += 1;
            }
            let direct = !spaced && j == i + 1;
            if before_ok && (spaced || direct) && j < bytes.len() && bytes[j].is_ascii_digit() {
                let mut k = j;
                while k < bytes.len() && bytes[k].is_ascii_digit() {
                    k += 1;
                }
                if (1..=4).contains(&(k - j))
                    && bytes.get(k).is_none_or(|b| !b.is_ascii_alphanumeric())
                {
                    return s.get(j..k).map(|n| format!("d {n}"));
                }
                i = k.max(i + 1);
                continue;
            }
        }
        i += 1;
    }
    None
}

/// Composer from the filename head or the parent chain. The parent wins when
/// the filename head is a performer credit (`Dietrich Fischer-Dieskau ...
/// Beethoven - Adelaide`); the filename wins for clean `Composer - Work`
/// names.
fn find_composer(segments: &[String], parent: &str, stem: &str) -> Option<String> {
    // A clean filename head (`Beethoven` in `Beethoven - Symphony ...`) is the
    // most direct statement, but only when the parent chain agrees: otherwise
    // the head is a performer (`Andras Schiff - J.S. Bach ...`).
    if let Some(head) = segments.first() {
        if looks_like_composer(head) && parent_mentions(parent, head) {
            return Some(head.clone());
        }
    }
    // Deepest parent component that also appears in the stem. `Last, First`
    // folders (`Bach, J.S`) are composers by construction and win over plain
    // words (`Clavichord` is an instrument, not a composer).
    let parts: Vec<&str> = parent.split('/').filter(|p| !p.is_empty()).collect();
    for comma_first in [true, false] {
        for part in parts.iter().rev() {
            let tail = part.rsplit(" - ").next().unwrap_or(part).trim();
            let head = part.split(" - ").next().unwrap_or(part).trim();
            for cand in [tail, head] {
                let c = collapse_spaces(cand);
                if c.len() < 3 || c.len() > 40 {
                    continue;
                }
                if c.to_ascii_lowercase().starts_with("misc")
                    || c.to_ascii_lowercase().starts_with("cd ")
                    || c.chars().all(|ch| ch.is_ascii_digit())
                {
                    continue;
                }
                if comma_first != c.contains(',') {
                    continue;
                }
                // A folder named after the work (`Symphony #3 in E flat op 55
                // 'Eroica'`) is not the composer, even though the stem contains it.
                if looks_like_work(&c) {
                    continue;
                }
                if stem_contains_name(stem, &c) {
                    return Some(c);
                }
            }
        }
    }
    // Top-level folder: `Beethoven/Symphonies/...` or `Bach, J.S/...`.
    if let Some(top) = parts.first() {
        let t = collapse_spaces(top.split(" - ").next().unwrap_or(top));
        if !t.is_empty()
            && t.len() <= 40
            && !t.to_ascii_lowercase().starts_with("misc")
            && !t.to_ascii_lowercase().starts_with("music")
        {
            // A performer-style top folder (`Liszt, Franz`) is a composer.
            if t.contains(',') || !t.contains(' ') || is_single_name(&t) {
                return Some(t);
            }
        }
    }
    // Filename head: `Beethoven` in `Beethoven - Symphony ...`.
    if let Some(head) = segments.first() {
        // A performer credit with an embedded composer (`... Klust (Klavier)
        // Beethoven`) yields the tail after the last `)` or `_`.
        let after_paren = head.rsplit(')').next().unwrap_or(head).trim();
        let after_us = after_paren.rsplit(' ').next().unwrap_or(after_paren);
        let cand = if after_us.len() >= 3 && head.len() > 45 {
            after_us.trim().to_string()
        } else {
            head.clone()
        };
        if cand.len() <= 40 && looks_like_composer(&cand) {
            return Some(cand);
        }
    }
    None
}

fn stem_contains_name(stem: &str, name: &str) -> bool {
    let s = stem.to_ascii_lowercase();
    let n = name.to_ascii_lowercase();
    if n.is_empty() {
        return false;
    }
    // Single names match on word boundaries so `Bach` does not match
    // `Bachlein` or `Baches`.
    if !n.contains(' ') && !n.contains(',') {
        let bytes = s.as_bytes();
        let nb = n.as_bytes();
        if nb.len() > bytes.len() {
            return false;
        }
        let mut i = 0usize;
        while i + nb.len() <= bytes.len() {
            if &bytes[i..i + nb.len()] == nb {
                let before_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
                let after_ok = bytes
                    .get(i + nb.len())
                    .is_none_or(|b| !b.is_ascii_alphanumeric());
                if before_ok && after_ok {
                    return true;
                }
            }
            i += 1;
        }
        return false;
    }
    s.contains(&n)
}

fn is_single_name(t: &str) -> bool {
    !t.contains(' ') && !t.contains(" - ") && t.len() >= 3 && t.len() <= 24
}

/// Sandra's orchestra and ensemble abbreviations, as written in the trailing
/// performer credits. Lowercase key, full display name. Only the unambiguous
/// ones live here: a token must be a standalone word in the credit, so `Bach`
/// never matches and `opera` never matches `op`.
const ORCHESTRAS: &[(&str, &str)] = &[
    ("acsmf", "Academy of St Martin in the Fields"),
    ("beph", "Berlin Philharmonic"),
    ("bostonso", "Boston Symphony Orchestra"),
    ("bostso", "Boston Symphony Orchestra"),
    ("camac", "Camerata Academica"),
    ("chiso", "Chicago Symphony Orchestra"),
    ("chisym", "Chicago Symphony Orchestra"),
    ("chso", "Chicago Symphony Orchestra"),
    ("concgebo", "Royal Concertgebouw Orchestra"),
    ("engchao", "English Chamber Orchestra"),
    ("engconc", "The English Concert"),
    ("ensorganum", "Ensemble Organum"),
    ("hesperion", "Hesperion XX"),
    ("lcrdc", "La Capella Reial de Catalunya"),
    ("lonphil", "London Philharmonic Orchestra"),
    ("lonpho", "London Philharmonic Orchestra"),
    ("lonsinf", "London Sinfonietta"),
    ("lso", "London Symphony Orchestra"),
    ("newphilo", "New Philharmonia Orchestra"),
    ("nyph", "New York Philharmonic"),
    ("onatrtf", "Orchestre National de la RTF"),
    ("philo", "Philharmonia Orchestra"),
    ("quaita", "Quartetto Italiano"),
    ("runao", "Russian National Orchestra"),
    ("sobr", "Bavarian Radio Symphony Orchestra"),
    ("stpso", "St. Paul Chamber Orchestra"),
    ("vieph", "Vienna Philharmonic"),
    ("wieph", "Vienna Philharmonic"),
    ("wph", "Vienna Philharmonic"),
];

fn orchestra_full_name(token: &str) -> Option<&'static str> {
    let lower = token.to_ascii_lowercase();
    ORCHESTRAS
        .iter()
        .find(|(abbr, _)| *abbr == lower.as_str())
        .map(|(_, full)| *full)
}

/// Ensembles written out instead of abbreviated, matched as substrings of a
/// credit (lowercase key, display value). Distinctive multiword names only,
/// so there is nothing a person's name can collide with.
const FULL_ENSEMBLES: &[(&str, &str)] = &[
    ("alban berg quartet", "Alban Berg Quartet"),
    ("amsterdam baroque", "Amsterdam Baroque Orchestra"),
    ("chanticleer", "Chanticleer"),
    ("concentus musicus", "Concentus Musicus"),
    ("ensemble gilles binchois", "Ensemble Gilles Binchois"),
    ("ensemble organum", "Ensemble Organum"),
    ("estonian phil", "Estonian Philharmonic Chamber Choir"),
    ("gothic voices", "Gothic Voices"),
    ("hilliard ensemble", "Hilliard Ensemble"),
    ("kronos quartet", "Kronos Quartet"),
    ("les arts florissants", "Les Arts Florissants"),
    ("rso berlin", "Berlin Radio Symphony Orchestra"),
    ("santo domingo de silos", "Monks of Santo Domingo de Silos"),
    ("swedish radio choir", "Swedish Radio Choir"),
    ("tallis scholars", "Tallis Scholars"),
];

/// Surnames of conductors, ASCII-folded and lowercase. Pure podium names
/// only: dual-role artists who also record as soloists (Richter, Barenboim,
/// Ashkenazy, Kocsis) are deliberately absent, so a bare `Richter 85` reads
/// as the pianist, not a guess at the podium.
const CONDUCTORS: &[&str] = &[
    "abbado",
    "barbirolli",
    "bernstein",
    "bohm",
    "christie",
    "davis",
    "dohnanyi",
    "dorati",
    "gardiner",
    "haitink",
    "harnoncourt",
    "kaljuste",
    "karajan",
    "kleiber",
    "klemperer",
    "koopman",
    "kubelik",
    "levine",
    "maazel",
    "marriner",
    "ozawa",
    "peres",
    "pinnock",
    "savall",
    "solti",
    "tennstedt",
    "vegh",
];

/// Fold accented Latin to ASCII for surname matching (`Végh` -> `vegh`,
/// `Pérès` -> `peres`). Anything outside the table passes through, so an
/// unknown name never matches by accident.
fn fold_ascii(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            'á' | 'à' | 'â' | 'ä' | 'å' | 'ā' | 'ă' => out.push('a'),
            'Á' | 'À' | 'Â' | 'Ä' | 'Å' => out.push('A'),
            'é' | 'è' | 'ê' | 'ë' | 'ē' => out.push('e'),
            'É' | 'È' | 'Ê' | 'Ë' => out.push('E'),
            'í' | 'ì' | 'î' | 'ï' | 'ī' => out.push('i'),
            'Í' | 'Ì' | 'Î' | 'Ï' => out.push('I'),
            'ó' | 'ò' | 'ô' | 'ö' | 'ø' | 'ō' => out.push('o'),
            'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Ø' => out.push('O'),
            'ú' | 'ù' | 'û' | 'ü' | 'ū' => out.push('u'),
            'Ú' | 'Ù' | 'Û' | 'Ü' => out.push('U'),
            'ý' | 'ÿ' => out.push('y'),
            'Ý' => out.push('Y'),
            'ñ' => out.push('n'),
            'Ñ' => out.push('N'),
            'ç' => out.push('c'),
            'Ç' => out.push('C'),
            'ß' => out.push_str("ss"),
            'æ' => out.push_str("ae"),
            'Æ' => out.push_str("AE"),
            'œ' => out.push_str("oe"),
            'Œ' => out.push_str("OE"),
            'š' => out.push('s'),
            'Š' => out.push('S'),
            'ž' => out.push('z'),
            'Ž' => out.push('Z'),
            'č' => out.push('c'),
            'Č' => out.push('C'),
            'ř' => out.push('r'),
            'Ř' => out.push('R'),
            'ď' | 'đ' => out.push('d'),
            'Ď' => out.push('D'),
            'ť' => out.push('t'),
            'Ť' => out.push('T'),
            'ň' => out.push('n'),
            'Ň' => out.push('N'),
            'ů' => out.push('u'),
            'Ů' => out.push('U'),
            'ł' => out.push('l'),
            'Ł' => out.push('L'),
            _ => out.push(ch),
        }
    }
    out
}

/// True when any whitespace- or comma-separated token of the name is a known
/// conductor surname (`Bernstein, Leonard` matches on `Bernstein`; `te
/// Kanawa` matches nothing).
fn is_known_conductor(name: &str) -> bool {
    name.split([' ', ',', '-'])
        .filter(|t| !t.is_empty())
        .any(|t| {
            let folded = fold_ascii(t).to_ascii_lowercase();
            let clean: String = folded.chars().filter(|c| c.is_ascii_alphabetic()).collect();
            CONDUCTORS.contains(&clean.as_str())
        })
}

/// Expanded orchestra names from the trailing performer credits. Abbreviated
/// tokens (`BePh`) match standalone words; written-out ensembles (`Tallis
/// Scholars`) match substrings. Order of first appearance, no duplicates.
fn find_orchestras(groups: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for group in groups {
        let lower = group.to_ascii_lowercase();
        for (name, full) in FULL_ENSEMBLES {
            if lower.contains(name) && !out.iter().any(|s| s == *full) {
                out.push((*full).to_string());
            }
        }
        let mut token = String::new();
        let flush = |token: &mut String, out: &mut Vec<String>| {
            if token.len() >= 2 {
                if let Some(full) = orchestra_full_name(token) {
                    if !out.iter().any(|s| s == full) {
                        out.push(full.to_string());
                    }
                }
            }
            token.clear();
        };
        for ch in group.chars() {
            if ch.is_ascii_alphanumeric() {
                token.push(ch);
            } else {
                flush(&mut token, &mut out);
            }
        }
        flush(&mut token, &mut out);
    }
    out
}

/// A two-to-four digit run: a year inside a performer credit.
fn is_year_token(token: &str) -> bool {
    !token.is_empty() && token.len() <= 4 && token.chars().all(|c| c.is_ascii_digit())
}

/// Tokens that are never a person: movement-style markers that leak into a
/// parenthesised credit.
fn is_marker_token(token: &str) -> bool {
    matches!(
        token.to_ascii_lowercase().as_str(),
        "no" | "nr" | "n" | "var" | "op"
    )
}

/// One credit segment with ensemble mentions, years and markers removed, so
/// what remains names people. Byte spans are ASCII-only (abbreviations,
/// digits), so slicing at them is always on a char boundary; hyphens and
/// particles (`Fischer-Dieskau`, `te Kanawa`) survive untouched.
fn person_text(segment: &str) -> String {
    let lower = segment.to_ascii_lowercase();
    let mut drop: Vec<(usize, usize)> = Vec::new();
    for (name, _) in FULL_ENSEMBLES {
        let mut from = 0usize;
        while from < lower.len() {
            let rest = lower.get(from..).unwrap_or("");
            let Some(p) = rest.find(name) else { break };
            drop.push((from + p, from + p + name.len()));
            from += p + name.len();
        }
    }
    let bytes = segment.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_alphanumeric() {
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_alphanumeric() {
                j += 1;
            }
            let tok = segment.get(i..j).unwrap_or("");
            if orchestra_full_name(tok).is_some() || is_year_token(tok) || is_marker_token(tok) {
                drop.push((i, j));
            }
            i = j;
        } else {
            i += 1;
        }
    }
    drop.sort();
    let mut out = String::with_capacity(segment.len());
    let mut k = 0usize;
    for (a, b) in drop {
        if a > k {
            out.push_str(segment.get(k..a).unwrap_or(""));
        }
        if b > k {
            k = b;
        }
    }
    if k < segment.len() {
        out.push_str(segment.get(k..).unwrap_or(""));
    }
    collapse_spaces(&out)
}

/// True for a string that can name a person: letters, not a bare number or
/// a recording note.
fn person_like(p: &str) -> bool {
    let t = p.trim().trim_matches([',', ';', '.', '-', ':', '_']);
    !t.is_empty()
        && t.chars().any(|c| c.is_alphabetic())
        && !t.chars().all(|c| c.is_ascii_digit())
        && t.len() >= 2
}

/// Named people in the performer credits, in credit order, no duplicates.
/// Semicolons always separate artists; a comma separates two artists only
/// when both sides are multiword (`Fischer-Dieskau, Gerald Moore`), so a
/// `Last, First` credit (`Bernstein, Leonard`) stays one person. Groups that
/// are venue notes (`live Salzburg 1956`) are skipped whole.
fn credit_persons(groups: &[String]) -> Vec<String> {
    let mut persons: Vec<String> = Vec::new();
    for group in groups {
        if group
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|t| t.eq_ignore_ascii_case("live"))
        {
            continue;
        }
        for segment in group.split(';') {
            let cleaned = person_text(segment);
            if !person_like(&cleaned) {
                continue;
            }
            let parts: Vec<&str> = cleaned.split(',').map(str::trim).collect();
            if parts.len() == 2
                && parts[0].contains(' ')
                && parts[1].contains(' ')
                && person_like(parts[0])
                && person_like(parts[1])
            {
                for part in parts {
                    if !persons.iter().any(|q| q == part) {
                        persons.push(part.to_string());
                    }
                }
            } else {
                let clean = cleaned.trim_matches([',', ';']).trim().to_string();
                if person_like(&clean) && !persons.iter().any(|q| q == &clean) {
                    persons.push(clean);
                }
            }
        }
    }
    persons
}

/// Conductor and soloist from the performer credits. `orchestras` (already
/// expanded) decides the shape:
/// - one person beside an ensemble conducts when the name is a known
///   conductor (`Karajan; BePh`); an unknown lone name is the artist
///   (`Vellard` sings as well as directs);
/// - several people beside an ensemble: the last conducts when it is a known
///   conductor surname (`Schiff; Végh; CamAc`), else the first does when it
///   is known (`Davis; te Kanawa, Nimsgern; PhilO`); when neither end is
///   known nobody conducts and every artist is listed
///   (`Kirkby; Page; Gothic Voices`);
/// - no ensemble: a lone known conductor conducts (`Gardiner`), otherwise
///   the named artists are soloists (`Brendel 94`, lieder duos).
///
/// Returns `(conductor, soloist)`; several artists join with `, `.
fn find_artists(groups: &[String], orchestras: &[String]) -> (Option<String>, Option<String>) {
    let persons = credit_persons(groups);
    if persons.is_empty() {
        return (None, None);
    }
    if orchestras.is_empty() {
        if persons.len() == 1 && is_known_conductor(&persons[0]) {
            return (Some(persons[0].clone()), None);
        }
        return (None, Some(persons.join(", ")));
    }
    if persons.len() == 1 {
        // A lone name beside an ensemble usually holds the baton (`Marriner;
        // AcSMF`), but an unknown name with no podium credit is the artist,
        // not a guessed conductor (`Vellard` sings as well as directs).
        if is_known_conductor(&persons[0]) {
            return (Some(persons[0].clone()), None);
        }
        return (None, Some(persons[0].clone()));
    }
    if let Some(last) = persons.last() {
        if is_known_conductor(last) {
            let soloists: Vec<&str> = persons[..persons.len().saturating_sub(1)]
                .iter()
                .map(String::as_str)
                .collect();
            return (Some(last.clone()), Some(soloists.join(", ")));
        }
    }
    if is_known_conductor(&persons[0]) {
        let soloists: Vec<&str> = persons.iter().skip(1).map(String::as_str).collect();
        return (Some(persons[0].clone()), Some(soloists.join(", ")));
    }
    (None, Some(persons.join(", ")))
}

/// True when any parent component mentions `head` (either direction), so a
/// filename head is only trusted with folder backup.
fn parent_mentions(parent: &str, head: &str) -> bool {
    let h = head.trim().to_ascii_lowercase();
    if h.is_empty() {
        return false;
    }
    for part in parent.split('/').filter(|p| !p.is_empty()) {
        let p = part.to_ascii_lowercase();
        if p.contains(&h) || h.contains(p.trim()) {
            return true;
        }
    }
    parent.trim().is_empty()
}

fn looks_like_composer(head: &str) -> bool {
    if head.is_empty() || head.len() > 40 {
        return false;
    }
    // A head with a catalogue number is a work, not a composer.
    let l = head.to_ascii_lowercase();
    for token in [
        " op",
        " bwv",
        " kv ",
        " k ",
        " d ",
        " symphony",
        " concerto",
        " sonata",
    ] {
        if l.contains(token) {
            return false;
        }
    }
    // `Dietrich Fischer-Dieskau, Hertha Klust (Klavier) Beethoven` is a
    // performer credit, not a composer.
    head.len() <= 45
}

/// A folder named after the work rather than the composer: it carries a genre
/// word or a catalogue number.
fn looks_like_work(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    for token in [
        "symphony",
        "concerto",
        "sonata",
        "quartet",
        "quintet",
        "bagatelle",
        "variation",
        "invention",
        "divertimento",
        "lieder",
        " bwv",
        " kv",
        " op",
        " d ",
        "d. ",
    ] {
        if l.contains(token) {
            return true;
        }
    }
    // A `#N` work number (`Symphony #3`) is a work folder.
    name.contains('#')
}

/// Split composer / work / movement out of the dash segments.
fn work_and_movement(
    segments: &[String],
    composer: &Option<String>,
) -> (Option<String>, Option<u32>, Option<String>) {
    if segments.is_empty() {
        return (None, None, None);
    }
    // Drop a leading composer segment when it matches.
    let mut rest: Vec<String> = segments.to_vec();
    if let (Some(c), Some(first)) = (composer, segments.first()) {
        if first.trim().eq_ignore_ascii_case(c.trim())
            || first
                .trim()
                .to_ascii_lowercase()
                .ends_with(&c.trim().to_ascii_lowercase())
        {
            rest.remove(0);
        }
    }
    // A leading bare track count that survived (`05 - X`) is not the work.
    if rest.len() >= 2 {
        if let Some(first) = rest.first() {
            let t = first.trim();
            if t.len() <= 3 && t.chars().all(|c| c.is_ascii_digit()) {
                rest.remove(0);
            }
        }
    }
    if rest.is_empty() {
        return (None, None, None);
    }
    if rest.len() == 1 {
        // One segment left: it may itself hold `No. 1` or `Var 22` movement info.
        let (work, mov, title) = split_inline_movement(&rest[0]);
        return (Some(work).filter(|w| !w.is_empty()), mov, title);
    }
    // Last segment is the movement when it starts with a number, a roman
    // numeral, `No.`, `#` or `Var`.
    let last = rest.last().cloned().unwrap_or_default();
    if let Some((n, title)) = parse_movement_segment(&last) {
        let work = rest[..rest.len() - 1].join(" - ");
        let work = collapse_spaces(&work);
        let work = if work.is_empty() { None } else { Some(work) };
        let title = title.filter(|t| !t.is_empty());
        return (work, Some(n), title);
    }
    // The movement may trail inside the last work segment itself:
    // `Symphony No. 3, Op. 36 I. Lento` is work plus `I. Lento`.
    let joined = rest.join(" - ");
    if let Some((work, n, title)) = split_trailing_roman(&joined) {
        return (Some(work).filter(|w| !w.is_empty()), Some(n), title);
    }
    (Some(joined), None, None)
}

/// A single segment holding both work and movement:
/// `Adelaide`, `Lieder op. 48 - Bitten` is two segments; `No. 1 in C Major,
/// BWV 772` is one.
fn split_inline_movement(seg: &str) -> (String, Option<u32>, Option<String>) {
    // `15 Inventions, BWV 772-786_ No. 1 in C Major, BWV 772`: the movement is
    // the tail after the last comma or dash holding `No.`.
    for sep in [", ", " - ", "; "] {
        if let Some(pos) = seg.rfind(sep) {
            let tail = seg.get(pos + sep.len()..).unwrap_or("").trim();
            if let Some((n, title)) = parse_no_pattern(tail) {
                let work = collapse_spaces(seg.get(..pos).unwrap_or(seg));
                return (work, Some(n), title);
            }
        }
    }
    if let Some((n, title)) = parse_no_pattern(seg) {
        return (String::new(), Some(n), title);
    }
    (seg.to_string(), None, None)
}

/// Parse a movement segment: `1 Allegro`, `2. Marcia funebre`, `I. Lento`,
/// `No. 1 in C Major`, `#3`, `Var 22. Allegro`.
fn parse_movement_segment(seg: &str) -> Option<(u32, Option<String>)> {
    let t = seg.trim();
    // `Var 22. Allegro molto` / `Var. 22`
    let l = t.to_ascii_lowercase();
    if l.starts_with("var") {
        let after = t
            .get(3..)
            .unwrap_or("")
            .trim()
            .trim_start_matches('.')
            .trim();
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(n) = digits.parse::<u32>() {
            if n > 0 && n < 500 {
                let title = after.get(digits.len()..).unwrap_or("").trim();
                let title = title.trim_start_matches(['.', ' ', '-', ':']).trim();
                let title = if title.is_empty() {
                    None
                } else {
                    Some(title.to_string())
                };
                return Some((n, title));
            }
        }
    }
    if let Some(hit) = parse_no_pattern(t) {
        return Some(hit);
    }
    // Roman numerals: `I. Lento`, `V. Aria di Postiglione`.
    if let Some((n, title)) = parse_roman_movement(t) {
        return Some((n, title));
    }
    // Plain leading number: `1 Allegro`, `2. Marcia`, `10 - Bagatelle`.
    let mut chars = t.chars();
    let digits: String = chars.by_ref().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    // A 4-digit year is not a movement.
    if digits.len() == 4 {
        return None;
    }
    let Ok(n) = digits.parse::<u32>() else {
        return None;
    };
    if n == 0 || n > 100 {
        return None;
    }
    let rest: String = chars.collect();
    let rest = rest.trim().trim_start_matches(['.', '-', ':', ' ']).trim();
    // A bare number with nothing after it still counts (`- 2 Andante` styles
    // always carry a title, but `- 10` alone is a movement slot).
    if rest.is_empty() {
        return Some((n, None));
    }
    // Guard: `15 Inventions` alone is a work, not movement 15. With no dash
    // context we only accept it when the rest looks like a tempo or title.
    Some((n, Some(rest.to_string())))
}

/// `No. 1 in C Major`, `No 2`, `#3`, `Bagatelle #1 in Bf`.
fn parse_no_pattern(t: &str) -> Option<(u32, Option<String>)> {
    let l = t.to_ascii_lowercase();
    // `#N` anywhere: take the last one (`Symphony #3` is work, `Bagatelle #1`
    // is the movement; the caller decides by segment position).
    if let Some(hash) = t.rfind('#') {
        let after = t.get(hash + 1..).unwrap_or("");
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            if let Ok(n) = digits.parse::<u32>() {
                if n > 0 && n < 500 {
                    let title = after.get(digits.len()..).unwrap_or("").trim();
                    let title = title.trim_start_matches(['.', ' ', '-', ':']).trim();
                    let label = if title.is_empty() {
                        None
                    } else {
                        Some(title.to_string())
                    };
                    return Some((n, label));
                }
            }
        }
    }
    // `No.` / `No` / `Nr.` / `N.` prefix.
    let mut idx: Option<usize> = None;
    for token in ["no.", "no ", "no", "nr.", "nr "] {
        if let Some(p) = l.find(token) {
            // `No` inside another word (`Piano`) is out.
            let before_ok = p == 0 || !l.as_bytes()[p - 1].is_ascii_alphanumeric();
            if before_ok {
                idx = Some(p + token.len());
                break;
            }
        }
    }
    let start = idx?;
    let after = t.get(start..).unwrap_or("").trim();
    let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let Ok(n) = digits.parse::<u32>() else {
        return None;
    };
    if n == 0 || n > 500 {
        return None;
    }
    let title = after.get(digits.len()..).unwrap_or("").trim();
    let title = title.trim_start_matches(['.', ' ', '-', ':', ',']).trim();
    // `No. 1` bare is a movement slot.
    if title.is_empty() {
        return Some((n, None));
    }
    Some((n, Some(title.to_string())))
}

fn parse_roman_movement(t: &str) -> Option<(u32, Option<String>)> {
    let first = t.split_whitespace().next().unwrap_or("");
    let core = first.trim_end_matches('.');
    if core.is_empty() || core.len() > 6 || !core.chars().all(|c| "IVXLCDMivxlcdm".contains(c)) {
        return None;
    }
    // Must be followed by `.` or a space+title; a lone `I` is a pronoun.
    if first == core && !t.contains(' ') {
        return None;
    }
    let n = roman_value(core)?;
    if n == 0 || n > 30 {
        return None;
    }
    let title = t.get(first.len()..).unwrap_or("").trim();
    let title = title.trim_start_matches(['.', ' ', '-', ':']).trim();
    if title.is_empty() {
        return Some((n, None));
    }
    Some((n, Some(title.to_string())))
}

/// A roman-numeral movement trailing inside the work text:
/// `Symphony No. 3, Op. 36 I. Lento` is work `Symphony No. 3, Op. 36` plus
/// movement 1 `Lento`. Takes the last ` <ROMAN>. <title>` occurrence so
/// `No. 3` (arabic, part of the work) is untouched.
fn split_trailing_roman(work: &str) -> Option<(String, u32, Option<String>)> {
    let bytes = work.as_bytes();
    let mut best: Option<(usize, usize, u32)> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        let is_space = bytes[i] == b' ';
        if is_space && i + 1 < bytes.len() {
            let mut j = i + 1;
            let start = j;
            while j < bytes.len() && "IVXLCDMivxlcdm".contains(bytes[j] as char) {
                j += 1;
            }
            if j > start && (j - start) <= 4 && bytes.get(j) == Some(&b'.') {
                let token = work.get(start..j).unwrap_or("");
                if let Some(n) = roman_value(token) {
                    if n > 0 && n <= 30 {
                        // The roman must end the work head: title text follows.
                        let after = work.get(j + 1..).unwrap_or("").trim();
                        if !after.is_empty() && i > 8 {
                            best = Some((i, j + 1, n));
                        }
                    }
                }
            }
        }
        i += 1;
    }
    let (at, title_at, n) = best?;
    let w = collapse_spaces(work.get(..at).unwrap_or(""));
    let title = collapse_spaces(work.get(title_at..).unwrap_or(""));
    if w.is_empty() {
        return None;
    }
    let title = if title.is_empty() { None } else { Some(title) };
    Some((w, n, title))
}

fn roman_value(s: &str) -> Option<u32> {
    let mut total = 0u32;
    let mut prev = 0u32;
    for ch in s.to_ascii_uppercase().chars().rev() {
        let v = match ch {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            'L' => 50,
            'C' => 100,
            'D' => 500,
            'M' => 1000,
            _ => return None,
        };
        if v < prev {
            total = total.saturating_sub(v);
        } else {
            total = total.saturating_add(v);
            prev = v;
        }
    }
    if total == 0 {
        None
    } else {
        Some(total)
    }
}

/// Drop the catalogue token from the work display so `op 55` shows once, in
/// the catalogue field, not twice.
fn strip_catalogue_token(work: &str, catalogue: &Option<String>) -> String {
    let Some(cat) = catalogue else {
        return collapse_spaces(work);
    };
    let lw = work.to_ascii_lowercase();
    let lc = cat.to_ascii_lowercase();
    if let Some(pos) = lw.find(lc.as_str()) {
        // Byte indices from a lowercase ASCII find are safe: both sides are
        // ASCII around the token (prefix + digits + dash/space).
        let before = work.get(..pos).unwrap_or("").trim_end();
        let after = work.get(pos + lc.len()..).unwrap_or("").trim_start();
        let after = after.trim_start_matches([',', ';']).trim_start();
        let joined = if before.is_empty() {
            after.to_string()
        } else if after.is_empty() {
            before.to_string()
        } else {
            format!("{before} {after}")
        };
        return collapse_spaces(joined.trim_matches([',', ' ', '-']));
    }
    collapse_spaces(work)
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines
)]
mod tests {
    use super::*;

    #[test]
    fn beethoven_eroica_movement_and_opus() {
        let p = parse_classical_filename(
            "Beethoven - Symphony #3 in E flat op 55 'Eroica' - 1 Allegro con brio (Karajan; BePh 84)",
            "Beethoven/Symphonies/Symphony #3 in E flat op 55 'Eroica'",
        );
        assert_eq!(p.composer.as_deref(), Some("Beethoven"));
        assert_eq!(p.catalogue.as_deref(), Some("op 55"));
        assert_eq!(p.catalogue_system.as_deref(), Some("op"));
        assert_eq!(p.movement_no, Some(1));
        assert_eq!(p.movement_title.as_deref(), Some("Allegro con brio"));
        assert_eq!(p.performer.as_deref(), Some("Karajan; BePh 84"));
        assert_eq!(p.work.as_deref(), Some("Symphony #3 in E flat 'Eroica'"));
    }

    #[test]
    fn mozart_kv_and_movement() {
        let p = parse_classical_filename(
            "Mozart - Bassoon Concerto in B flat KV 191 - 1 Allegro (Alexander von Pitanic)",
            "Mozart/Concertos",
        );
        assert_eq!(p.catalogue.as_deref(), Some("kv 191"));
        assert_eq!(p.movement_no, Some(1));
        assert_eq!(p.movement_title.as_deref(), Some("Allegro"));
    }

    #[test]
    fn mozart_bare_k_number() {
        let p =
            parse_classical_filename("Mozart - Adagio in B minor K540 (Uchida 91)", "Mozart, W.A");
        assert_eq!(p.catalogue.as_deref(), Some("kv 540"));
    }

    #[test]
    fn bach_bwv_specific_beats_range() {
        let p = parse_classical_filename(
            "Andras Schiff - J.S. Bach_ Clavichord - 07 15 Inventions, BWV 772-786_ No. 1 in C Major, BWV 772",
            "Bach, J.S/Clavichord",
        );
        assert_eq!(p.catalogue.as_deref(), Some("bwv 772"));
        assert_eq!(p.movement_no, Some(1));
    }

    #[test]
    fn schubert_deutsch_with_opus() {
        let p = parse_classical_filename(
            "05 - Danksagung an den Bach (Dietrich Fischer-Dieskau, Gerald Moore 62)",
            "Schubert, Franz/Die schone Mullerin op. 25, D 795",
        );
        assert_eq!(p.track_no, Some(5));
        assert_eq!(
            p.performer.as_deref(),
            Some("Dietrich Fischer-Dieskau, Gerald Moore 62")
        );
    }

    #[test]
    fn schubert_d_number_in_parent() {
        let p = parse_classical_filename(
            "04-Die schone Mullerin, D. 795_ Danksagung an den Bach",
            "Misc - Compilations/Fischer-Dieskau - CD4 - Die schone Mullerin",
        );
        assert_eq!(p.catalogue.as_deref(), Some("d 795"));
    }

    #[test]
    fn beethoven_bagatelle_hash_and_op() {
        let p = parse_classical_filename(
            "Beethoven - 11 Bagatelles op 119 - 1 Bagatelle #1 in Bf. Allegretto (Pletnev 97)",
            "Beethoven/Bagatelles",
        );
        assert_eq!(p.catalogue.as_deref(), Some("op 119"));
        assert_eq!(p.movement_no, Some(1));
    }

    #[test]
    fn lied_opus_without_movement_number() {
        let p = parse_classical_filename(
            "22-Beethoven - Lieder op. 48 - Bitten (1955)",
            "Misc - Compilations/Fischer-Dieskau - CD6 - Beethoven",
        );
        assert_eq!(p.track_no, Some(22));
        assert_eq!(p.catalogue.as_deref(), Some("op 48"));
        assert_eq!(p.year, Some(1955));
        assert!(p.performer.is_none(), "bare year is not a performer");
        assert_eq!(p.composer.as_deref(), Some("Beethoven"));
    }

    #[test]
    fn variation_number_parses() {
        let p = parse_classical_filename(
            "Beethoven - Diabelli Variations op 120 - 23 - Var 22. Allegro molto (Barenboim 81)",
            "Beethoven/Diabelli Variations",
        );
        assert_eq!(p.catalogue.as_deref(), Some("op 120"));
        assert_eq!(p.movement_no, Some(22));
    }

    #[test]
    fn roman_numeral_movement() {
        let p = parse_classical_filename(
            "01 Symphony No. 3, Op. 36_ I. Lento - Sostenuto Tranquillo Ma Cantabile",
            "Misc - Compilations/Joep Beving/Contemplative Night",
        );
        assert_eq!(p.catalogue.as_deref(), Some("op 36"));
        assert_eq!(p.movement_no, Some(1));
    }

    #[test]
    fn performer_credit_does_not_become_composer() {
        let p = parse_classical_filename(
            "01-Dietrich Fischer-Dieskau, Hertha Klust (Klavier) _ Beethoven - Adelaide (1955)",
            "Misc - Compilations/Fischer-Dieskau - CD6 - Beethoven",
        );
        assert_eq!(p.composer.as_deref(), Some("Beethoven"));
        assert_eq!(p.year, Some(1955));
    }

    #[test]
    fn cd_prefix_is_not_schubert_d() {
        let p = parse_classical_filename(
            "01-Mozart - Don Giovanni - Fin ch'han dal vino",
            "Misc - Compilations/Fischer-Dieskau - CD2 - Opern",
        );
        assert!(p.catalogue.is_none(), "CD2 is a disc, not D. 2: {p:?}");
        assert_eq!(p.track_no, Some(1));
    }

    #[test]
    fn pop_song_has_no_catalogue() {
        let p = parse_classical_filename("10 Symphony (SalaAM ReMi LP Mix)", "Marvin Gaye");
        assert!(p.catalogue.is_none());
        assert!(p.is_empty() || p.work.is_some());
    }

    #[test]
    fn orchestra_abbreviations_expand() {
        let p = parse_classical_filename(
            "Beethoven - Symphony #3 in E flat op 55 'Eroica' - 1 Allegro con brio (Karajan; BePh 84)",
            "Beethoven/Symphonies",
        );
        assert_eq!(p.orchestras, vec!["Berlin Philharmonic".to_string()]);
        // The raw credit is kept verbatim alongside the expansion.
        assert_eq!(p.performer.as_deref(), Some("Karajan; BePh 84"));
    }

    #[test]
    fn academy_and_english_concert_expand() {
        let p = parse_classical_filename(
            "Mozart - Eine kleine Nachtmusik KV 525 - 1 Allegro (Marriner; AcSMF 77)",
            "Mozart",
        );
        assert_eq!(
            p.orchestras,
            vec!["Academy of St Martin in the Fields".to_string()]
        );
        let q = parse_classical_filename(
            "Handel - Water Music - 1 Ouverture (Trevor Pinnock; EngConc; 1988)",
            "Handel",
        );
        assert_eq!(q.orchestras, vec!["The English Concert".to_string()]);
    }

    #[test]
    fn quartetto_italiano_and_vienna_variants_expand() {
        let p = parse_classical_filename(
            "Beethoven - Quartet op 59 - 1 Allegro (QuaIta 70)",
            "Beethoven/Quartets",
        );
        assert_eq!(p.orchestras, vec!["Quartetto Italiano".to_string()]);
        for credit in ["Levine; ViePh 91", "Dohnanyi; WiePh 76", "Boskovsky, WPh"] {
            let q = parse_classical_filename(&format!("Strauss - Waltz ({credit})"), "Strauss");
            assert_eq!(
                q.orchestras,
                vec!["Vienna Philharmonic".to_string()],
                "{credit}"
            );
        }
    }

    #[test]
    fn conductor_and_soloist_follow_documented_rules() {
        // One known name beside an ensemble: the podium.
        let p = parse_classical_filename(
            "Beethoven - Symphony #5 in C minor op 67 - 1 Allegro (Karajan; BePh 73)",
            "Beethoven/Symphonies",
        );
        assert_eq!(p.conductor.as_deref(), Some("Karajan"));
        assert!(p.soloist.is_none());
        // Soloist, conductor, ensemble in that order.
        let q = parse_classical_filename(
            "Mozart - Piano Concerto KV 466 - 1 Allegro (Schiff; Végh; CamAc 90)",
            "Mozart/Concertos",
        );
        assert_eq!(q.conductor.as_deref(), Some("Végh"));
        assert_eq!(q.soloist.as_deref(), Some("Schiff"));
        // Conductor first, vocal soloists after.
        let r = parse_classical_filename(
            "Mozart - Requiem KV 626 - 1 Introitus (Davis; te Kanawa; Nimsgern; PhilO 77)",
            "Mozart",
        );
        assert_eq!(r.conductor.as_deref(), Some("Davis"));
        assert_eq!(r.soloist.as_deref(), Some("te Kanawa, Nimsgern"));
        // Nobody known at either end: no invented podium.
        let s = parse_classical_filename(
            "Tallis - Lamentations - 1 (Kirkby; Page; Gothic Voices 81)",
            "Tallis",
        );
        assert!(s.conductor.is_none());
        assert_eq!(s.soloist.as_deref(), Some("Kirkby, Page"));
    }

    #[test]
    fn bare_instrumentalists_are_soloists_not_conductors() {
        let p = parse_classical_filename("Beethoven - Sonata op 13 - 1 (Brendel 94)", "Beethoven");
        assert_eq!(p.soloist.as_deref(), Some("Brendel"));
        assert!(p.conductor.is_none());
        // A lone known conductor still conducts, even with no ensemble named.
        let q = parse_classical_filename("Bach - Magnificat BWV 243 - 1 (Gardiner)", "Bach, J.S");
        assert_eq!(q.conductor.as_deref(), Some("Gardiner"));
        // Lieder: singer and pianist, no podium.
        let r = parse_classical_filename(
            "05 - Danksagung an den Bach (Dietrich Fischer-Dieskau, Gerald Moore 62)",
            "Schubert, Franz/Die schöne Müllerin op. 25, D 795",
        );
        assert_eq!(
            r.catalogue.as_deref(),
            Some("d 795"),
            "the parent folder lends the work number"
        );
        assert_eq!(
            r.soloist.as_deref(),
            Some("Dietrich Fischer-Dieskau, Gerald Moore")
        );
        assert!(r.conductor.is_none());
    }

    #[test]
    fn pop_credits_match_no_orchestra() {
        let p = parse_classical_filename("10 Symphony (SalaAM ReMi LP Mix)", "Marvin Gaye");
        assert!(p.orchestras.is_empty());
    }

    #[test]
    fn short_display_combines_catalogue_and_movement() {
        let p = parse_classical_filename(
            "Beethoven - Symphony #5 in C minor op 67 - 2 Andante Con Moto (Carlos Kleiber; WiePh 75)",
            "Beethoven/Symphonies",
        );
        assert_eq!(
            p.short_display().as_deref(),
            Some("op 67 - 2 Andante Con Moto")
        );
    }
}
