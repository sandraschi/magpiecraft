//! MagpieCraft interface translations, on `craft-i18n` (storytold/craft-libs).
//!
//! The engine, the TSV row format, CLDR plural rules and locale matching live
//! in `craft-i18n`. This module keeps the small fleet-facing shape the app was
//! written against (`Lang`, `t`, `tc`, `tid`, `trn`, `fmt`, `offered`) so call
//! sites do not care which engine is under them, and supplies MagpieCraft's
//! own catalogs.

use std::sync::LazyLock;

/// A locale the app can offer, mapping to a craft-i18n locale code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Lang {
    #[default]
    En,
    De,
    Fr,
    Es,
    Ja,
    Ko,
    Zh,
}

impl Lang {
    pub const ALL: [Self; 7] = [
        Self::En,
        Self::De,
        Self::Fr,
        Self::Es,
        Self::Ja,
        Self::Ko,
        Self::Zh,
    ];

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

    /// Name in its own language, ASCII only: the bundled UI fonts draw Latin,
    /// so a CJK name would render as boxes.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::De => "Deutsch",
            Self::Fr => "Francais",
            Self::Es => "Espanol",
            Self::Ja => "Nihongo",
            Self::Ko => "Hangugeo",
            Self::Zh => "Zhongwen",
        }
    }

    /// Parse a saved code or system tag: case-insensitive, `_` or `-`
    /// separators, region and script stripped. Unknown tags are English.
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

    fn to_craft(self) -> craft_i18n::Lang {
        ENGINE
            .from_code(self.code())
            .unwrap_or(craft_i18n::Lang::EN)
    }
}

/// The catalogs, one entry per locale. English is the source text and built in.
static EMBEDDED: &craft_i18n::Embedded = &[
    ("de", "", include_str!("../i18n/de.tsv")),
    ("fr", "", include_str!("../i18n/fr.tsv")),
    ("es", "", include_str!("../i18n/es.tsv")),
    ("ja", "", include_str!("../i18n/ja.tsv")),
    ("ko", "", include_str!("../i18n/ko.tsv")),
    ("zh", "", include_str!("../i18n/zh.tsv")),
];

/// Locales the picker offers. The engine ignores a catalog that is not listed here.
pub static OFFERED: &[Lang] = &Lang::ALL;

static ENGINE: LazyLock<craft_i18n::I18n> = LazyLock::new(|| {
    let offered: Vec<&str> = OFFERED.iter().map(|l| l.code()).collect();
    let (i18n, problems) = craft_i18n::I18n::new(EMBEDDED, &offered);
    for p in &problems {
        eprintln!("translation catalog: {p}");
    }
    i18n
});

/// Warm the catalogs at startup so the first frame does not pay for parsing.
pub fn init() {
    LazyLock::force(&ENGINE);
}

/// English-as-key lookup. Never fails.
pub fn t(lang: Lang, key: &str) -> String {
    ENGINE.t(lang.to_craft(), key).to_string()
}

/// Lookup with context: a `menu` row wins over the plain row.
pub fn tc(lang: Lang, context: &str, key: &str) -> String {
    ENGINE.tc(lang.to_craft(), context, key).to_string()
}

/// An `@id` row against the catalogs, else English.
pub fn tid(lang: Lang, id: &str) -> String {
    ENGINE.tid(lang.to_craft(), id, id).to_string()
}

/// Plural lookup: `one` and `other` are the English forms, `n` picks the
/// locale's CLDR form.
pub fn trn(lang: Lang, one: &str, other: &str, n: i64) -> String {
    let count = u64::try_from(n.max(0)).unwrap_or(0);
    ENGINE.trn(lang.to_craft(), count, one, other)
}

/// Fill `{name}` placeholders in one pass.
pub fn fmt(template: &str, args: &[(&str, &str)]) -> String {
    craft_i18n::fmt(template, args)
}

/// The machine's preferred interface locale, English when nothing matches.
pub fn system_lang() -> Lang {
    Lang::from_code(ENGINE.code(ENGINE.system_lang()))
}

/// The locales the picker offers.
pub fn offered() -> &'static [Lang] {
    OFFERED
}

/// Every problem found while parsing the catalogs.
pub fn check_all() -> Vec<String> {
    ENGINE.check_all()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn catalogs_parse_clean() {
        assert!(check_all().is_empty(), "{:?}", check_all());
    }

    #[test]
    fn every_locale_resolves_and_missing_text_stays_english() {
        for lang in Lang::ALL {
            assert_eq!(
                t(lang, "Scan all libraries") == "Scan all libraries",
                lang == Lang::En,
                "{lang:?}"
            );
            assert_eq!(t(lang, "No such key anywhere"), "No such key anywhere");
        }
        assert_eq!(
            t(Lang::De, "Scan all libraries"),
            "Alle Bibliotheken scannen"
        );
    }

    #[test]
    fn plurals_come_from_cldr() {
        assert_eq!(trn(Lang::En, "{n} volume", "{n} volumes", 1), "1 volume");
        assert_eq!(trn(Lang::De, "{n} Band", "{n} Baende", 0), "0 Baende");
    }
}
