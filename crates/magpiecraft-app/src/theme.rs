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

const CARD_INNER_MARGIN: f32 = 10.0;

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
        // The right-hand buttons are placed first, so the middle only gets the
        // room that is left and never ends up underneath them.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            right(ui);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), middle);
        });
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
    let corner = match palette.decor {
        CardDecorStyle::LcarsBracket => CornerRadius::same(14),
        CardDecorStyle::DoubleFrame => CornerRadius::same(4),
        _ => CornerRadius::same(8),
    };
    let border_col = match palette.decor {
        CardDecorStyle::NeonGlow => palette.accent,
        _ => palette.border,
    };
    let shadow = match palette.decor {
        CardDecorStyle::Clean => Shadow::NONE,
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
            spread: 0,
            color: Color32::from_rgba_unmultiplied(
                palette.border.r(),
                palette.border.g(),
                palette.border.b(),
                68,
            ),
        },
        CardDecorStyle::LcarsBracket => Shadow {
            offset: [0, 0],
            blur: 12,
            spread: 1,
            color: Color32::from_rgba_unmultiplied(
                palette.accent.r(),
                palette.accent.g(),
                palette.accent.b(),
                90,
            ),
        },
    };
    let response = egui::Frame::NONE
        .fill(palette.card)
        .stroke(Stroke::new(
            card_outer_stroke_width(decor, palette.decor),
            border_col,
        ))
        .corner_radius(corner)
        .shadow(shadow)
        .inner_margin(egui::Margin::same(CARD_INNER_MARGIN as i8))
        .show(ui, |ui| add(ui));
    let rect = response.response.rect;
    let painter = ui.painter();
    if let Some(colour) = accent {
        let inner = rect.shrink(CARD_INNER_MARGIN);
        // The stripe lives in the left margin, never over the text: painting
        // it at the content origin covered the first glyphs of every accented
        // card ("LIBRARIES" lost its L).
        let stripe = egui::Rect::from_min_size(
            egui::pos2(inner.min.x - 6.0, inner.min.y),
            egui::vec2(3.0, inner.height()),
        );
        painter.rect_filled(stripe, 0.0, colour);
    }
    match palette.decor {
        CardDecorStyle::DoubleFrame if rect.width() >= 168.0 && rect.height() >= 72.0 => {
            paint_ornate_double_border(painter, rect, palette)
        }
        CardDecorStyle::DoubleFrame => {}
        CardDecorStyle::LcarsBracket => {
            let bar_w = 6.0_f32;
            let left_bar = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 1.0, rect.top() + 8.0),
                egui::pos2(rect.left() + bar_w, rect.bottom() - 8.0),
            );
            painter.rect_filled(left_bar, CornerRadius::same(3), palette.accent);
            let top_pill = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 10.0, rect.top() + 1.0),
                egui::pos2(
                    (rect.left() + 72.0).min(rect.right() - 12.0),
                    rect.top() + 5.0,
                ),
            );
            painter.rect_filled(top_pill, CornerRadius::same(2), palette.accent_dim);
        }
        CardDecorStyle::NeonGlow => {
            painter.rect_stroke(
                rect.shrink(2.0),
                CornerRadius::same(7),
                Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(
                        palette.accent_dim.r(),
                        palette.accent_dim.g(),
                        palette.accent_dim.b(),
                        120,
                    ),
                ),
                StrokeKind::Inside,
            );
        }
        _ => {}
    }
    response.response
}

fn card_corner_radius(decor: CardDecorStyle) -> CornerRadius {
    match decor {
        CardDecorStyle::LcarsBracket => CornerRadius::same(14),
        CardDecorStyle::DoubleFrame => CornerRadius::same(4),
        _ => CornerRadius::same(8),
    }
}

fn card_border_color(palette: &SkinPalette) -> Color32 {
    match palette.decor {
        CardDecorStyle::NeonGlow => palette.accent,
        _ => palette.border,
    }
}

