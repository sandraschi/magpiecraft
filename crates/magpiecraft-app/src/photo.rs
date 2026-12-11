//! In-app photo viewer and folder slideshow (no VLC / OS handoff).
//!
//! Decodes on a worker thread; uses the `image` crate via core helpers and
//! `fast_image_resize` for downscaling large files before GPU upload.

use crate::reader::Action;
use crate::skins::SkinPalette;
use fast_image_resize as fir;
use fast_image_resize::images::Image as FirImage;
use image::DynamicImage;
use magpiecraft_core::images;
use magpiecraft_core::{Catalog, MediaKind};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::thread;
use std::time::{Duration, Instant};

const ZOOM_MIN: f32 = 0.25;
const ZOOM_MAX: f32 = 8.0;
const MAX_TEXTURE_EDGE: u32 = 4096;
const SLIDE_SEC_MIN: f32 = 2.0;
const SLIDE_SEC_MAX: f32 = 30.0;
const SLIDE_SEC_DEFAULT: f32 = 5.0;

struct LoadDone {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

struct Slideshow {
    keys: Vec<String>,
    index: usize,
    playing: bool,
    seconds_per_slide: f32,
    slide_started: Instant,
}

impl Slideshow {
    fn new(keys: Vec<String>, start_key: &str, autoplay: bool) -> Self {
        let mut keys = keys;
        if keys.is_empty() {
            keys.push(start_key.to_string());
        }
        let index = keys.iter().position(|k| k == start_key).unwrap_or(0);
        let multi = keys.len() > 1;
        Self {
            keys,
            index,
            playing: autoplay && multi,
            seconds_per_slide: SLIDE_SEC_DEFAULT,
            slide_started: Instant::now(),
        }
    }

    fn len(&self) -> usize {
        self.keys.len()
    }

    fn current_key(&self) -> &str {
        &self.keys[self.index]
    }

    fn step_index(&mut self, delta: isize) -> bool {
        if self.keys.len() <= 1 {
            return false;
        }
        let len = self.keys.len() as isize;
        let next = (self.index as isize + delta).rem_euclid(len) as usize;
        if next == self.index {
            return false;
        }
        self.index = next;
        self.slide_started = Instant::now();
        true
    }

