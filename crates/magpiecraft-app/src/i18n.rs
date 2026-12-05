//! English and Deutsch UI strings for chrome the user switches in Settings.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppLocale {
    En,
    De,
}

impl AppLocale {
    pub const ALL: [Self; 2] = [Self::En, Self::De];

    pub fn parse(s: &str) -> Self {
        if s.trim().eq_ignore_ascii_case("de") {
            Self::De
        } else {
            Self::En
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::De => "de",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::De => "Deutsch",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Str {
    DashboardHeroTitle,
    DashboardHeroSub,
    BrowseLibraries,
    ScanAll,
    GettingStarted,
    KpiLibraries,
    KpiItems,
    KpiPages,
    KpiMissing,
    OpenStats,
    OpenOrganise,
    OpenSettings,
    Fullscreen,
    ExitFullscreen,
    Language,
    CardDecor,
    Backdrop,
    SkinDefault,
    WheelReaderHint,
}

pub fn t(key: Str, locale: AppLocale) -> &'static str {
    match locale {
        AppLocale::En => en(key),
        AppLocale::De => de(key),
    }
}

fn en(key: Str) -> &'static str {
    match key {
        Str::DashboardHeroTitle => "Your collection, one cockpit",
        Str::DashboardHeroSub => {
            "Inventory what you own, read comics in the native viewer, and curate with plans you confirm."
        }
        Str::BrowseLibraries => "Browse libraries",
        Str::ScanAll => "Scan all libraries",
        Str::GettingStarted => "Getting started",
        Str::KpiLibraries => "LIBRARIES",
        Str::KpiItems => "ITEMS",
        Str::KpiPages => "PAGES",
        Str::KpiMissing => "MISSING",
        Str::OpenStats => "Statistics",
        Str::OpenOrganise => "Organise",
        Str::OpenSettings => "Settings",
        Str::Fullscreen => "Fullscreen (F11)",
        Str::ExitFullscreen => "Exit fullscreen (F11)",
        Str::Language => "Language",
        Str::CardDecor => "Card edges",
        Str::Backdrop => "Background pattern",
        Str::SkinDefault => "Use skin default",
        Str::WheelReaderHint => "Fit page: wheel turns pages (Ctrl + wheel zooms the window). Fit width: wheel pans vertically on the page; Ctrl + wheel zooms the page.",
    }
}

fn de(key: Str) -> &'static str {
    match key {
        Str::DashboardHeroTitle => "Deine Sammlung, ein Cockpit",
        Str::DashboardHeroSub => {
            "Inventar, Comics im eigenen Reader, Kuratieren nur mit bestaetigten Plaenen."
        }
        Str::BrowseLibraries => "Bibliotheken oeffnen",
        Str::ScanAll => "Alle Bibliotheken scannen",
        Str::GettingStarted => "Erste Schritte",
        Str::KpiLibraries => "BIBLIOTHEKEN",
        Str::KpiItems => "EINTRAEGE",
        Str::KpiPages => "SEITEN",
        Str::KpiMissing => "FEHLEND",
        Str::OpenStats => "Statistik",
        Str::OpenOrganise => "Organisieren",
        Str::OpenSettings => "Einstellungen",
        Str::Fullscreen => "Vollbild (F11)",
        Str::ExitFullscreen => "Vollbild beenden (F11)",
        Str::Language => "Sprache",
        Str::CardDecor => "Kartenraender",
        Str::Backdrop => "Hintergrundmuster",
        Str::SkinDefault => "Skin-Standard",
        Str::WheelReaderHint => "Ganze Seite: Rad blaettert (Strg + Rad zoomt das Fenster). Seitenbreite: Rad scrollt vertikal; Strg + Rad zoomt die Seite.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_parse_is_stable() {
        assert_eq!(AppLocale::parse("de"), AppLocale::De);
        assert_eq!(AppLocale::parse("DE"), AppLocale::De);
        assert_eq!(AppLocale::parse("en"), AppLocale::En);
        assert_eq!(AppLocale::parse(""), AppLocale::En);
    }
}
