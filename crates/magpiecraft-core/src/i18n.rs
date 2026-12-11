//! TSV translation catalogs with English as the key, after the StudioCraft
//! pattern (`craft-libs/crates/i18n`, as NoteCraft exhibits it).
//!
//! - Seven fleet locales: en, de, fr, es, ja, ko, zh. Only locales whose
//!   script the bundled interface font draws are *offered* (English and
//!   German today); every other locale resolves through the fallback chain
//!   and is covered by tests, so adding its TSV rows needs no code change.
//! - Dictionaries live in `crates/magpiecraft-core/i18n/*.tsv` and are
//!   embedded at compile time: the binary never reads files at runtime.
//!   Feature work adds English rows only; other languages arrive as data.
//! - Lookup never fails: exact locale, then English source text, then the key
//!   itself. A missing translation shows English and never blocks.
//! - `@plural` rows carry CLDR-ordered forms; counts pick the form by the
//!   locale's cardinal rule (integers only, the catalogue's whole use).
//! - `{name}` placeholders fill in one pass; an inserted value holding
//!   right-to-left text is wrapped in a first-strong isolate so a Hebrew or
//!   Arabic file name cannot reorder the sentence around it.
//!
//! Row format `context\tsource\ttranslation` (see `parse_row`): `#` comments,
//! BOM and CR tolerated, `\\`, `\n`, `\t` escapes, duplicates keep the first,
//! translations must carry the source's placeholders.

use std::collections::HashMap;
use std::sync::OnceLock;

/// The seven fleet locales.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    En,
    De,
    Fr,
    Es,
    Ja,
    Ko,
    Zh,
}

impl Lang {
    /// Every locale the catalogs cover, English first.
    pub const ALL: [Self; 7] = [
        Self::En,
        Self::De,
        Self::Fr,
        Self::Es,
        Self::Ja,
        Self::Ko,
        Self::Zh,
    ];

    /// Locales the interface is ready for: script covered by the bundled
    /// font, translations complete. Every other locale still resolves (in
    /// English) and stays tested, so offering it later is data, not code.
    pub fn offered() -> &'static [Self] {
        &[Self::En, Self::De]
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::De => "de",
            Self::Fr => "fr",
            Self::Es => "es",
            Self::Ja => "ja",
            Self::Ko => "ko",
            Self::Zh => "zh",
        }
    }

    /// Name in its own language (falls back to the code; English is English).
    pub fn display_name(self) -> String {
        tid(self, "language.name")
    }

    /// Flag for the language picker.
    pub fn flag(self) -> &'static str {
        match self {
            Self::En => "EN",
            Self::De => "DE",
            Self::Fr => "FR",
            Self::Es => "ES",
            Self::Ja => "JA",
            Self::Ko => "KO",
            Self::Zh => "ZH",
        }
    }

    /// Parse a saved code or system tag: case-insensitive, `_` or `-`
    /// separators, region and script stripped to the base language
    /// (`de-AT` and `de_AT` become German, `zh-Hant` Chinese). Unknown tags
    /// are English, never an error.
    pub fn from_code(code: &str) -> Self {
        let base = code
            .trim()
            .split(['-', '_'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        match base.as_str() {
            "de" => Self::De,
            "fr" => Self::Fr,
            "es" => Self::Es,
            "ja" => Self::Ja,
            "ko" => Self::Ko,
            "zh" => Self::Zh,
            _ => Self::En,
        }
    }

    /// How many plural forms this locale's TSV rows carry (CLDR order).
    fn forms(self) -> usize {
        match self {
            Self::Ja | Self::Ko | Self::Zh => 1,
            _ => 2,
        }
    }

    /// Cardinal form index for a whole count.
    fn plural_form(self, n: i64) -> usize {
        match self {
            Self::Ja | Self::Ko | Self::Zh => 0,
            Self::Fr => {
                if n == 0 || n == 1 {
                    0
                } else {
                    1
                }
            }
            _ => {
                if n == 1 {
                    0
                } else {
                    1
                }
            }
        }
    }
}

/// One parsed TSV row, columns unescaped.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    context: String,
    source: String,
    translation: String,
}