    fn progress(&self) -> f32 {
        if !self.playing || self.keys.len() <= 1 {
            return 0.0;
        }
        (self.slide_started.elapsed().as_secs_f32() / self.seconds_per_slide).clamp(0.0, 1.0)
    }
}

pub struct PhotoView {
    key: String,
    title: String,
    #[allow(dead_code)]
    path: PathBuf,
    error: Option<String>,
    zoom: f32,
    pan: egui::Vec2,
    dragging: bool,
    drag_origin: egui::Pos2,
    pan_origin: egui::Vec2,
    done_rx: Receiver<Result<LoadDone, String>>,
    texture: Option<egui::TextureHandle>,
    tex_w: u32,
    tex_h: u32,
    escape_requested: bool,
    slideshow: Slideshow,
    controls_visible: bool,
}

/// Wheel zoom on the photo canvas (fit = 1.0).
pub fn photo_zoom_step(scroll_y: f32, current: f32) -> f32 {
    if scroll_y.abs() < 0.01 {
        return current;
    }
    let factor = if scroll_y > 0.0 { 1.0 / 1.12 } else { 1.12 };
    (current * factor).clamp(ZOOM_MIN, ZOOM_MAX)
}

fn pointer_in_rect(ctx: &egui::Context, rect: egui::Rect) -> bool {
    ctx.input(|i| {
        i.pointer
            .latest_pos()
            .or(i.pointer.hover_pos())
            .is_some_and(|p| rect.contains(p))
    })
}

/// Vertical wheel lines/points while the pointer is over `rect`.
fn wheel_scroll_y(ctx: &egui::Context, rect: egui::Rect) -> f32 {
    if !pointer_in_rect(ctx, rect) {
        return 0.0;
    }
    ctx.input(|i| {
        let mut y = i.smooth_scroll_delta().y;
        if y.abs() < 0.01 {
            for event in &i.events {
                if let egui::Event::MouseWheel { delta, .. } = event {
                    y += delta.y;
                }
            }
        }
        y
    })
}

fn at_default_view(zoom: f32, pan: egui::Vec2) -> bool {
    zoom <= 1.02 && pan.length_sq() < 4.0
}

fn resize_for_display(img: DynamicImage, max_edge: u32) -> Result<image::RgbaImage, String> {
    let w = img.width();
    let h = img.height();
    if w == 0 || h == 0 {
        return Err("image has zero size".to_string());
    }
    let long = w.max(h);
    if long <= max_edge {
        return Ok(img.to_rgba8());
    }
    let scale = f64::from(max_edge) / f64::from(long);
    let tw = ((f64::from(w) * scale).round() as u32).max(1);
    let th = ((f64::from(h) * scale).round() as u32).max(1);
    let src = img.to_rgba8();
    let src_img = FirImage::from_vec_u8(w, h, src.into_raw(), fir::PixelType::U8x4)
        .map_err(|e| e.to_string())?;
    let mut dst = FirImage::new(tw, th, fir::PixelType::U8x4);
    let mut resizer = fir::Resizer::new();
    resizer
        .resize(
            &src_img,
            &mut dst,
            &fir::ResizeOptions::new()
                .resize_alg(fir::ResizeAlg::Convolution(fir::FilterType::Lanczos3)),
        )
        .map_err(|e| e.to_string())?;
    let (dw, dh) = (dst.width(), dst.height());
    let buf = dst.into_vec();
    image::RgbaImage::from_raw(dw, dh, buf)
        .ok_or_else(|| "resize produced invalid buffer".to_string())
}

fn spawn_decode(path: PathBuf) -> Receiver<Result<LoadDone, String>> {
    let (done_tx, done_rx) = channel::<Result<LoadDone, String>>();
    thread::spawn(move || {
        let out = std::fs::read(&path)
            .map_err(|e| format!("read {}: {e}", path.display()))
            .and_then(|bytes| {
                images::decode(&bytes)
                    .map_err(|e| e.to_string())
                    .and_then(|img| resize_for_display(img, MAX_TEXTURE_EDGE))
            })
            .map(|rgba| LoadDone {
                width: rgba.width(),
                height: rgba.height(),
                rgba: rgba.into_raw(),
            });
        let _ = done_tx.send(out);
    });
    done_rx
}

fn error_view(key: &str, title: String, message: String) -> PhotoView {
    PhotoView {
        key: key.to_string(),
        title,
        path: PathBuf::new(),
        error: Some(message),
        zoom: 1.0,
        pan: egui::Vec2::ZERO,
        dragging: false,
        drag_origin: egui::Pos2::ZERO,
        pan_origin: egui::Vec2::ZERO,
        done_rx: channel::<Result<LoadDone, String>>().1,
        texture: None,
        tex_w: 0,
        tex_h: 0,
        escape_requested: false,
        slideshow: Slideshow::new(vec![key.to_string()], key, false),
        controls_visible: true,
    }
}

impl PhotoView {
    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn zoom_factor(&self) -> f32 {
        self.zoom
    }

    pub fn zoom_in(&mut self) {
        self.zoom = photo_zoom_step(-10.0, self.zoom);
    }

    pub fn zoom_out(&mut self) {
        self.zoom = photo_zoom_step(10.0, self.zoom);
    }

    pub fn zoom_reset(&mut self) {
        self.zoom = 1.0;
        self.pan = egui::Vec2::ZERO;
    }

    pub fn open_slideshow(catalog: &Catalog, key: &str, keys: Vec<String>, autoplay: bool) -> Self {
        let slideshow = Slideshow::new(keys, key, autoplay);
        Self::begin_load(catalog, slideshow)
    }

