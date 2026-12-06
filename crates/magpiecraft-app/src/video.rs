//! In-app video viewer via [`ffmpeg-sidecar`](https://crates.io/crates/ffmpeg-sidecar).
//!
//! Decodes with the same **ffmpeg** binary MagpieCraft already invokes for
//! posters and audio transcode (not linked into the binary). Viewer audio is
//! muted for now; use the audio bar for music files.

use crate::reader::Action;
use crate::skins::SkinPalette;
use ffmpeg_sidecar::command::FfmpegCommand;
use magpiecraft_core::{Catalog, MediaKind};
use magpiecraft_tools::Toolchain;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const SEEK_STEP_SECS: f64 = 5.0;

enum DecoderMsg {
    Frame {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        timestamp_secs: f64,
    },
    Eof,
    Error(String),
}

enum DecoderCmd {
    StartAt(f64),
    StopSession,
    Shutdown,
}

struct DecoderHandle {
    cmd_tx: Sender<DecoderCmd>,
    thread: JoinHandle<()>,
}

impl DecoderHandle {
    fn spawn(ffmpeg: PathBuf, path: PathBuf) -> (Self, Receiver<DecoderMsg>) {
        let (frame_tx, frame_rx) = mpsc::channel();
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let thread = thread::spawn(move || decode_loop(ffmpeg, path, cmd_rx, frame_tx));
        (DecoderHandle { cmd_tx, thread }, frame_rx)
    }

    fn start_at(&self, secs: f64) {
        let _ = self.cmd_tx.send(DecoderCmd::StartAt(secs));
    }

    fn stop_session(&self) {
        let _ = self.cmd_tx.send(DecoderCmd::StopSession);
    }

    fn shutdown(self) {
        let _ = self.cmd_tx.send(DecoderCmd::Shutdown);
        let _ = self.thread.join();
    }
}

fn decode_loop(
    ffmpeg: PathBuf,
    path: PathBuf,
    cmd_rx: Receiver<DecoderCmd>,
    frame_tx: Sender<DecoderMsg>,
) {
    loop {
        let cmd = match cmd_rx.recv() {
            Ok(c) => c,
            Err(_) => break,
        };
        match cmd {
            DecoderCmd::Shutdown => break,
            DecoderCmd::StopSession => continue,
            DecoderCmd::StartAt(start_secs) => {
                let start_secs = start_secs.max(0.0);
                let mut cmd = FfmpegCommand::new_with_path(&ffmpeg);
                if start_secs > 0.01 {
                    cmd.seek(format!("{start_secs:.3}"));
                }
                cmd.input(&path)
                    .args(["-an", "-vf", "scale='min(1280,iw)':-2"])
                    .rawvideo();
                let mut child = match cmd.spawn() {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = frame_tx.send(DecoderMsg::Error(e.to_string()));
                        continue;
                    }
                };
                let iter = match child.iter() {
                    Ok(i) => i,
                    Err(e) => {
                        let _ = frame_tx.send(DecoderMsg::Error(e.to_string()));
                        continue;
                    }
                };
                for frame in iter.filter_frames() {
                    if cmd_rx.try_recv().ok().is_some_and(|c| matches!(c, DecoderCmd::StopSession | DecoderCmd::Shutdown | DecoderCmd::StartAt(_))) {
                        break;
                    }
                    let rgba = rgb24_to_rgba(&frame.data);
                    let ts = start_secs + f64::from(frame.timestamp);
                    if frame_tx
                        .send(DecoderMsg::Frame {
                            width: frame.width,
                            height: frame.height,
                            rgba,
                            timestamp_secs: ts,
                        })
                        .is_err()
                    {
                        return;
                    }
                }
                let _ = frame_tx.send(DecoderMsg::Eof);
            }
        }
    }
}

pub fn rgb24_to_rgba(rgb: &[u8]) -> Vec<u8> {
    let pixels = rgb.len() / 3;
    let mut rgba = Vec::with_capacity(pixels * 4);
    for chunk in rgb.chunks_exact(3) {
        rgba.extend_from_slice(chunk);
        rgba.push(255);
    }
    rgba
}