/// Parse one `context\tsource\ttranslation` line; the error reads
/// `line N: …` at the catalog level.
fn parse_row(line: &str, forms: usize) -> Result<Entry, String> {
    let columns: Vec<&str> = line.split('\t').collect();
    let [context, source, translation] = columns.as_slice() else {
        return Err(format!("{} columns; expected 3", columns.len()));
    };
    if line
        .chars()
        .any(|c| c != '\t' && (c.is_control() || c == '\u{feff}'))
    {
        return Err("invisible character in the row".to_string());
    }
    let row = Entry {
        context: unescape(context)?,
        source: unescape(source)?,
        translation: unescape(translation)?,
    };
    if row.source.is_empty() || row.translation.is_empty() {
        return Err("empty source text or translation".to_string());
    }
    match row.context.as_str() {
        "@id" => {}
        "@plural" => check_plural(&row.source, &row.translation, forms)?,
        c if c.starts_with('@') => {
            return Err(format!("unknown reserved context {c:?}"));
        }
        _ => {
            if placeholders(&row.source) != placeholders(&row.translation) {
                return Err("placeholders differ from the source text".to_string());
            }
        }
    }
    Ok(row)
}

fn check_plural(source: &str, translation: &str, forms: usize) -> Result<(), String> {
    let english: Vec<&str> = source.split('|').collect();
    let [one, other] = english.as_slice() else {
        return Err("plural source text must be one|other".to_string());
    };
    if one.is_empty() || other.is_empty() || placeholders(one) != placeholders(other) {
        return Err("plural source forms must be nonempty with the same placeholders".to_string());
    }
    let translated: Vec<&str> = translation.split('|').collect();
    if translated.len() != forms || translated.iter().any(|f| f.is_empty()) {
        return Err(format!("expected {forms} nonempty plural forms"));
    }
    if translated
        .iter()
        .any(|f| placeholders(f) != placeholders(other))
    {
        return Err("plural form placeholders differ from the source text".to_string());
    }
    Ok(())
}

/// `{name}` placeholder names, sorted: translations may reorder them.
fn placeholders(text: &str) -> Vec<&str> {
    let mut names = Vec::new();
    let mut rest = text;
    while let Some((_, after)) = rest.split_once('{') {
        let Some((name, tail)) = after.split_once('}') else {
            break;
        };
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            names.push(name);
        }
        rest = tail;
    }
    names.sort_unstable();
    names
}

fn unescape(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(other) => return Err(format!("unknown escape \\{other}")),
            None => return Err("trailing backslash".to_string()),
        }
    }
    Ok(out)
}

macro_rules! tsv {
    ($lang:literal) => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/i18n/", $lang, ".tsv"))
    };
}

/// Raw embedded catalogs, in `Lang::ALL` order.
fn raw_catalogs() -> [&'static str; 7] {
    [
        tsv!("en"),
        tsv!("de"),
        tsv!("fr"),
        tsv!("es"),
        tsv!("ja"),
        tsv!("ko"),
        tsv!("zh"),
    ]
}

struct Parsed {
    rows: Vec<Entry>,
    problems: Vec<String>,
}

static CATALOGS: OnceLock<HashMap<Lang, Parsed>> = OnceLock::new();

/// Parsed rows for one locale; the catalogs ship with the binary, so a bad
/// row is skipped and banked as a problem instead of failing.
fn catalogs() -> &'static HashMap<Lang, Parsed> {
    CATALOGS.get_or_init(|| {
        let raws = raw_catalogs();
        let mut map = HashMap::new();
        for (idx, lang) in Lang::ALL.iter().enumerate() {
            let text = raws[idx].strip_prefix('\u{feff}').unwrap_or(raws[idx]);
            let mut rows: Vec<Entry> = Vec::new();
            let mut problems: Vec<String> = Vec::new();
            let mut seen = std::collections::HashSet::new();
            for (i, line) in text.split('\n').enumerate() {
                let line = line.strip_suffix('\r').unwrap_or(line);
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                match parse_row(line, lang.forms()) {
                    Ok(row) if !seen.insert((row.context.clone(), row.source.clone())) => {
                        problems.push(format!("line {}: defined twice; the first is kept", i + 1));
                    }
                    Ok(row) => rows.push(row),
                    Err(e) => problems.push(format!("line {}: {e}", i + 1)),
                }
            }
            map.insert(*lang, Parsed { rows, problems });
        }
        map
    })
}

/// First matching translation: the requested locale, then English. Context
/// rows win over plain rows. `None` means fall back to the key itself.
fn lookup(lang: Lang, context: &str, key: &str) -> Option<String> {
    let maps = catalogs();
    for probe in [lang, Lang::En] {
        let Some(parsed) = maps.get(&probe) else {
            continue;
        };
        if !context.is_empty() {
            if let Some(hit) = parsed
                .rows
                .iter()
                .find(|r| r.context == context && r.source == key)
            {
                return Some(hit.translation.clone());
            }
        }
        if let Some(hit) = parsed
            .rows
            .iter()
            .find(|r| r.context.is_empty() && r.source == key)
        {
            return Some(hit.translation.clone());
        }
    }
    None
}