fn card_outer_stroke_width(decor: &DecorOpts, style: CardDecorStyle) -> f32 {
    match style {
        // craft-biz-ui skin_card uses 1.3pt on the outer rail for every decor.
        CardDecorStyle::DoubleFrame | CardDecorStyle::DropShadow | CardDecorStyle::Clean => 1.3,
        _ => decor.border_width.max(1.2),
    }
}

/// Baroque double frame from craft-biz-ui `skin_card` (OrnateDoubleBorder).
fn paint_ornate_double_border(painter: &egui::Painter, rect: egui::Rect, palette: &SkinPalette) {
    let gold = palette.border;
    painter.rect_stroke(
        rect.shrink(4.0),
        CornerRadius::same(2),
        Stroke::new(
            0.85,
            Color32::from_rgba_unmultiplied(gold.r(), gold.g(), gold.b(), 140),
        ),
        StrokeKind::Inside,
    );
    let stud = Color32::from_rgba_unmultiplied(
        palette.accent.r(),
        palette.accent.g(),
        palette.accent.b(),
        200,
    );
    for pt in [
        rect.left_top(),
        rect.right_top(),
        rect.left_bottom(),
        rect.right_bottom(),
    ] {
        painter.circle_filled(pt, 1.8, stud);
    }
}

/// Solid library tree background (damask/grid stays on the main canvas only).
pub fn tree_surface_frame(palette: &SkinPalette) -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(
            palette.card.r(),
            palette.card.g(),
            palette.card.b(),
            248,
        ))
        .inner_margin(egui::Margin::symmetric(8, 6))
}

/// Persistent id for the main dashboard scroll area (bump when layout changes).
pub const MAIN_PAGE_SCROLL_DASHBOARD: &str = "magpie_main_dashboard_v8";

/// Splitter between shell regions (not the skin gold card rail).
pub fn shell_divider_color(palette: &SkinPalette) -> Color32 {
    Color32::from_rgba_unmultiplied(
        palette.text_dim.r(),
        palette.text_dim.g(),
        palette.text_dim.b(),
        if palette.is_light { 140 } else { 110 },
    )
}

/// Skin-aware chrome behind a square cover thumbnail (browse grid).
pub fn paint_cover_chrome(
    ui: &egui::Ui,
    rect: egui::Rect,
    palette: &SkinPalette,
    decor: &DecorOpts,
) {
    let corner = card_corner_radius(palette.decor);
    let painter = ui.painter();
    match palette.decor {
        CardDecorStyle::Clean => {}
        CardDecorStyle::DropShadow => {
            let shadow_color =
                Color32::from_rgba_unmultiplied(0, 0, 0, if palette.is_light { 70 } else { 150 });
            painter.rect_filled(rect.translate(egui::vec2(3.0, 4.0)), corner, shadow_color);
        }
        CardDecorStyle::DoubleFrame => {
            let shadow_color = Color32::from_rgba_unmultiplied(
                palette.border.r(),
                palette.border.g(),
                palette.border.b(),
                68,
            );
            painter.rect_filled(rect.translate(egui::vec2(2.0, 3.0)), corner, shadow_color);
        }
        CardDecorStyle::NeonGlow => {
            painter.rect_filled(
                rect.expand(4.0),
                CornerRadius::same(10),
                Color32::from_rgba_unmultiplied(
                    palette.accent.r(),
                    palette.accent.g(),
                    palette.accent.b(),
                    if palette.is_light { 55 } else { 95 },
                ),
            );
        }
        CardDecorStyle::LcarsBracket => {
            painter.rect_filled(
                rect.expand(2.0),
                CornerRadius::same(16),
                Color32::from_rgba_unmultiplied(
                    palette.accent.r(),
                    palette.accent.g(),
                    palette.accent.b(),
                    45,
                ),
            );
        }
    }
    painter.rect_filled(rect, corner, palette.card);
    painter.rect_stroke(
        rect,
        corner,
        Stroke::new(
            card_outer_stroke_width(decor, palette.decor),
            card_border_color(palette),
        ),
        StrokeKind::Inside,
    );
    match palette.decor {
        CardDecorStyle::DoubleFrame => paint_ornate_double_border(painter, rect, palette),
        CardDecorStyle::LcarsBracket => {
            let bar_w = 5.5_f32;
            let left_bar = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 1.0, rect.top() + 8.0),
                egui::pos2(rect.left() + bar_w, rect.bottom() - 8.0),
            );
            painter.rect_filled(left_bar, CornerRadius::same(3), palette.accent);
            let top_pill = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 10.0, rect.top() + 1.0),
                egui::pos2(
                    (rect.left() + 68.0).min(rect.right() - 12.0),
                    rect.top() + 4.5,
                ),
            );
            painter.rect_filled(top_pill, CornerRadius::same(2), palette.accent_dim);
        }
        CardDecorStyle::NeonGlow => {
            painter.rect_stroke(
                rect.shrink(2.0),
                CornerRadius::same(7),
                Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(
                        palette.accent_dim.r(),
                        palette.accent_dim.g(),
                        palette.accent_dim.b(),
                        120,
                    ),
                ),
                StrokeKind::Inside,
            );
        }
        _ => {}
    }
}