pub struct VideoView {
    key: String,
    title: String,
    #[allow(dead_code)]
    ffmpeg: PathBuf,
    #[allow(dead_code)]
    path: PathBuf,
    error: Option<String>,
    duration_secs: Option<f64>,
    position_secs: f64,
    playing: bool,
    frame_rx: Receiver<DecoderMsg>,
    decoder: Option<DecoderHandle>,
    texture: Option<egui::TextureHandle>,
    escape_requested: bool,
    controls_visible: bool,
}

impl VideoView {
    pub fn open(catalog: &Catalog, tools: &Toolchain, key: &str, start_secs: u64) -> Self {
        let item = match catalog.item(key) {
            Ok(i) => i,
            Err(e) => return error_view(key, String::new(), format!("cannot open video: {e}")),
        };
        if item.kind != MediaKind::Video {
            return error_view(
                key,
                item.title,
                format!("{} is not a video item", item.kind.as_str()),
            );
        }
        let path = match catalog.item_file(key) {
            Ok(p) => p,
            Err(e) => return error_view(key, item.title, format!("cannot open video: {e}")),
        };
        let ffmpeg = match tools.ffmpeg.clone() {
            Some(p) => p,
            None => {
                return error_view(
                    key,
                    item.title,
                    "video viewer needs ffmpeg on PATH or MAGPIECRAFT_FFMPEG (same as poster frames)"
                        .to_string(),
                );
            }
        };

        let duration_secs = item
            .progress
            .as_ref()
            .and_then(|p| p.duration_secs)
            .map(|d| d as f64);

        let start = start_secs as f64;
        let (decoder, frame_rx) = DecoderHandle::spawn(ffmpeg.clone(), path.clone());
        decoder.start_at(start);

        VideoView {
            key: key.to_string(),
            title: item.title,
            ffmpeg,
            path,
            error: None,
            duration_secs,
            position_secs: start,
            playing: true,
            frame_rx,
            decoder: Some(decoder),
            texture: None,
            escape_requested: false,
            controls_visible: true,
        }
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn position_secs(&self) -> f64 {
        self.position_secs
    }

    fn restart_at(&mut self, secs: f64) {
        self.position_secs = secs.max(0.0);
        self.playing = true;
        self.texture = None;
        if let Some(dec) = &self.decoder {
            dec.stop_session();
            dec.start_at(self.position_secs);
        }
    }

    fn toggle_play(&mut self) {
        if self.playing {
            self.playing = false;
            if let Some(dec) = &self.decoder {
                dec.stop_session();
            }
        } else {
            self.restart_at(self.position_secs);
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        viewport: egui::Rect,
        palette: &SkinPalette,
        viewer_fullscreen: bool,
    ) -> Action {
        self.poll_frames(ui.ctx());

        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            if viewer_fullscreen {
                return Action::ToggleFullscreen;
            }
            self.escape_requested = true;
        }
        if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
            self.restart_at((self.position_secs - SEEK_STEP_SECS).max(0.0));
        }
        if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
            let cap = self.duration_secs.unwrap_or(f64::MAX);
            self.restart_at((self.position_secs + SEEK_STEP_SECS).min(cap));
        }
        if ui.input(|i| i.key_pressed(egui::Key::Space)) {
            self.toggle_play();
        }

        if self.escape_requested {
            return Action::Back;
        }

        if ui.rect_contains_pointer(viewport) {
            self.controls_visible = true;
        }

        let mut action = Action::None;

