//! Visuals driven by the active skin.
//!
//! Every colour comes from the skin palette, so switching skins can never leave a
//! hard-coded grey on white behind. No glyph outside the safe set: egui's default
//! font has no geometric shapes, so a check mark or an arrow would render as a tofu
//! box. Icons are painted as vector shapes or written in ASCII.

use crate::skins::{BackdropStyle, CardDecorStyle, SkinPalette};
use egui::{Color32, CornerRadius, FontId, Shadow, Stroke, StrokeKind, TextStyle};

/// User-tuned decor on top of a skin. Stored in Settings, so it survives a
/// restart and a skin switch; the skin stays the curated base.
#[derive(Debug, Clone, Copy)]
pub struct DecorOpts {
    /// Card border width in points, 1.0 to 3.0.
    pub border_width: f32,
    /// Backdrop pattern strength, 0.0 (solid) to 2.0 (double).
    pub backdrop_amount: f32,
}

impl DecorOpts {
    pub fn amount(self) -> f32 {
        self.backdrop_amount
    }
}

/// Full-window visuals for one palette (aligned with craft-biz-ui `SkinState::apply_to_ctx`).
pub fn visuals(palette: &SkinPalette) -> egui::Visuals {
    let mut v = if palette.is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    v.panel_fill = palette.canvas;
    v.window_fill = palette.card;
    v.faint_bg_color = palette.card;
    v.extreme_bg_color = if palette.is_light {
        Color32::from_rgb(255, 255, 255)
    } else {
        palette.canvas
    };
    v.override_text_color = Some(palette.text);
    v.weak_text_color = Some(palette.text_dim);
    v.hyperlink_color = palette.accent_dim;
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(
        palette.accent.r(),
        palette.accent.g(),
        palette.accent.b(),
        if palette.is_light { 50 } else { 72 },
    );
    v.selection.stroke = Stroke::new(1.4, palette.accent);
    v.widgets.noninteractive.bg_fill = palette.card;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.border);
    v.widgets.inactive.bg_fill = palette.card;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border);
    v.widgets.hovered.bg_fill = hover_fill(palette);
    v.widgets.hovered.bg_stroke = Stroke::new(1.4, palette.accent);
    v.widgets.hovered.fg_stroke = Stroke::new(1.2, palette.text);
    // `.strong()` labels use the active fg colour; keep it primary text, not accent fill.
    v.widgets.active.bg_fill = palette.card;
    v.widgets.active.bg_stroke = Stroke::new(1.6, palette.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.4, palette.text);
    v.window_stroke = Stroke::new(1.0, palette.border);
    v
}

/// Install palette visuals on the context (call every frame; eframe may reset style).
pub fn apply_visuals(ctx: &egui::Context, palette: &SkinPalette) {
    ctx.set_visuals(visuals(palette));
}

/// Shell chrome: menu bar, search row, status strip (craft-biz `surface` panel).
pub fn chrome_frame(palette: &SkinPalette) -> egui::Frame {
    egui::Frame::new()
        .fill(palette.card)
        .inner_margin(egui::Margin::symmetric(14, 6))
        .stroke(Stroke::new(1.0, palette.border))
}

/// App mark + title on the left; `middle` holds search; `right` for shortcuts.
pub fn top_bar_row(
    ui: &mut egui::Ui,
    palette: &SkinPalette,
    title: &str,
    mark: &str,
    middle: impl FnOnce(&mut egui::Ui),
    right: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.set_min_height(40.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::same(7), palette.accent);
        let on_mark = if palette.is_light {
            Color32::WHITE
        } else {
            palette.canvas
        };
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            mark,
            FontId::new(16.0, egui::FontFamily::Proportional),
            on_mark,
        );
        ui.label(
            egui::RichText::new(title)
                .strong()
                .size(18.0)
                .color(palette.text),
        );
        ui.add_space(16.0);
        middle(ui);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
}