/// English-as-key lookup. Never fails: missing rows show the English source,
/// and a missing source shows the key itself.
pub fn t(lang: Lang, key: &str) -> String {
    lookup(lang, "", key).unwrap_or_else(|| key.to_string())
}

/// Plain lookup with context: a `menu` row wins over the plain row when
/// both exist.
pub fn tc(lang: Lang, context: &str, key: &str) -> String {
    lookup(lang, context, key).unwrap_or_else(|| key.to_string())
}

/// An `@id` row (a stable command id or `language.name`), else English.
pub fn tid(lang: Lang, id: &str) -> String {
    lookup(lang, "@id", id).unwrap_or_else(|| id.to_string())
}

/// Plural lookup: `one` and `other` are the English forms, `n` picks the
/// locale's form and fills `{n}` with plain digits (no grouping, so names
/// written into files stay sortable).
pub fn trn(lang: Lang, one: &str, other: &str, n: i64) -> String {
    let key = format!("{one}|{other}");
    let template = lookup(lang, "@plural", &key);
    let pick = template.as_deref().unwrap_or(&key);
    let forms: Vec<&str> = pick.split('|').collect();
    let idx = lang.plural_form(n).min(forms.len().saturating_sub(1));
    let form = forms.get(idx).unwrap_or(&other);
    form.replace("{n}", &n.to_string())
}

/// True for a character in a right-to-left script (Hebrew, Arabic and their
/// presentation forms). Coarse on purpose: the wrap below must fire on real
/// RTL text and stay quiet on everything else.
fn is_rtl(c: char) -> bool {
    matches!(c,
        '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FB4F}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
}

/// Wrap a value in a first-strong isolate when it holds right-to-left text
/// (or a stray bidi control), so a Hebrew or Arabic file name cannot reorder
/// the sentence around it. Plain values pass through untouched, so egui
/// draws no marks on ordinary text.
fn isolate(value: &str) -> String {
    let dirty = value.chars().any(|c| {
        is_rtl(c) || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}' | '\u{061C}')
    });
    if dirty {
        format!("\u{2068}{value}\u{2069}")
    } else {
        value.to_string()
    }
}

