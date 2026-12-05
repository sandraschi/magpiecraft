//! Skins: curated palettes, card decor and backdrops.
//!
//! djcraft ships nine studio skins; MagpieCraft ships seven that fit a collector:
//! ink for the night reader, paper for daylight, neon for the shelf at midnight,
//! forest, sepia and midnight for the stacks, and Baroque Velvet and gold as the
//! sandraschi trade dress. A skin owns every colour the app paints, so switching
//! skins can never leave a hard-coded grey on white behind. The contrast test
//! below locks that in.

use egui::Color32;
use magpiecraft_core::MediaKind;

/// How a card is dressed. Covers stay square (the texture is square) and get their
/// depth from the shadow; text cards get the full treatment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardDecorStyle {
    DropShadow,
    NeonGlow,
    /// Baroque double frame: shadow plus an inner gold rule.
    DoubleFrame,
}

impl CardDecorStyle {
    pub const ALL: [Self; 3] = [Self::DropShadow, Self::NeonGlow, Self::DoubleFrame];

    pub fn id(self) -> &'static str {
        match self {
            Self::DropShadow => "drop-shadow",
            Self::NeonGlow => "neon-glow",
            Self::DoubleFrame => "double-frame",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::DropShadow => "Drop shadow",
            Self::NeonGlow => "Neon glow",
            Self::DoubleFrame => "Double frame (Baroque)",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "" => None,
            "drop-shadow" | "drop" | "shadow" => Some(Self::DropShadow),
            "neon-glow" | "neon" | "glow" => Some(Self::NeonGlow),
            "double-frame" | "double" | "baroque" | "frame" => Some(Self::DoubleFrame),
            _ => None,
        }
    }
}

/// What is painted behind the content. All procedural, all cheap: a few dozen
/// lines or dots per frame, no textures, no images.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackdropStyle {
    Solid,
    /// Faint diagonal weave, like book cloth.
    Weave,
    /// A sparse field of dots, like dust in a projector beam.
    Dots,
    /// Gilded diamond trellis with rosette dots, the Baroque ceiling.
    Damask,
}

impl BackdropStyle {
    pub const ALL: [Self; 4] = [Self::Solid, Self::Weave, Self::Dots, Self::Damask];

