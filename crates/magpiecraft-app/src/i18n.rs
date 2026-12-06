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
    DashboardHeroTagline,
    DashboardHeroSub,
    DashPillarVideo,
    DashPillarVideoSub,
    DashPillarAudio,
    DashPillarAudioSub,
    DashPillarPicture,
    DashPillarPictureSub,
    DashPillarText,
    DashPillarTextSub,
    DashSectionEnrichment,
    DashMetaVisual,
    DashMetaFacts,
    DashAgentTitle,
    DashAgentSub,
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
        Str::DashboardHeroTitle => "MagpieCraft",
        Str::DashboardHeroTagline => "Your collection, catalogued and curated on your own disks",
        Str::DashboardHeroSub => "Scan libraries once, then browse with covers, inspectors, and enrichment from Plex, Jellyfin, and Calibre without writing into those apps. Chat and MCP read the catalogue; renames and hygiene stay confirm-gated in the shell. Nothing here downloads from the internet or removes DRM.",
        Str::DashPillarVideo => "Video",
        Str::DashPillarVideoSub => "Films, series, clips",
        Str::DashPillarAudio => "Audio",
        Str::DashPillarAudioSub => "Music and spoken word",
        Str::DashPillarPicture => "Pictures",
        Str::DashPillarPictureSub => "Photos and art files",
        Str::DashPillarText => "Text",
        Str::DashPillarTextSub => "Books, comics, manga, magazines",
        Str::DashSectionEnrichment => "Enrichment studio",
        Str::DashMetaVisual => "Pictures and covers",
        Str::DashMetaFacts => "Metadata records",
        Str::DashAgentTitle => "Agent workflows",
        Str::DashAgentSub => "Chat and MCP skills can search, inspect, plan renames, harvest metadata, and sweep posters. Multi-step autonomous agents are planned; tools you see today are the real surface.",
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
        Str::DashboardHeroTitle => "MagpieCraft",
        Str::DashboardHeroTagline => "Deine Sammlung, auf eigenen Datentraegern katalogisiert",
        Str::DashboardHeroSub => "Einmal scannen, dann mit Covern, Inspektor und Anreicherung aus Plex, Jellyfin und Calibre durchsuchen, ohne in diese Apps zu schreiben. Chat und MCP lesen den Katalog; Umbenennen und Hygiene bleiben im Programm mit Bestaetigung. Kein Download aus dem Netz, kein DRM-Umbau.",
        Str::DashPillarVideo => "Video",
        Str::DashPillarVideoSub => "Filme, Serien, Clips",
        Str::DashPillarAudio => "Audio",
        Str::DashPillarAudioSub => "Musik und Sprache",
        Str::DashPillarPicture => "Bilder",
        Str::DashPillarPictureSub => "Fotos und Kunstdateien",
        Str::DashPillarText => "Text",
        Str::DashPillarTextSub => "Buecher, Comics, Manga, Magazine",
        Str::DashSectionEnrichment => "Anreicherungsstudio",
        Str::DashMetaVisual => "Bilder und Cover",
        Str::DashMetaFacts => "Metadaten-Eintraege",
        Str::DashAgentTitle => "Agenten-Workflows",
        Str::DashAgentSub => "Chat und MCP-Skills koennen suchen, pruefen, Umbenennungen planen, Metadaten ernten und Poster sweepen. Autonome Mehrschritt-Agenten sind geplant; sichtbare Werkzeuge sind die echte Oberflaeche.",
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