fn hover_fill(palette: &SkinPalette) -> Color32 {
    if palette.is_light {
        lighten(palette.card, 6)
    } else {
        lighten(palette.card, 12)
    }
}

fn lighten(c: Color32, by: u8) -> Color32 {
    Color32::from_rgb(
        c.r().saturating_add(by),
        c.g().saturating_add(by),
        c.b().saturating_add(by),
    )
}

/// Bump the type ramp so the app is readable on a 1440p screen without zooming.
pub fn apply_text_styles(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        style
            .text_styles
            .insert(TextStyle::Heading, FontId::proportional(23.0));
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(16.0));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(16.0));
        style
            .text_styles
            .insert(TextStyle::Small, FontId::proportional(13.0));
        style
            .text_styles
            .insert(TextStyle::Monospace, FontId::monospace(14.0));
    });
}

/// A card: filled, decor-styled shadow, accent stripe on the left when requested.
/// The border width comes from the user's decor options, not the skin.
pub fn card(
    ui: &mut egui::Ui,
    palette: &SkinPalette,
    accent: Option<Color32>,
    decor: &DecorOpts,
    add: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let corner = CornerRadius::same(8);
    let shadow = match palette.decor {
        CardDecorStyle::DropShadow => Shadow {
            offset: [3, 4],
            blur: 14,
            spread: 1,
            color: Color32::from_rgba_unmultiplied(
                0,
                0,
                0,
                if palette.is_light { 70 } else { 150 },
            ),
        },
        CardDecorStyle::NeonGlow => Shadow {
            offset: [0, 0],
            blur: 18,
            spread: 2,
            color: Color32::from_rgba_unmultiplied(
                palette.accent.r(),
                palette.accent.g(),
                palette.accent.b(),
                if palette.is_light { 85 } else { 140 },
            ),
        },
        CardDecorStyle::DoubleFrame => Shadow {
            offset: [2, 3],
            blur: 10,
            spread: 1,
            color: Color32::from_rgba_unmultiplied(
                0,
                0,
                0,
                if palette.is_light { 70 } else { 150 },
            ),
        },
    };
    let response = egui::Frame::NONE
        .fill(palette.card)
        .stroke(Stroke::new(decor.border_width, palette.border))
        .corner_radius(corner)
        .shadow(shadow)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            if let Some(colour) = accent {
                let rect = ui.clip_rect();
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height())),
                    0.0,
                    colour,
                );
            }
            add(ui);
        });
    // The Baroque inner gold rule, painted inside the outer border.
    if palette.decor == CardDecorStyle::DoubleFrame {
        ui.painter().rect_stroke(
            response.response.rect.shrink(4.0),
            CornerRadius::same(5),
            Stroke::new(1.0, palette.accent_dim),
            StrokeKind::Inside,
        );
    }
    response.response
}