/// Paint the skin backdrop over one rect. The caller passes the page area, never
/// the whole window: the menu bar and search row are painted before this runs and
/// must not be covered.
fn backdrop_alpha(base: u8, amount: f32) -> u8 {
    ((f32::from(base) * amount).round() as i32).clamp(0, 255) as u8
}

pub fn paint_backdrop(
    ui: &egui::Ui,
    palette: &SkinPalette,
    rect: egui::Rect,
    decor: &DecorOpts,
    time_sec: f32,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, palette.canvas);
    let amount = decor.amount();
    if amount <= 0.01 {
        return;
    }
    match palette.backdrop {
        BackdropStyle::Solid => {}
        BackdropStyle::BrushedMetal => {
            let step = 4.0_f32;
            let mut y = rect.top();
            let mut row = 0u32;
            while y < rect.bottom() {
                let base_a = if row.is_multiple_of(3) {
                    115
                } else if row.is_multiple_of(2) {
                    68
                } else {
                    36
                };
                let alpha = backdrop_alpha(base_a, amount);
                let col = if palette.is_light {
                    Color32::from_rgba_unmultiplied(15, 23, 42, alpha)
                } else {
                    Color32::from_rgba_unmultiplied(226, 232, 240, alpha)
                };
                painter.line_segment(
                    [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                    Stroke::new(1.6, col),
                );
                y += step;
                row += 1;
            }
        }
        BackdropStyle::CarbonWeave => {
            let step = 14.0_f32;
            let col_a = Color32::from_rgba_unmultiplied(
                palette.accent.r(),
                palette.accent.g(),
                palette.accent.b(),
                backdrop_alpha(if palette.is_light { 110 } else { 120 }, amount),
            );
            let col_b = Color32::from_rgba_unmultiplied(
                palette.accent_dim.r(),
                palette.accent_dim.g(),
                palette.accent_dim.b(),
                backdrop_alpha(if palette.is_light { 78 } else { 88 }, amount),
            );
            let h = rect.height();
            let mut x = rect.left() - h;
            let mut idx = 0u32;
            while x < rect.right() + h {
                let col = if idx.is_multiple_of(2) { col_a } else { col_b };
                painter.line_segment(
                    [egui::pos2(x, rect.top()), egui::pos2(x + h, rect.bottom())],
                    Stroke::new(2.8, col),
                );
                x += step;
                idx += 1;
            }
        }
        BackdropStyle::SparkleClub => {
            for i in 0..48u32 {
                let seed_x = ((i.wrapping_mul(73856093) ^ 0x5A17) % 1000) as f32 / 1000.0;
                let seed_y = ((i.wrapping_mul(19349663) ^ 0x2F91) % 1000) as f32 / 1000.0;
                let phase = (i as f32) * 1.13 + time_sec * (2.0 + (i % 5) as f32 * 0.45);
                let twinkle = (phase.sin() * 0.5 + 0.5).powf(1.8);
                let x = rect.left() + seed_x * rect.width();
                let y = rect.top() + seed_y * rect.height();
                let col = if i % 3 == 0 {
                    palette.accent
                } else if i % 3 == 1 {
                    palette.accent_dim
                } else {
                    palette.kind_video
                };
                let alpha = backdrop_alpha((70.0 + 185.0 * twinkle) as u8, amount);
                let c = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), alpha);
                let sz = (2.2 + 4.4 * twinkle) * 0.55;
                painter.circle_filled(egui::pos2(x, y), sz, c);
                if twinkle > 0.40 {
                    painter.line_segment(
                        [egui::pos2(x - sz * 2.0, y), egui::pos2(x + sz * 2.0, y)],
                        Stroke::new(1.5, c),
                    );
                    painter.line_segment(
                        [egui::pos2(x, y - sz * 2.0), egui::pos2(x, y + sz * 2.0)],
                        Stroke::new(1.5, c),
                    );
                }
            }
        }
        BackdropStyle::StarfieldWarp => {
            let grid_step = 48.0_f32;
            let grid_col = Color32::from_rgba_unmultiplied(
                palette.accent.r(),
                palette.accent.g(),
                palette.accent.b(),
                backdrop_alpha(48, amount),
            );
            let mut gx = rect.left();
            while gx < rect.right() {
                painter.line_segment(
                    [egui::pos2(gx, rect.top()), egui::pos2(gx, rect.bottom())],
                    Stroke::new(1.0, grid_col),
                );
                gx += grid_step;
            }
            let mut gy = rect.top();
            while gy < rect.bottom() {
                painter.line_segment(
                    [egui::pos2(rect.left(), gy), egui::pos2(rect.right(), gy)],
                    Stroke::new(1.0, grid_col),
                );
                gy += grid_step;
            }
            let center = rect.center();
            let max_r = rect.width().hypot(rect.height()) * 0.55;
            for i in 0..90u32 {
                let angle =
                    ((i.wrapping_mul(2654435761) % 3600) as f32 / 3600.0) * std::f32::consts::TAU;
                let speed = 0.14 + (i % 7) as f32 * 0.04;
                let depth = ((i as f32 * 0.173) + time_sec * speed).fract();
                let r0 = depth * depth * max_r;
                let streak = (10.0 + 48.0 * depth) * (0.7 + 0.35 * amount);
                let dir = egui::vec2(angle.cos(), angle.sin());
                let p0 = center + dir * r0;
                let p1 = center + dir * (r0 + streak);
                let col = if i % 4 == 0 {
                    palette.accent
                } else if i % 4 == 1 {
                    palette.accent_dim
                } else if i % 4 == 2 {
                    palette.kind_video
                } else {
                    Color32::WHITE
                };
                let alpha = backdrop_alpha((60.0 + 190.0 * depth) as u8, amount);
                painter.line_segment(
                    [p0, p1],
                    Stroke::new(
                        1.0 + 1.8 * depth,
                        Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), alpha),
                    ),
                );
            }
        }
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
            let tile = 54.0_f32;
            let gold = palette.border;
            let line_col = Color32::from_rgba_unmultiplied(
                gold.r(),
                gold.g(),
                gold.b(),
                backdrop_alpha(115, amount),
            );
            let accent_col = Color32::from_rgba_unmultiplied(
                palette.accent.r(),
                palette.accent.g(),
                palette.accent.b(),
                backdrop_alpha(72, amount),
            );
            let mut y = rect.top() - tile;
            let mut row = 0u32;
            while y < rect.bottom() + tile {
                let mut x = rect.left() - tile
                    + if row.is_multiple_of(2) {
                        0.0
                    } else {
                        tile * 0.5
                    };
                while x < rect.right() + tile {
                    let cx = x + tile * 0.5;
                    let cy = y + tile * 0.5;
                    let r = tile * 0.44;
                    let top = egui::pos2(cx, cy - r);
                    let right = egui::pos2(cx + r, cy);
                    let bot = egui::pos2(cx, cy + r);
                    let left = egui::pos2(cx - r, cy);
                    painter.line_segment([top, right], Stroke::new(1.6, line_col));
                    painter.line_segment([right, bot], Stroke::new(1.6, line_col));
                    painter.line_segment([bot, left], Stroke::new(1.6, line_col));
                    painter.line_segment([left, top], Stroke::new(1.6, line_col));
                    painter.circle_stroke(egui::pos2(cx, cy), r * 0.42, Stroke::new(1.5, line_col));
                    painter.circle_filled(egui::pos2(cx, cy), r * 0.16, accent_col);
                    x += tile;
                }
                y += tile * 0.85;
                row += 1;
            }
        }
        BackdropStyle::RobotCircuit => {
            let tile = 96.0_f32;
            let trace_col = Color32::from_rgba_unmultiplied(
                palette.accent.r(),
                palette.accent.g(),
                palette.accent.b(),
                backdrop_alpha(58, amount),
            );
            let node_col = Color32::from_rgba_unmultiplied(
                palette.accent_dim.r(),
                palette.accent_dim.g(),
                palette.accent_dim.b(),
                backdrop_alpha(72, amount),
            );
            let chassis_col = Color32::from_rgba_unmultiplied(
                palette.border.r(),
                palette.border.g(),
                palette.border.b(),
                backdrop_alpha(68, amount),
            );
            let mut row = 0u32;
            let mut y = rect.top();
            while y < rect.bottom() + tile {
                let mut col = 0u32;
                let mut x = rect.left();
                while x < rect.right() + tile {
                    let cx = x + tile * 0.5;
                    let cy = y + tile * 0.5;
                    let p0 = egui::pos2(x + 8.0, y + 18.0);
                    let p1 = egui::pos2(x + tile * 0.42, y + 18.0);
                    let p2 = egui::pos2(x + tile * 0.58, y + 34.0);
                    let p3 = egui::pos2(x + tile - 10.0, y + 34.0);
                    painter.line_segment([p0, p1], Stroke::new(1.3, trace_col));
                    painter.line_segment([p1, p2], Stroke::new(1.3, trace_col));
                    painter.line_segment([p2, p3], Stroke::new(1.3, trace_col));
                    painter.circle_stroke(p0, 3.0, Stroke::new(1.2, node_col));
                    painter.circle_filled(p3, 2.4, trace_col);
                    if (row + col).is_multiple_of(2) {
                        let gr = 14.0_f32;
                        painter.circle_stroke(
                            egui::pos2(cx, cy + 14.0),
                            gr,
                            Stroke::new(1.3, chassis_col),
                        );
                        painter.circle_stroke(
                            egui::pos2(cx, cy + 14.0),
                            5.0,
                            Stroke::new(1.1, trace_col),
                        );
                        for tooth in 0..6u32 {
                            let ang =
                                (tooth as f32) * std::f32::consts::FRAC_PI_3 + time_sec * 0.12;
                            let a = egui::pos2(cx + ang.cos() * gr, cy + 14.0 + ang.sin() * gr);
                            let b = egui::pos2(
                                cx + ang.cos() * (gr + 4.5),
                                cy + 14.0 + ang.sin() * (gr + 4.5),
                            );
                            painter.line_segment([a, b], Stroke::new(2.0, chassis_col));
                        }
                    } else {
                        let head = egui::Rect::from_center_size(
                            egui::pos2(cx, cy + 16.0),
                            egui::vec2(26.0, 20.0),
                        );
                        painter.rect_stroke(
                            head,
                            CornerRadius::same(4),
                            Stroke::new(1.3, chassis_col),
                            StrokeKind::Inside,
                        );
                        painter.line_segment(
                            [egui::pos2(cx, head.top()), egui::pos2(cx, head.top() - 7.0)],
                            Stroke::new(1.2, chassis_col),
                        );
                        painter.circle_filled(egui::pos2(cx, head.top() - 8.5), 2.2, node_col);
                        painter.circle_filled(egui::pos2(cx - 5.5, cy + 15.5), 2.2, trace_col);
                        painter.circle_filled(egui::pos2(cx + 5.5, cy + 15.5), 2.2, trace_col);
                    }
                    x += tile;
                    col += 1;
                }
                y += tile;
                row += 1;
            }
        }
    }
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
pub struct DashKpi {
    pub label: String,
    pub value: String,
    pub sub: String,
    pub accent: Color32,
}