    fn begin_load(catalog: &Catalog, slideshow: Slideshow) -> Self {
        let key = slideshow.current_key().to_string();
        let item = match catalog.item(&key) {
            Ok(i) => i,
            Err(e) => {
                return error_view(&key, String::new(), format!("cannot open photo: {e}"));
            }
        };
        if item.kind != MediaKind::Photo {
            return error_view(
                &key,
                item.title,
                format!("{} is not a photo item", item.kind.as_str()),
            );
        }
        let path = match catalog.item_file(&key) {
            Ok(p) => p,
            Err(e) => {
                return error_view(&key, item.title, format!("cannot open photo: {e}"));
            }
        };
        let done_rx = spawn_decode(path.clone());
        PhotoView {
            key,
            title: item.title,
            path,
            error: None,
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            dragging: false,
            drag_origin: egui::Pos2::ZERO,
            pan_origin: egui::Vec2::ZERO,
            done_rx,
            texture: None,
            tex_w: 0,
            tex_h: 0,
            escape_requested: false,
            slideshow,
            controls_visible: true,
        }
    }

    fn reload_current(&mut self, catalog: &Catalog) {
        self.zoom = 1.0;
        self.pan = egui::Vec2::ZERO;
        self.dragging = false;
        self.texture = None;
        self.tex_w = 0;
        self.tex_h = 0;
        self.error = None;
        let key = self.slideshow.current_key().to_string();
        let item = match catalog.item(&key) {
            Ok(i) => i,
            Err(e) => {
                self.error = Some(format!("cannot open photo: {e}"));
                self.key = key;
                self.title.clear();
                return;
            }
        };
        if item.kind != MediaKind::Photo {
            self.error = Some(format!("{} is not a photo item", item.kind.as_str()));
            self.key = key;
            self.title = item.title;
            return;
        }
        let path = match catalog.item_file(&key) {
            Ok(p) => p,
            Err(e) => {
                self.error = Some(format!("cannot open photo: {e}"));
                self.key = key;
                self.title = item.title;
                return;
            }
        };
        self.key = key;
        self.title = item.title;
        self.path = path.clone();
        self.done_rx = spawn_decode(path);
    }

    fn step_slide(&mut self, catalog: &Catalog, delta: isize) {
        if self.slideshow.step_index(delta) {
            self.reload_current(catalog);
        }
    }

    fn poll_texture(&mut self, ctx: &egui::Context) {
        while let Ok(result) = self.done_rx.try_recv() {
            match result {
                Ok(done) => {
                    self.tex_w = done.width;
                    self.tex_h = done.height;
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [done.width as usize, done.height as usize],
                        &done.rgba,
                    );
                    self.texture = Some(ctx.load_texture(
                        format!("photo:{}", self.key),
                        image,
                        egui::TextureOptions::LINEAR,
                    ));
                }
                Err(e) => self.error = Some(e),
            }
        }
    }

    fn tick_slideshow(&mut self, ctx: &egui::Context, catalog: &Catalog) {
        if !self.slideshow.playing || self.slideshow.len() <= 1 {
            return;
        }
        if self.texture.is_none() || self.error.is_some() {
            return;
        }
        if self.slideshow.slide_started.elapsed().as_secs_f32() >= self.slideshow.seconds_per_slide
        {
            self.step_slide(catalog, 1);
        }
        let remaining =
            self.slideshow.seconds_per_slide - self.slideshow.slide_started.elapsed().as_secs_f32();
        let wait = remaining.clamp(0.05, 0.5);
        ctx.request_repaint_after(Duration::from_secs_f32(wait));
    }