/// Fill `{name}` placeholders in one pass. Unknown names stay literal so a
/// typo shows instead of vanishing.
pub fn fmt(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len() + args.len() * 8);
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(rest.get(..open).unwrap_or(""));
        let tail = rest.get(open + 1..).unwrap_or("");
        match tail.find('}') {
            Some(close) => {
                let name = tail.get(..close).unwrap_or("");
                match args.iter().find(|(k, _)| *k == name) {
                    Some((_, v)) => out.push_str(&isolate(v)),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = tail.get(close + 1..).unwrap_or("");
            }
            None => {
                out.push('{');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Pick the interface locale from explicit candidate tags (system preferred
/// languages, in order): the first tag mapping to an offered locale wins,
/// otherwise English. Pure, so the matching is unit-tested without touching
/// the machine's settings.
pub fn match_tags<'a, I>(tags: I) -> Lang
where
    I: IntoIterator<Item = &'a str>,
{
    for tag in tags {
        if tag.trim().is_empty() {
            continue;
        }
        let lang = Lang::from_code(tag);
        if Lang::offered().contains(&lang) {
            return lang;
        }
    }
    Lang::En
}

/// The machine's preferred interface locale: Unix `LANGUAGE` (colon list),
/// `LC_ALL`, `LC_MESSAGES`, `LANG`, then the OS preferred languages, first
/// offered match wins, English when nothing matches.
pub fn system_lang() -> Lang {
    let mut candidates: Vec<String> = Vec::new();
    for var in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            candidates.extend(val.split(':').map(str::to_string));
        }
    }
    if let Some(tag) = sys_locale::get_locale() {
        candidates.push(tag);
    }
    match_tags(candidates.iter().map(String::as_str))
}

/// Parse every embedded catalog and return every problem
/// (`<locale>: line N: …`). Empty means all seven catalogs are clean.
pub fn check_all() -> Vec<String> {
    catalogs();
    let mut out: Vec<String> = Vec::new();
    if let Some(maps) = CATALOGS.get() {
        let mut langs: Vec<Lang> = maps.keys().copied().collect();
        langs.sort_by_key(|l| *l as u8);
        for lang in langs {
            if let Some(parsed) = maps.get(&lang) {
                for p in &parsed.problems {
                    out.push(format!("{}: {p}", lang.code()));
                }
            }
        }
    }
    out
}

/// Debug-audit wrapper: every line comes back in `[[...]]` marks, so text
/// drawn without the marks never went through translation. Mirrors the
/// pseudo locale of the reference implementation.
pub fn pseudo(text: &str) -> String {
    text.split('\n')
        .map(|line| format!("[[]]{line}[]]"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn en_sources() -> Vec<String> {
        catalogs()
            .get(&Lang::En)
            .map(|p| p.rows.iter().map(|r| r.source.clone()).collect())
            .unwrap_or_default()
    }

    #[test]
    fn locales_have_codes_flags_and_names() {
        assert_eq!(Lang::ALL.len(), 7);
        for lang in Lang::ALL {
            assert!(!lang.code().is_empty());
            assert!(!lang.flag().is_empty());
            assert!(!lang.display_name().is_empty());
        }
        assert_eq!(Lang::En.display_name(), "English");
        assert_eq!(Lang::De.display_name(), "Deutsch");
    }

    #[test]
    fn from_code_folds_regions_and_scripts() {
        assert_eq!(Lang::from_code("de"), Lang::De);
        assert_eq!(Lang::from_code("de-AT"), Lang::De);
        assert_eq!(Lang::from_code("DE_at"), Lang::De);
        assert_eq!(Lang::from_code("zh-Hant"), Lang::Zh);
        assert_eq!(Lang::from_code("fr"), Lang::Fr);
        assert_eq!(Lang::from_code("xx"), Lang::En);
        assert_eq!(Lang::from_code(""), Lang::En);
    }

    #[test]
    fn catalogs_parse_clean() {
        assert!(check_all().is_empty(), "{:?}", check_all());
    }

    #[test]
    fn every_english_key_resolves_in_every_locale() {
        // The contract: no lookup ever fails. Untranslated rows show
        // English, so every key is nonempty in all seven locales.
        for key in en_sources() {
            for lang in Lang::ALL {
                assert!(!t(lang, &key).is_empty(), "{key} in {}", lang.code());
            }
        }
        assert!(!en_sources().is_empty());
    }

    #[test]
    fn missing_keys_fall_back_to_english() {
        assert_eq!(t(Lang::Fr, "MagpieCraft"), "MagpieCraft");
        assert_eq!(t(Lang::Ja, "No such key anywhere"), "No such key anywhere");
        assert_eq!(
            t(Lang::De, "Scan all libraries"),
            "Alle Bibliotheken scannen"
        );
    }

    #[test]
    fn plurals_follow_each_locale() {
        assert_eq!(trn(Lang::En, "{n} volume", "{n} volumes", 1), "1 volume");
        assert_eq!(trn(Lang::En, "{n} volume", "{n} volumes", 5), "5 volumes");
        assert_eq!(trn(Lang::De, "{n} Band", "{n} Baende", 0), "0 Baende");
        assert_eq!(trn(Lang::Fr, "{n} volume", "{n} volumes", 0), "0 volume");
        // Japanese ships one plural form: the lookup must use the ja row,
        // never the English fallback.
        let ja = trn(Lang::Ja, "{n} volume", "{n} volumes", 7);
        assert!(ja.starts_with('7'), "{ja}");
        assert_ne!(ja, "7 volumes");
        assert_ne!(ja, "7 volume");
    }

    #[test]
    fn fmt_fills_and_isolates_rtl() {
        let out = fmt(
            "Move {title} to {place}.",
            &[("title", "A"), ("place", "B")],
        );
        assert_eq!(out, "Move A to B.");
        let rtl = fmt("{file} is ready.", &[("file", "שיר.mp3")]);
        assert!(rtl.starts_with("\u{2068}"), "{rtl:?}");
        assert!(rtl.contains("\u{2069} is ready."), "{rtl:?}");
        assert_eq!(fmt("{a} {b}", &[("a", "x")]), "x {b}");
    }

    #[test]
    fn system_matching_prefers_offered_locales() {
        assert_eq!(match_tags(["fr-FR", "de-AT"].iter().copied()), Lang::De);
        assert_eq!(match_tags(["ja-JP"].iter().copied()), Lang::En);
        assert_eq!(match_tags([""].iter().copied()), Lang::En);
        assert_eq!(match_tags(["en-US"].iter().copied()), Lang::En);
    }

    #[test]
    fn pseudo_marks_every_line() {
        assert_eq!(pseudo("a\nb"), "[[]]a[]]\n[[]]b[]]");
    }
}