const KPI_MIN_WIDTH: f32 = 148.0;
const STATS_CARD_MIN_WIDTH: f32 = 212.0;

/// Column count for statistics library/drive cards from the pane width.
pub fn stats_card_columns(available: f32, gap: f32) -> usize {
    let fit = ((available + gap) / (STATS_CARD_MIN_WIDTH + gap)).floor();
    (fit as usize).clamp(1, 5)
}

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
                                egui::RichText::new(item.label.as_str())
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

/// Width below which the hero stacks: title block on top, action buttons in
/// a wrapping row underneath, instead of buttons squeezed at the right.
pub fn hero_stacks_buttons(width: f32) -> bool {
    width.is_finite() && width < 760.0
}

/// Dashboard title strip (KPI tiles below hold the numbers). Taller than a
/// toolbar on purpose: title, two explainer lines, live hint. The action
/// buttons sit at the right on wide windows and wrap into a second row under
/// the title when the window is squeezed.
pub fn dashboard_header(
    ui: &mut egui::Ui,
    palette: &SkinPalette,
    title: &str,
    tagline: &str,
    about: &[String],
    hint: &str,
    actions: impl FnOnce(&mut egui::Ui),
) {
    let narrow = hero_stacks_buttons(ui.available_width());
    let resp = egui::Frame::new()
        .fill(palette.card)
        .stroke(Stroke::new(1.0, shell_divider_color(palette)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(16, 14))
        .show(ui, |ui| {
            // Title block: logo mark plus title and tagline, shared by both
            // layouts so the text never changes shape between them.
            let title_block = |ui: &mut egui::Ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let (mark_rect, _) =
                    ui.allocate_exact_size(egui::vec2(44.0, 44.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(mark_rect, CornerRadius::same(8), palette.accent);
                let on_mark = if palette.is_light {
                    Color32::WHITE
                } else {
                    palette.canvas
                };
                ui.painter().text(
                    mark_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "M",
                    egui::FontId::new(24.0, egui::FontFamily::Proportional),
                    on_mark,
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        egui::RichText::new(title)
                            .size(22.0)
                            .strong()
                            .color(palette.text),
                    );
                    ui.label(
                        egui::RichText::new(tagline)
                            .size(12.5)
                            .color(palette.accent_dim),
                    );
                });
            };
            if narrow {
                ui.horizontal(|ui| {
                    title_block(ui);
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    actions(ui);
                });
            } else {
                ui.horizontal(|ui| {
                    title_block(ui);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        actions(ui);
                    });
                });
            }
            for (idx, line) in about.iter().enumerate() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                if idx == 0 {
                    ui.add_space(6.0);
                }
                ui.label(egui::RichText::new(line).size(12.0).color(palette.text));
            }
            if !hint.is_empty() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(hint).size(11.5).color(dim_text(ui)));
            }
        });
    let rect = resp.response.rect;
    ui.painter().rect_filled(
        egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + 2.0)),
        CornerRadius {
            nw: 8,
            ne: 8,
            sw: 0,
            se: 0,
        },
        palette.accent,
    );
}