    pub fn id(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Weave => "weave",
            Self::Dots => "dots",
            Self::Damask => "damask",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Solid => "Solid",
            Self::Weave => "Cloth weave",
            Self::Dots => "Dust dots",
            Self::Damask => "Damask trellis",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "" => None,
            "solid" | "plain" => Some(Self::Solid),
            "weave" | "cloth" => Some(Self::Weave),
            "dots" | "dust" => Some(Self::Dots),
            "damask" | "trellis" => Some(Self::Damask),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SkinId {
    /// Velvet and gold, the sandraschi trade dress. The default for new setups.
    #[default]
    BaroqueVelvet,
    MagpieInk,
    PaperLibrary,
    NeonShelf,
    ForestStacks,
    SepiaDesk,
    MidnightArchive,
}

impl SkinId {
    pub const ALL: [Self; 7] = [
        Self::BaroqueVelvet,
        Self::MagpieInk,
        Self::PaperLibrary,
        Self::NeonShelf,
        Self::ForestStacks,
        Self::SepiaDesk,
        Self::MidnightArchive,
    ];

    pub fn id(self) -> &'static str {
        match self {
            SkinId::BaroqueVelvet => "baroque-velvet",
            SkinId::MagpieInk => "magpie-ink",
            SkinId::PaperLibrary => "paper-library",
            SkinId::NeonShelf => "neon-shelf",
            SkinId::ForestStacks => "forest-stacks",
            SkinId::SepiaDesk => "sepia-desk",
            SkinId::MidnightArchive => "midnight-archive",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SkinId::BaroqueVelvet => "Baroque Velvet",
            SkinId::MagpieInk => "Magpie Ink",
            SkinId::PaperLibrary => "Paper Library",
            SkinId::NeonShelf => "Neon Shelf",
            SkinId::ForestStacks => "Forest Stacks",
            SkinId::SepiaDesk => "Sepia Desk",
            SkinId::MidnightArchive => "Midnight Archive",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            SkinId::BaroqueVelvet => "Velvet and gold, the sandraschi trade dress",
            SkinId::MagpieInk => "High-contrast dark, the night reader",
            SkinId::PaperLibrary => "Warm paper light, for daylight cataloguing",
            SkinId::NeonShelf => "Black glass with neon, the shelf at midnight",
            SkinId::ForestStacks => "Deep green dark, reading under the trees",
            SkinId::SepiaDesk => "Aged paper sepia, the archive desk",
            SkinId::MidnightArchive => "Deep blue dark, the vault after hours",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "baroque-velvet" | "baroque" | "velvet" => Some(SkinId::BaroqueVelvet),
            "magpie-ink" | "ink" | "dark" => Some(SkinId::MagpieInk),
            "paper-library" | "paper" | "light" => Some(SkinId::PaperLibrary),
            "neon-shelf" | "neon" => Some(SkinId::NeonShelf),
            "forest-stacks" | "forest" => Some(SkinId::ForestStacks),
            "sepia-desk" | "sepia" => Some(SkinId::SepiaDesk),
            "midnight-archive" | "midnight" | "archive" => Some(SkinId::MidnightArchive),
            _ => None,
        }
    }

    pub fn palette(self) -> SkinPalette {
        match self {
            SkinId::BaroqueVelvet => SkinPalette {
                is_light: false,
                canvas: Color32::from_rgb(18, 10, 15),
                card: Color32::from_rgb(38, 20, 29),
                border: Color32::from_rgb(190, 150, 60),
                text: Color32::from_rgb(252, 246, 232),
                text_dim: Color32::from_rgb(220, 202, 170),
                accent: Color32::from_rgb(212, 175, 55),
                accent_dim: Color32::from_rgb(150, 120, 45),
                kind_comics: Color32::from_rgb(255, 138, 61),
                kind_manga: Color32::from_rgb(240, 85, 155),
                kind_magazines: Color32::from_rgb(62, 198, 184),
                kind_video: Color32::from_rgb(110, 173, 255),
                kind_audio: Color32::from_rgb(74, 222, 128),
                kind_ebook: Color32::from_rgb(240, 200, 80),
                kind_photo: Color32::from_rgb(183, 148, 255),
                kind_other: Color32::from_rgb(152, 162, 184),
                decor: CardDecorStyle::DoubleFrame,
                backdrop: BackdropStyle::Damask,
            },
            SkinId::MagpieInk => SkinPalette {
                is_light: false,
                canvas: Color32::from_rgb(10, 13, 18),
                card: Color32::from_rgb(16, 26, 46),
                border: Color32::from_rgb(38, 52, 82),
                text: Color32::from_rgb(245, 247, 250),
                text_dim: Color32::from_rgb(186, 194, 206),
                accent: Color32::from_rgb(255, 122, 26),
                accent_dim: Color32::from_rgb(160, 82, 24),
                kind_comics: Color32::from_rgb(255, 138, 61),
                kind_manga: Color32::from_rgb(240, 85, 155),
                kind_magazines: Color32::from_rgb(62, 198, 184),
                kind_video: Color32::from_rgb(74, 168, 255),
                kind_audio: Color32::from_rgb(74, 222, 128),
                kind_ebook: Color32::from_rgb(229, 184, 59),
                kind_photo: Color32::from_rgb(180, 140, 255),
                kind_other: Color32::from_rgb(154, 163, 178),
                decor: CardDecorStyle::DropShadow,
                backdrop: BackdropStyle::Weave,
            },
            SkinId::PaperLibrary => SkinPalette {
                is_light: true,
                canvas: Color32::from_rgb(245, 241, 232),
                card: Color32::from_rgb(255, 253, 248),
                border: Color32::from_rgb(216, 207, 190),
                text: Color32::from_rgb(36, 31, 24),
                text_dim: Color32::from_rgb(92, 85, 74),
                accent: Color32::from_rgb(179, 84, 30),
                accent_dim: Color32::from_rgb(138, 63, 20),
                kind_comics: Color32::from_rgb(194, 87, 26),
                kind_manga: Color32::from_rgb(194, 39, 123),
                kind_magazines: Color32::from_rgb(15, 118, 110),
                kind_video: Color32::from_rgb(29, 111, 209),
                kind_audio: Color32::from_rgb(21, 128, 61),
                kind_ebook: Color32::from_rgb(138, 109, 27),
                kind_photo: Color32::from_rgb(124, 92, 214),
                kind_other: Color32::from_rgb(91, 100, 112),
                decor: CardDecorStyle::DropShadow,
                backdrop: BackdropStyle::Solid,
            },
            SkinId::NeonShelf => SkinPalette {
                is_light: false,
                canvas: Color32::from_rgb(7, 7, 13),
                card: Color32::from_rgb(16, 16, 26),
                border: Color32::from_rgb(42, 42, 63),
                text: Color32::from_rgb(242, 242, 250),
                text_dim: Color32::from_rgb(168, 168, 192),
                accent: Color32::from_rgb(255, 46, 136),
                accent_dim: Color32::from_rgb(0, 229, 255),
                kind_comics: Color32::from_rgb(255, 107, 53),
                kind_manga: Color32::from_rgb(255, 62, 181),
                kind_magazines: Color32::from_rgb(170, 255, 70),
                kind_video: Color32::from_rgb(74, 168, 255),
                kind_audio: Color32::from_rgb(0, 229, 160),
                kind_ebook: Color32::from_rgb(255, 209, 63),
                kind_photo: Color32::from_rgb(178, 132, 255),
                kind_other: Color32::from_rgb(150, 158, 178),
                decor: CardDecorStyle::NeonGlow,
                backdrop: BackdropStyle::Dots,
            },
            SkinId::ForestStacks => SkinPalette {
                is_light: false,
                canvas: Color32::from_rgb(11, 20, 16),
                card: Color32::from_rgb(21, 36, 25),
                border: Color32::from_rgb(44, 70, 52),
                text: Color32::from_rgb(241, 246, 238),
                text_dim: Color32::from_rgb(185, 203, 182),
                accent: Color32::from_rgb(232, 163, 61),
                accent_dim: Color32::from_rgb(160, 111, 40),
                kind_comics: Color32::from_rgb(255, 138, 77),
                kind_manga: Color32::from_rgb(240, 85, 155),
                kind_magazines: Color32::from_rgb(62, 198, 184),
                kind_video: Color32::from_rgb(94, 168, 255),
                kind_audio: Color32::from_rgb(74, 222, 128),
                kind_ebook: Color32::from_rgb(229, 197, 59),
                kind_photo: Color32::from_rgb(180, 140, 255),
                kind_other: Color32::from_rgb(154, 163, 178),
                decor: CardDecorStyle::DropShadow,
                backdrop: BackdropStyle::Dots,
            },
            SkinId::SepiaDesk => SkinPalette {
                is_light: true,
                canvas: Color32::from_rgb(236, 225, 203),
                card: Color32::from_rgb(250, 244, 230),
                border: Color32::from_rgb(205, 187, 153),
                text: Color32::from_rgb(44, 35, 20),
                text_dim: Color32::from_rgb(106, 91, 66),
                accent: Color32::from_rgb(163, 77, 27),
                accent_dim: Color32::from_rgb(124, 58, 18),
                kind_comics: Color32::from_rgb(184, 78, 26),
                kind_manga: Color32::from_rgb(169, 43, 107),
                kind_magazines: Color32::from_rgb(14, 110, 98),
                kind_video: Color32::from_rgb(29, 95, 184),
                kind_audio: Color32::from_rgb(29, 133, 67),
                kind_ebook: Color32::from_rgb(122, 97, 22),
                kind_photo: Color32::from_rgb(106, 79, 192),
                kind_other: Color32::from_rgb(90, 99, 110),
                decor: CardDecorStyle::DropShadow,
                backdrop: BackdropStyle::Solid,
            },
            SkinId::MidnightArchive => SkinPalette {
                is_light: false,
                canvas: Color32::from_rgb(8, 12, 23),
                card: Color32::from_rgb(16, 26, 51),
                border: Color32::from_rgb(40, 57, 95),
                text: Color32::from_rgb(236, 239, 250),
                text_dim: Color32::from_rgb(166, 180, 212),
                accent: Color32::from_rgb(122, 165, 255),
                accent_dim: Color32::from_rgb(62, 107, 196),
                kind_comics: Color32::from_rgb(255, 154, 92),
                kind_manga: Color32::from_rgb(255, 92, 168),
                kind_magazines: Color32::from_rgb(79, 216, 196),
                kind_video: Color32::from_rgb(110, 173, 255),
                kind_audio: Color32::from_rgb(74, 222, 128),
                kind_ebook: Color32::from_rgb(232, 197, 59),
                kind_photo: Color32::from_rgb(183, 148, 255),
                kind_other: Color32::from_rgb(152, 162, 184),
                decor: CardDecorStyle::DropShadow,
                backdrop: BackdropStyle::Weave,
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SkinPalette {
    pub is_light: bool,
    pub canvas: Color32,
    pub card: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub accent: Color32,
    pub accent_dim: Color32,
    pub kind_comics: Color32,
    pub kind_manga: Color32,
    pub kind_magazines: Color32,
    pub kind_video: Color32,
    pub kind_audio: Color32,
    pub kind_ebook: Color32,
    pub kind_photo: Color32,
    pub kind_other: Color32,
    pub decor: CardDecorStyle,
    pub backdrop: BackdropStyle,
}

impl SkinPalette {
    /// Accent colour for one media kind. Used for stripes, dots and glows, never
    /// for body text, so a bright neon stays legal on any card.
    pub fn kind_color(self, kind: MediaKind) -> Color32 {
        match kind {
            MediaKind::Comics => self.kind_comics,
            MediaKind::Manga => self.kind_manga,
            MediaKind::Magazines => self.kind_magazines,
            MediaKind::Video => self.kind_video,
            MediaKind::Audio => self.kind_audio,
            MediaKind::Ebook => self.kind_ebook,
            MediaKind::Photo => self.kind_photo,
            MediaKind::Other => self.kind_other,
        }
    }

    pub fn kind_color_by_name(self, kind: &str) -> Color32 {
        self.kind_color(MediaKind::parse(kind).unwrap_or(MediaKind::Other))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    /// Relative luminance of an sRGB colour, 0 for black and 1 for white.
    fn luminance(c: Color32) -> f32 {
        fn channel(v: u8) -> f32 {
            let c = f32::from(v) / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }

    /// WCAG contrast ratio between two colours, 1 to 21.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let (lighter, darker) = if luminance(a) >= luminance(b) {
            (a, b)
        } else {
            (b, a)
        };
        (luminance(lighter) + 0.05) / (luminance(darker) + 0.05)
    }

    #[test]
    fn every_skin_id_roundtrips_through_its_string() {
        for skin in SkinId::ALL {
            assert_eq!(SkinId::parse(skin.id()), Some(skin));
            assert!(!skin.label().is_empty());
            assert!(!skin.blurb().is_empty());
        }
        assert_eq!(SkinId::parse("dark"), Some(SkinId::MagpieInk));
        assert_eq!(SkinId::parse("light"), Some(SkinId::PaperLibrary));
        assert_eq!(SkinId::parse("nope"), None);
        assert_eq!(SkinId::parse(""), None);
    }

    #[test]
    fn every_skin_keeps_text_readable_on_canvas_and_card() {
        // Fleet rule, locked per skin: primary text at 7:1 (AAA), secondary at
        // 4.5:1 (AA), in both themes.
        for skin in SkinId::ALL {
            let p = skin.palette();
            for (surface_name, surface) in [("canvas", p.canvas), ("card", p.card)] {
                let primary = contrast(p.text, surface);
                assert!(
                    primary >= 7.0,
                    "{:?} primary text on {surface_name} is {primary:.1}:1, want 7+",
                    skin
                );
                let secondary = contrast(p.text_dim, surface);
                assert!(
                    secondary >= 4.5,
                    "{:?} secondary text on {surface_name} is {secondary:.1}:1, want 4.5+",
                    skin
                );
            }
        }
    }

    #[test]
    fn every_kind_has_a_distinct_usable_accent() {
        for skin in SkinId::ALL {
            let p = skin.palette();
            let kinds = [
                p.kind_comics,
                p.kind_manga,
                p.kind_magazines,
                p.kind_video,
                p.kind_audio,
                p.kind_ebook,
                p.kind_photo,
            ];
            for (i, a) in kinds.iter().enumerate() {
                let on_card = contrast(*a, p.card);
                assert!(
                    on_card >= 2.2,
                    "{:?} kind {i} is mud on a card ({on_card:.1}:1)",
                    skin
                );
                for (j, b) in kinds.iter().enumerate() {
                    if i != j {
                        let distance = (a.r() as i16 - b.r() as i16).abs()
                            + (a.g() as i16 - b.g() as i16).abs()
                            + (a.b() as i16 - b.b() as i16).abs();
                        assert!(
                            distance > 60,
                            "{:?} kinds {i} and {j} are indistinguishable",
                            skin
                        );
                    }
                }
            }
        }
    }
}
