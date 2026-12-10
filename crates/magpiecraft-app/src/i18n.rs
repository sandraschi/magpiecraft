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
    DashboardHeroAbout1,
    DashboardHeroAbout2,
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
    OrganisePageTitle,
    OrganisePageLead,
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
        Str::DashboardHeroTagline => "Your libraries, indexed on your own disks",
        Str::DashboardHeroAbout1 => "A collector's workbench for comics, films, music, books and photos.",
        Str::DashboardHeroAbout2 => "Everything stays where it is: the catalogue only reads, and every rename, move or delete is a plan you confirm first.",
        Str::DashboardHeroSub => "Run Scan to refresh the catalogue. KPIs below are live from catalogue.db.",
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
        Str::OpenOrganise => "Renames",
        Str::OrganisePageTitle => "Renames and review",
        Str::OrganisePageLead => "Uncertain filenames the scanner flagged, rename plans you approve before apply, and a journal to undo. This is not a bulk fix-every-path tool: missing files are tracked separately on the dashboard.",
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
        Str::DashboardHeroTagline => "Deine Bibliotheken auf eigenen Datenträgern",
        Str::DashboardHeroAbout1 => "Eine Sammler-Werkbank für Comics, Filme, Musik, Bücher und Fotos.",
        Str::DashboardHeroAbout2 => "Alles bleibt, wo es ist: Der Katalog liest nur, und jede Umbenennung braucht erst deine Bestätigung.",
        Str::DashboardHeroSub => "Scan aktualisiert den Katalog. Die KPI-Kacheln unten kommen live aus catalogue.db.",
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
        Str::OpenOrganise => "Umbenennen",
        Str::OrganisePageTitle => "Umbenennen und pruefen",
        Str::OrganisePageLead => "Unsichere Dateinamen vom Scanner, Umbenennungsplaene erst nach deiner Freigabe, Journal zum Rueckgaengigmachen. Kein Massen-DB-Reparaturwerkzeug; fehlende Dateien stehen separat auf dem Dashboard.",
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