        ui.painter()
            .rect_filled(viewport, 0.0, palette.canvas);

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
                            egui::RichText::new(
                                "Space play/pause · ←/→ seek · F11 fullscreen · Esc back (audio muted)",
                            )
                            .small()
                            .color(palette.text_dim),
                        );
                    });
                });
            }

            if let Some(err) = &self.error {
                ui.label(egui::RichText::new(err).color(palette.accent));
            } else if let Some(tex) = &self.texture {
                let inner = egui::Rect::from_min_max(
                    canvas.left_top(),
                    egui::pos2(
                        canvas.right(),
                        canvas.bottom() - if self.controls_visible { 52.0 } else { 0.0 },
                    ),
                );
                let size = tex.size_vec2();
                let scale = (inner.width() / size.x).min(inner.height() / size.y);
                let draw_rect =
                    egui::Rect::from_center_size(inner.center(), size * scale);
                ui.painter().image(
                    tex.id(),
                    draw_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                if self.playing {
                    ui.ctx().request_repaint_after(Duration::from_millis(16));
                }
            } else {
                ui.scope_builder(egui::UiBuilder::new().max_rect(canvas), |ui| {
                    ui.centered_and_justified(|ui| {
                        ui.spinner();
                        ui.label(if self.playing {
                            "Loading video…"
                        } else {
                            "Paused"
                        });
                    });
                });
            }

            if self.controls_visible {
                self.paint_transport(ui, viewport, palette, &mut action);
            }
        });
        let _ = viewer_fullscreen;
        action
    }

    fn paint_transport(
        &mut self,
        ui: &mut egui::Ui,
        viewport: egui::Rect,
        palette: &SkinPalette,
        action: &mut Action,
    ) {
        let bar_h = 52.0;
        let bar = egui::Rect::from_min_size(
            egui::pos2(viewport.left(), viewport.bottom() - bar_h),
            egui::vec2(viewport.width(), bar_h),
        );
        ui.painter()
            .rect_filled(bar, 0.0, egui::Color32::from_black_alpha(190));
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
            ui.horizontal_centered(|ui| {
                if ui.button("← Prev").clicked() {
                    self.restart_at((self.position_secs - SEEK_STEP_SECS).max(0.0));
                }
                let play_label = if self.playing { "⏸ Pause" } else { "▶ Play" };
                if ui.button(play_label).clicked() {
                    self.toggle_play();
                }
                if ui.button("Next →").clicked() {
                    let cap = self.duration_secs.unwrap_or(f64::MAX);
                    self.restart_at((self.position_secs + SEEK_STEP_SECS).min(cap));
                }
                ui.separator();
                let pos = format_time(self.position_secs);
                let dur = self
                    .duration_secs
                    .map(format_time)
                    .unwrap_or_else(|| "?".to_string());
                ui.label(egui::RichText::new(format!("{pos} / {dur}")).color(palette.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Fullscreen").clicked() {
                        *action = Action::ToggleFullscreen;
                    }
                    ui.label(
                        egui::RichText::new("Video · ffmpeg-sidecar")
                            .small()
                            .color(palette.text_dim),
                    );
                });
            });
        });
    }

    fn poll_frames(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.frame_rx.try_recv() {
            match msg {
                DecoderMsg::Frame {
                    width,
                    height,
                    rgba,
                    timestamp_secs,
                } => {
                    if !self.playing {
                        continue;
                    }
                    self.position_secs = timestamp_secs;
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [width as usize, height as usize],
                        &rgba,
                    );
                    self.texture = Some(ctx.load_texture(
                        format!("video:{}", self.key),
                        image,
                        egui::TextureOptions::LINEAR,
                    ));
                }
                DecoderMsg::Eof => self.playing = false,
                DecoderMsg::Error(e) => self.error = Some(e),
            }
        }
        ctx.request_repaint();
    }
}

impl Drop for VideoView {
    fn drop(&mut self) {
        if let Some(dec) = self.decoder.take() {
            dec.shutdown();
        }
    }
}

fn error_view(key: &str, title: String, message: String) -> VideoView {
    VideoView {
        key: key.to_string(),
        title,
        ffmpeg: PathBuf::from("ffmpeg"),
        path: PathBuf::new(),
        error: Some(message),
        duration_secs: None,
        position_secs: 0.0,
        playing: false,
        frame_rx: mpsc::channel().1,
        decoder: None,
        texture: None,
        escape_requested: false,
        controls_visible: true,
    }
}

fn format_time(secs: f64) -> String {
    let total = secs.max(0.0) as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::rgb24_to_rgba;

    #[test]
    fn rgb24_to_rgba_adds_alpha() {
        let rgba = rgb24_to_rgba(&[255, 0, 128]);
        assert_eq!(rgba, vec![255, 0, 128, 255]);
    }
}