/// Paint the skin backdrop over one rect. The caller passes the page area, never
/// the whole window: the menu bar and search row are painted before this runs and
/// must not be covered.
pub fn paint_backdrop(ui: &egui::Ui, palette: &SkinPalette, rect: egui::Rect, decor: &DecorOpts) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, palette.canvas);
    let amount = decor.amount();
    if amount <= 0.01 {
        return;
    }
    match palette.backdrop {
        BackdropStyle::Solid => {}
        BackdropStyle::Weave => {
            // Faint diagonal weave, like book cloth.
            let color = pattern_line(palette, amount);
            let step = 26.0;
            let mut x = rect.left() - rect.height();
            while x < rect.right() {
                painter.line_segment(
                    [
                        egui::pos2(x, rect.bottom()),
                        egui::pos2(x + rect.height(), rect.top()),
                    ],
                    egui::Stroke::new(1.0, color),
                );
                x += step;
            }
        }
        BackdropStyle::Dots => {
            // Sparse dots, like dust in a projector beam.
            let color = pattern_line(palette, amount);
            let step = 34.0;
            let mut y = rect.top() + 12.0;
            let mut row = 0;
            while y < rect.bottom() {
                let mut x = rect.left() + 12.0 + if row % 2 == 0 { 0.0 } else { step / 2.0 };
                while x < rect.right() {
                    painter.circle_filled(egui::pos2(x, y), 1.4, color);
                    x += step;
                }
                y += step;
                row += 1;
            }
        }
        BackdropStyle::Damask => {
            // Gilded diamond trellis with rosette dots, the Baroque ceiling.
            // Two diagonal line families form the lattice; dots on a wide grid
            // are the medallions. Static, a few hundred shapes at most.
            let lattice = damask_line(amount);
            let step = 44.0;
            let mut x = rect.left() - rect.height();
            while x < rect.right() {
                painter.line_segment(
                    [
                        egui::pos2(x, rect.bottom()),
                        egui::pos2(x + rect.height(), rect.top()),
                    ],
                    egui::Stroke::new(1.0, lattice),
                );
                x += step;
            }
            let mut x2 = rect.left();
            while x2 < rect.right() + rect.height() {
                painter.line_segment(
                    [
                        egui::pos2(x2, rect.top()),
                        egui::pos2(x2 - rect.height(), rect.bottom()),
                    ],
                    egui::Stroke::new(1.0, lattice),
                );
                x2 += step;
            }
            let rosette = Color32::from_rgba_unmultiplied(
                palette.accent_dim.r(),
                palette.accent_dim.g(),
                palette.accent_dim.b(),
                damask_alpha(90.0, amount),
            );
            let (dx, dy) = (88.0, 76.0);
            let mut row = 0;
            let mut y = rect.top() + dy / 2.0;
            while y < rect.bottom() {
                let mut x = rect.left() + dx / 2.0 + if row % 2 == 0 { 0.0 } else { dx / 2.0 };
                while x < rect.right() {
                    painter.circle_filled(egui::pos2(x, y), 2.2, rosette);
                    x += dx;
                }
                y += dy;
                row += 1;
            }
        }
    }
}

fn damask_alpha(base: f32, amount: f32) -> u8 {
    ((base * amount).round() as i32).clamp(0, 255) as u8
}

fn damask_line(amount: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(190, 150, 60, damask_alpha(64.0, amount))
}

fn pattern_line(palette: &SkinPalette, amount: f32) -> Color32 {
    // Barely-there lines: visible on close look, invisible at a glance.
    // The user's backdrop slider scales the alpha; 0 paints solid.
    let (r, g, b) = if palette.is_light {
        (120, 110, 95)
    } else {
        (150, 160, 190)
    };
    let base = if palette.is_light { 16 } else { 20 };
    let alpha = ((base as f32 * amount).round() as i32).clamp(0, 255) as u8;
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

/// One dashboard KPI tile with accent stripe and optional click-through.
pub struct DashKpi<'a> {
    pub label: &'a str,
    pub value: String,
    pub sub: String,
    pub accent: Color32,
}

const KPI_MIN_WIDTH: f32 = 148.0;

fn kpi_columns(available: f32, gap: f32) -> usize {
    let fit = ((available + gap) / (KPI_MIN_WIDTH + gap)).floor();
    (fit as usize).clamp(1, 4)
}