/// One pillar tile on the dashboard (video, audio, pictures, text).
pub struct DashMediaPillar {
    pub title: String,
    pub subtitle: String,
    pub count: usize,
    pub detail: String,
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
                            egui::RichText::new(pillar.title.as_str())
                                .size(13.0)
                                .strong()
                                .color(pillar.accent),
                        );
                        ui.label(
                            egui::RichText::new(pillar.subtitle.as_str())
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
                                egui::RichText::new(pillar.detail.as_str())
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
    ui.visuals().weak_text_color.unwrap_or_else(|| {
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
    fn hero_stacks_buttons_only_when_squeezed() {
        assert!(!hero_stacks_buttons(1200.0));
        assert!(!hero_stacks_buttons(760.0));
        assert!(hero_stacks_buttons(759.0));
        assert!(hero_stacks_buttons(400.0));
        assert!(!hero_stacks_buttons(f32::INFINITY));
    }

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

    /// Every non-ASCII character in the UI sources must exist in the installed
    /// font set. Replaces the old allowlist, which existed because no system
    /// font was installed and anything outside a short list was tofu. Now the
    /// font decides; a character it cannot draw is still a defect.
    #[test]
    fn every_ui_source_glyph_is_drawable() {
        let ctx = egui::Context::default();
        craft_fonts::install(&ctx);
        let mut out = ctx.run_ui(Default::default(), |_ctx| {});
        out.textures_delta.clear();
        let font = egui::FontId::proportional(16.0);
        for (name, src) in [
            ("app.rs", include_str!("app.rs")),
            ("theme.rs", include_str!("theme.rs")),
            ("skins.rs", include_str!("skins.rs")),
            ("covers.rs", include_str!("covers.rs")),
            ("library.rs", include_str!("library.rs")),
            ("reader.rs", include_str!("reader.rs")),
        ] {
            let missing = ctx.fonts_mut(|fonts| {
                let mut missing: Vec<char> = Vec::new();
                for ch in src.chars() {
                    if ch.is_ascii() || ch.is_control() {
                        continue;
                    }
                    if !fonts.has_glyph(&font, ch) && !missing.contains(&ch) {
                        missing.push(ch);
                    }
                }
                missing
            });
            assert!(
                missing.is_empty(),
                "{name} uses glyphs the fonts cannot draw: {missing:?}"
            );
        }
    }

    /// A locale is offered only when the fonts draw its script.
    #[test]
    fn every_offered_locale_has_a_font() {
        let ctx = egui::Context::default();
        craft_fonts::install(&ctx);
        let mut out = ctx.run_ui(Default::default(), |_ctx| {});
        out.textures_delta.clear();
        let font = egui::FontId::proportional(16.0);
        for lang in magpiecraft_core::i18n::offered() {
            use magpiecraft_core::i18n::Lang;
            // The Han, Kana and Hangul faces come from the operating system.
            if matches!(lang, Lang::Ja | Lang::Ko | Lang::Zh) && !craft_fonts::cjk_available() {
                continue;
            }
            let sample = match lang {
                magpiecraft_core::i18n::Lang::En
                | magpiecraft_core::i18n::Lang::De
                | magpiecraft_core::i18n::Lang::Fr
                | magpiecraft_core::i18n::Lang::Es => "Aaß€",
                magpiecraft_core::i18n::Lang::Ja => "漢字かな",
                magpiecraft_core::i18n::Lang::Ko => "한글",
                magpiecraft_core::i18n::Lang::Zh => "漢字中文",
            };
            let ok = ctx.fonts_mut(|fonts| fonts.has_glyphs(&font, sample));
            assert!(
                ok,
                "{lang:?} is offered but the fonts have no glyph for {sample:?}"
            );
        }
    }
}