    #[allow(clippy::too_many_arguments)] // one photo view: ui, viewport, skin, engine, state, locale
    fn paint_slideshow_bar(
        &mut self,
        ui: &mut egui::Ui,
        bar_rect: egui::Rect,
        palette: &SkinPalette,
        catalog: &Catalog,
        viewer_fullscreen: bool,
        action: &mut Action,
        loc: magpiecraft_core::i18n::Lang,
    ) {
        let bar_h = 52.0;
        let bar = egui::Rect::from_min_size(
            egui::pos2(bar_rect.left(), bar_rect.bottom() - bar_h),
            egui::vec2(bar_rect.width(), bar_h),
        );
        ui.painter()
            .rect_filled(bar, 0.0, egui::Color32::from_black_alpha(190));
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if ui.button(tl!(loc, "◀ Prev")).clicked() {
                    self.step_slide(catalog, -1);
                }
                let play_label = if self.slideshow.playing {
                    tl!(loc, "⏸ Pause")
                } else {
                    tl!(loc, "▶ Play")
                };
                if ui.button(play_label).clicked() {
                    self.slideshow.playing = !self.slideshow.playing;
                    self.slideshow.slide_started = Instant::now();
                }
                if ui.button(tl!(loc, "Next ▶")).clicked() {
                    self.step_slide(catalog, 1);
                }
                if self.slideshow.len() > 1 {
                    ui.separator();
                    ui.label(
                        egui::RichText::new(format!(
                            "{} / {}",
                            self.slideshow.index + 1,
                            self.slideshow.len()
                        ))
                        .color(palette.text),
                    );
                    let mut secs = self.slideshow.seconds_per_slide;
                    ui.add(
                        egui::Slider::new(&mut secs, SLIDE_SEC_MIN..=SLIDE_SEC_MAX)
                            .logarithmic(true)
                            .text(tl!(loc, "sec")),
                    );
                    self.slideshow.seconds_per_slide = secs;
                    let progress = self.slideshow.progress();
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(120.0, 6.0), egui::Sense::hover());
                    let fill = egui::Rect::from_min_size(
                        rect.min,
                        egui::vec2(rect.width() * progress, rect.height()),
                    );
                    ui.painter()
                        .rect_filled(rect, 2.0, palette.text_dim.gamma_multiply(0.35));
                    ui.painter().rect_filled(fill, 2.0, palette.accent);
                }
                ui.separator();
                let fs_label = if viewer_fullscreen {
                    tl!(loc, "Exit fullscreen")
                } else {
                    tl!(loc, "Fullscreen")
                };
                if ui.button(fs_label).on_hover_text("F11").clicked() {
                    *action = Action::ToggleFullscreen;
                }
            });
        });
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        viewport: egui::Rect,
        palette: &SkinPalette,
        catalog: &Catalog,
        viewer_fullscreen: bool,
        loc: magpiecraft_core::i18n::Lang,
    ) -> Action {
        self.poll_texture(ui.ctx());
        self.tick_slideshow(ui.ctx(), catalog);

        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            if viewer_fullscreen {
                return Action::ToggleFullscreen;
            }
            self.escape_requested = true;
        }
        if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
            self.step_slide(catalog, -1);
        }
        if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
            self.step_slide(catalog, 1);
        }
        if ui.input(|i| i.key_pressed(egui::Key::Space)) {
            self.slideshow.playing = !self.slideshow.playing;
            self.slideshow.slide_started = Instant::now();
        }

        if self.escape_requested {
            return Action::Back;
        }

        if ui.rect_contains_pointer(viewport) {
            self.controls_visible = true;
        }

        let mut action = Action::None;

        ui.painter().rect_filled(viewport, 0.0, palette.canvas);

        ui.scope_builder(egui::UiBuilder::new().max_rect(viewport), |ui| {
            let chrome_h = if self.controls_visible { 28.0 } else { 0.0 };
            let canvas = egui::Rect::from_min_max(
                egui::pos2(viewport.left(), viewport.top() + chrome_h),
                egui::pos2(viewport.right(), viewport.bottom()),
            );

            if self.controls_visible {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&self.title)
                            .strong()
                            .color(palette.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(tl!(
                                loc,
                                "Wheel zoom / Space play / Left-Right / F11 fullscreen / Esc back"
                            ))
                            .small()
                            .color(palette.text_dim),
                        );
                    });
                });
            }

            if let Some(err) = &self.error {
                ui.label(egui::RichText::new(err).color(palette.accent));
            } else {
                let inner = egui::Rect::from_min_max(
                    canvas.left_top(),
                    egui::pos2(
                        canvas.right(),
                        canvas.bottom() - if self.controls_visible { 52.0 } else { 0.0 },
                    ),
                );
                let response = ui.allocate_rect(inner, egui::Sense::click_and_drag());
                if let Some(tex) = &self.texture {
                    let size = tex.size_vec2();
                    let base_scale = (inner.width() / size.x).min(inner.height() / size.y);
                    let scale = base_scale * self.zoom;
                    let draw_size = size * scale;
                    let center = inner.center() + self.pan;
                    let draw_rect = egui::Rect::from_center_size(center, draw_size);
                    ui.painter().image(
                        tex.id(),
                        draw_rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                    let scroll = wheel_scroll_y(ui.ctx(), inner);
                    if scroll.abs() > 0.01 {
                        self.zoom = photo_zoom_step(scroll, self.zoom);
                    }
                    let pinch = ui.input(|i| i.zoom_delta());
                    if (pinch - 1.0).abs() > 0.001 && pointer_in_rect(ui.ctx(), inner) {
                        self.zoom = (self.zoom * pinch).clamp(ZOOM_MIN, ZOOM_MAX);
                    }
                    if response.dragged() {
                        if !self.dragging {
                            self.dragging = true;
                            self.drag_origin =
                                response.interact_pointer_pos().unwrap_or(inner.center());
                            self.pan_origin = self.pan;
                        }
                        if let Some(pos) = response.interact_pointer_pos() {
                            self.pan = self.pan_origin + (pos - self.drag_origin);
                        }
                    } else if response.clicked()
                        && !self.dragging
                        && at_default_view(self.zoom, self.pan)
                    {
                        if let Some(pos) = response.interact_pointer_pos() {
                            let x = (pos.x - inner.left()) / inner.width();
                            if x < 0.28 {
                                self.step_slide(catalog, -1);
                            } else if x > 0.72 {
                                self.step_slide(catalog, 1);
                            }
                        }
                    } else {
                        self.dragging = false;
                    }
                    ui.ctx().request_repaint();
                } else {
                    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                        ui.centered_and_justified(|ui| {
                            ui.spinner();
                            ui.label(tl!(loc, "Loading photo..."));
                        });
                    });
                }
            }

            if self.controls_visible {
                self.paint_slideshow_bar(
                    ui,
                    viewport,
                    palette,
                    catalog,
                    viewer_fullscreen,
                    &mut action,
                    loc,
                );
            }
        });
        action
    }
}

#[cfg(test)]
mod tests {
    use super::{photo_zoom_step, Slideshow, ZOOM_MIN};

    #[test]
    fn photo_zoom_clamps_and_steps() {
        assert_eq!(photo_zoom_step(0.0, 1.0), 1.0);
        assert!((photo_zoom_step(-10.0, 1.0) - 1.12).abs() < 0.001);
        assert_eq!(photo_zoom_step(10.0, ZOOM_MIN), ZOOM_MIN);
    }

    #[test]
    fn slideshow_wraps_indices() {
        let keys = vec!["a".into(), "b".into(), "c".into()];
        let mut s = Slideshow::new(keys, "b", false);
        assert_eq!(s.current_key(), "b");
        assert!(s.step_index(1));
        assert_eq!(s.current_key(), "c");
        assert!(s.step_index(1));
        assert_eq!(s.current_key(), "a");
        assert!(s.step_index(-1));
        assert_eq!(s.current_key(), "c");
    }
}