/// Luminous KPI row in the devcraft style. Returns the index of the tile clicked.
pub fn kpi_grid(
    ui: &mut egui::Ui,
    palette: &SkinPalette,
    decor: &DecorOpts,
    items: &[DashKpi],
) -> Option<usize> {
    let mut picked = None;
    let gap = ui.spacing().item_spacing.x;
    let cols = kpi_columns(ui.available_width(), gap);
    let mut base = 0usize;
    for chunk in items.chunks(cols) {
        ui.columns(cols, |columns| {
            for (idx, item) in chunk.iter().enumerate() {
                let global = base + idx;
                columns[idx].vertical(|ui| {
                    let response = card(ui, palette, Some(item.accent), decor, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(item.label)
                                    .size(11.5)
                                    .color(palette.text_dim),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(">").size(11.0).color(palette.text_dim),
                                    );
                                },
                            );
                        });
                        ui.label(
                            egui::RichText::new(&item.value)
                                .size(24.0)
                                .strong()
                                .color(palette.text),
                        );
                        if !item.sub.is_empty() {
                            ui.label(
                                egui::RichText::new(&item.sub)
                                    .size(11.5)
                                    .color(palette.text_dim),
                            );
                        }
                    });
                    if response.clicked() {
                        picked = Some(global);
                    }
                });
            }
        });
        base += chunk.len();
    }
    picked
}

/// Dashboard hero: accent band, title, tagline, body copy, live collection stats.
pub fn dashboard_hero(
    ui: &mut egui::Ui,
    palette: &SkinPalette,
    decor: &DecorOpts,
    libraries: usize,
    items: usize,
    bytes: i64,
    title: &str,
    tagline: &str,
    body: &str,
    actions: impl FnOnce(&mut egui::Ui),
) {
    card(ui, palette, Some(palette.accent), decor, |ui| {
        let full = ui.clip_rect();
        let band_h = 4.0;
        ui.painter().rect_filled(
            egui::Rect::from_min_max(full.min, egui::pos2(full.right(), full.top() + band_h)),
            0.0,
            palette.accent,
        );
        ui.add_space(band_h + 6.0);
        ui.horizontal(|ui| {
            let (mark_rect, _) =
                ui.allocate_exact_size(egui::vec2(52.0, 52.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(mark_rect, 10.0, palette.accent_dim);
            ui.painter().text(
                mark_rect.center(),
                egui::Align2::CENTER_CENTER,
                "M",
                egui::FontId::new(28.0, egui::FontFamily::Proportional),
                if palette.is_light {
                    Color32::WHITE
                } else {
                    palette.canvas
                },
            );
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(title)
                        .size(28.0)
                        .strong()
                        .color(palette.text),
                );
                ui.label(
                    egui::RichText::new(tagline)
                        .size(15.0)
                        .color(palette.accent_dim),
                );
            });
        });
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(body)
                .size(14.5)
                .color(dim_text(ui)),
        );
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            let chips = [
                ("Libraries", libraries.to_string()),
                ("Indexed items", items.to_string()),
                ("On disk", human_bytes(bytes)),
            ];
            for (label, value) in chips {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(label)
                            .size(11.0)
                            .color(dim_text(ui)),
                    );
                    ui.label(egui::RichText::new(value).size(17.0).strong());
                });
                ui.add_space(16.0);
            }
        });
        ui.add_space(14.0);
        ui.separator();
        ui.add_space(8.0);
        actions(ui);
    });
}

fn human_bytes(n: i64) -> String {
    let mut value = n as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < 4 {
        value /= 1024.0;
        unit += 1;
    }
    match unit {
        0 => format!("{n} B"),
        1 => format!("{value:.1} KiB"),
        2 => format!("{value:.1} MiB"),
        3 => format!("{value:.1} GiB"),
        _ => format!("{value:.2} TiB"),
    }
}

/// One pillar tile on the dashboard (video, audio, pictures, text).
pub struct DashMediaPillar<'a> {
    pub title: &'a str,
    pub subtitle: &'a str,
    pub count: usize,
    pub detail: &'a str,
    pub accent: Color32,
}

const PILLAR_MIN_WIDTH: f32 = 168.0;

fn pillar_columns(available: f32, gap: f32) -> usize {
    let fit = ((available + gap) / (PILLAR_MIN_WIDTH + gap)).floor();
    (fit as usize).clamp(1, 4)
}

/// Four media pillars in the DevCraft luminous card style. Returns clicked index.
pub fn media_pillar_row(
    ui: &mut egui::Ui,
    palette: &SkinPalette,
    decor: &DecorOpts,
    pillars: &[DashMediaPillar],
) -> Option<usize> {
    let mut picked = None;
    let gap = ui.spacing().item_spacing.x;
    let cols = pillar_columns(ui.available_width(), gap).min(pillars.len().max(1));
    let mut base = 0usize;
    for chunk in pillars.chunks(cols) {
        ui.columns(cols, |columns| {
            for (idx, pillar) in chunk.iter().enumerate() {
                let global = base + idx;
                columns[idx].vertical(|ui| {
                    let response = card(ui, palette, Some(pillar.accent), decor, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(
                            egui::RichText::new(pillar.title)
                                .size(13.0)
                                .strong()
                                .color(pillar.accent),
                        );
                        ui.label(
                            egui::RichText::new(pillar.subtitle)
                                .size(11.0)
                                .color(palette.text_dim),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(pillar.count.to_string())
                                .size(28.0)
                                .strong()
                                .color(palette.text),
                        );
                        if !pillar.detail.is_empty() {
                            ui.label(
                                egui::RichText::new(pillar.detail)
                                    .size(11.0)
                                    .color(palette.text_dim),
                            );
                        }
                    });
                    if response.clicked() {
                        picked = Some(global);
                    }
                });
            }
        });
        base += chunk.len();
    }
    picked
}

/// Dimmed secondary text; uses `weak_text_color` from the active skin visuals.
pub fn dim_text(ui: &egui::Ui) -> Color32 {
    ui.visuals()
        .weak_text_color
        .unwrap_or_else(|| {
            if ui.visuals().dark_mode {
                Color32::from_rgb(186, 194, 206)
            } else {
                Color32::from_rgb(92, 85, 74)
            }
        })
}

/// Ctrl + mouse wheel zoom, 0.6 to 2.5. Returns the new factor when it changed.
pub fn handle_ctrl_wheel(ctx: &egui::Context, current: f32) -> Option<f32> {
    let scroll = ctx.input(|i| {
        if i.modifiers.ctrl || i.modifiers.command {
            i.smooth_scroll_delta.y
        } else {
            0.0
        }
    });
    if scroll.abs() < 0.5 {
        return None;
    }
    let step = if scroll > 0.0 { 1.1 } else { 1.0 / 1.1 };
    let next = (current * step).clamp(0.6, 2.5);
    if (next - current).abs() < 0.0001 {
        None
    } else {
        Some(next)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::skins::SkinId;

    #[test]
    fn visuals_follow_the_palette() {
        for skin in SkinId::ALL {
            let p = skin.palette();
            let v = visuals(&p);
            assert_eq!(v.panel_fill, p.canvas);
            assert_eq!(v.override_text_color, Some(p.text));
            assert_eq!(v.weak_text_color, Some(p.text_dim));
            assert_eq!(v.widgets.active.fg_stroke.color, p.text);
            assert_eq!(v.dark_mode, !p.is_light);
        }
    }

    #[test]
    fn every_ui_source_file_is_ascii_safe() {
        // egui's bundled font has no geometric shapes or emoji: anything outside
        // this allowlist renders as a tofu box. Keep the UI to ASCII.
        let allowed = ['\u{00B0}', '\u{00D7}', '\u{00B7}', '\u{2026}'];
        for (name, src) in [
            ("app.rs", include_str!("app.rs")),
            ("theme.rs", include_str!("theme.rs")),
            ("skins.rs", include_str!("skins.rs")),
            ("covers.rs", include_str!("covers.rs")),
            ("library.rs", include_str!("library.rs")),
            ("reader.rs", include_str!("reader.rs")),
        ] {
            for (idx, ch) in src.chars().enumerate() {
                if ch.is_ascii() || allowed.contains(&ch) {
                    continue;
                }
                panic!(
                    "non-ASCII glyph {ch:?} (U+{:04X}) at byte {idx} in {name}",
                    ch as u32
                );
            }
        }
    }
}
