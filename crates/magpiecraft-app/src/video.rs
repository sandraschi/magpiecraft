//! In-app video viewer via [`ffmpeg-sidecar`](https://crates.io/crates/ffmpeg-sidecar).
//!
//! Video frames from ffmpeg; audio from a second ffmpeg PCM stream (rodio);
//! soft subtitles from SRT/VTT sidecars or embedded tracks extracted to cache.

use crate::reader::Action;
use crate::skins::SkinPalette;
use crate::video_audio::VideoAudio;
use ffmpeg_sidecar::child::FfmpegChild;
use ffmpeg_sidecar::command::FfmpegCommand;
use magpiecraft_core::subs::{parse_cues, Cue, SubFormat};
use magpiecraft_core::{Catalog, MediaKind};
use magpiecraft_tools::{extract_subtitle, ffprobe, Toolchain};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

const SEEK_STEP_SECS: f64 = 6.0;
const TOP_CHROME_H: f32 = 32.0;
const TRANSPORT_BAR_H: f32 = 136.0;

const MAX_FRAME_PIXELS: u64 = 1280 * 720;

#[derive(Clone, PartialEq, Eq)]
enum SubChoice {
    Off,
    Sidecar(PathBuf),
    Embedded(u32),
}

struct AudioOption {
    index: u32,
    label: String,
}

struct SubOption {
    choice: SubChoice,
    label: String,
}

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
    cmd_tx: mpsc::Sender<DecoderCmd>,
    thread: JoinHandle<()>,
}

impl DecoderHandle {
    fn spawn(ffmpeg: PathBuf, path: PathBuf) -> (Self, Receiver<DecoderMsg>) {
        let (frame_tx, frame_rx) = mpsc::sync_channel(1);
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
    cmd_rx: mpsc::Receiver<DecoderCmd>,
    frame_tx: SyncSender<DecoderMsg>,
) {
    let cancel = Arc::new(AtomicBool::new(false));
    while let Ok(cmd) = cmd_rx.recv() {
        match cmd {
            DecoderCmd::Shutdown => break,
            DecoderCmd::StopSession => cancel.store(true, Ordering::Release),
            DecoderCmd::StartAt(start_secs) => {
                if !play_from(&ffmpeg, &path, &cmd_rx, &frame_tx, &cancel, start_secs) {
                    break;
                }
            }
        }
    }
}

fn play_from(
    ffmpeg: &PathBuf,
    path: &PathBuf,
    cmd_rx: &mpsc::Receiver<DecoderCmd>,
    frame_tx: &SyncSender<DecoderMsg>,
    cancel: &AtomicBool,
    mut start_secs: f64,
) -> bool {
    loop {
        cancel.store(false, Ordering::Release);
        start_secs = start_secs.max(0.0);

        let mut ff = FfmpegCommand::new_with_path(ffmpeg);
        ff.create_no_window();
        if start_secs > 0.01 {
            ff.seek(format!("{start_secs:.3}"));
        }
        ff.arg("-re")
            .input(path)
            .args(["-map", "0:v:0", "-vf", "scale='min(1280,iw)':-2"])
            .rawvideo();

        let mut child = match ff.spawn() {
            Ok(c) => c,
            Err(e) => {
                let _ = frame_tx.try_send(DecoderMsg::Error(e.to_string()));
                return true;
            }
        };

        match run_session(cmd_rx, frame_tx, cancel, start_secs, &mut child) {
            SessionEnd::Done => {
                let _ = child.kill();
                if !cancel.load(Ordering::Acquire) {
                    let _ = frame_tx.try_send(DecoderMsg::Eof);
                }
                return true;
            }
            SessionEnd::Seek(next) => {
                let _ = child.kill();
                start_secs = next;
            }
            SessionEnd::Stopped => {
                let _ = child.kill();
                return true;
            }
            SessionEnd::Shutdown => {
                let _ = child.kill();
                return false;
            }
        }
    }
}

enum SessionEnd {
    Done,
    Stopped,
    Seek(f64),
    Shutdown,
}

fn run_session(
    cmd_rx: &mpsc::Receiver<DecoderCmd>,
    frame_tx: &SyncSender<DecoderMsg>,
    cancel: &AtomicBool,
    start_secs: f64,
    child: &mut FfmpegChild,
) -> SessionEnd {
    let iter = match child.iter() {
        Ok(i) => i,
        Err(e) => {
            let _ = frame_tx.try_send(DecoderMsg::Error(e.to_string()));
            return SessionEnd::Done;
        }
    };
    for frame in iter.filter_frames() {
        if cancel.load(Ordering::Acquire) {
            return SessionEnd::Stopped;
        }
        if let Ok(pending) = cmd_rx.try_recv() {
            return match pending {
                DecoderCmd::Shutdown => {
                    cancel.store(true, Ordering::Release);
                    SessionEnd::Shutdown
                }
                DecoderCmd::StopSession => {
                    cancel.store(true, Ordering::Release);
                    SessionEnd::Stopped
                }
                DecoderCmd::StartAt(secs) => {
                    cancel.store(true, Ordering::Release);
                    SessionEnd::Seek(secs)
                }
            };
        }
        let pixels = u64::from(frame.width) * u64::from(frame.height);
        if pixels == 0 || pixels > MAX_FRAME_PIXELS {
            continue;
        }
        let rgba = rgb24_to_rgba(&frame.data);
        if rgba.len() != (pixels as usize) * 4 {
            continue;
        }
        let ts = start_secs + f64::from(frame.timestamp);
        let msg = DecoderMsg::Frame {
            width: frame.width,
            height: frame.height,
            rgba,
            timestamp_secs: ts,
        };
        if frame_tx.send(msg).is_err() {
            return SessionEnd::Stopped;
        }
    }
    SessionEnd::Done
}

pub fn rgb24_to_rgba(rgb: &[u8]) -> Vec<u8> {
    let pixels = rgb.len() / 3;
    let mut rgba = Vec::with_capacity(pixels * 4);
    for [r, g, b] in rgb.as_chunks::<3>().0 {
        rgba.extend_from_slice(&[*r, *g, *b, 255]);
    }
    rgba
}

fn discover_audio(tools: &Toolchain, path: &Path) -> Vec<AudioOption> {
    let Ok(info) = ffprobe(tools, path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for s in &info.streams {
        if s.codec_type != "audio" {
            continue;
        }
        let lang = s
            .language
            .as_deref()
            .filter(|l| !l.is_empty())
            .unwrap_or("und");
        let label = format!(
            "stream {} {} ({})",
            s.index,
            lang,
            if s.codec_name.is_empty() {
                "audio"
            } else {
                &s.codec_name
            }
        );
        out.push(AudioOption {
            index: s.index,
            label,
        });
    }
    out
}

fn sub_track_label(choice: &SubChoice, label: &str, loc: magpiecraft_core::i18n::Lang) -> String {
    match choice {
        SubChoice::Off => magpiecraft_core::i18n::t(loc, "Off"),
        _ => label.to_string(),
    }
}

fn discover_subs(catalog: &Catalog, path: &Path) -> Vec<SubOption> {
    let mut out = vec![SubOption {
        choice: SubChoice::Off,
        label: "Off".to_string(),
    }];
    for sc in catalog.sidecars_for(path) {
        let Some(p) = sc["path"].as_str() else {
            continue;
        };
        let pb = PathBuf::from(p);
        let name = sc["name"].as_str().unwrap_or("sidecar").to_string();
        out.push(SubOption {
            choice: SubChoice::Sidecar(pb),
            label: name,
        });
    }
    for emb in catalog.embedded_subtitles(path) {
        let idx = emb["subtitle_index"].as_u64().unwrap_or(0) as u32;
        let lang = emb["language"].as_str().unwrap_or("und");
        let codec = emb["codec"].as_str().unwrap_or("sub");
        out.push(SubOption {
            choice: SubChoice::Embedded(idx),
            label: format!("#{idx} {lang} ({codec})"),
        });
    }
    out
}

fn load_cues(
    tools: &Toolchain,
    cache_dir: &Path,
    media: &Path,
    item_key: &str,
    choice: &SubChoice,
) -> Result<Vec<Cue>, String> {
    match choice {
        SubChoice::Off => Ok(Vec::new()),
        SubChoice::Sidecar(path) => {
            let format = SubFormat::from_path(path)
                .ok_or_else(|| "sidecar is not a subtitle file (srt, vtt, ass, ssa)".to_string())?;
            let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            Ok(parse_cues(&text, format))
        }
        SubChoice::Embedded(index) => {
            std::fs::create_dir_all(cache_dir).map_err(|e| e.to_string())?;
            let safe_key = item_key.replace(['|', ':'], "_");
            let out = cache_dir.join(format!("{safe_key}.sub{index}.srt"));
            extract_subtitle(tools, media, *index, &out).map_err(|e| e.to_string())?;
            let text = std::fs::read_to_string(&out).map_err(|e| e.to_string())?;
            Ok(parse_cues(&text, SubFormat::Srt))
        }
    }
}

pub struct VideoView {
    key: String,
    title: String,
    tools: Toolchain,
    path: PathBuf,
    cache_dir: PathBuf,
    error: Option<String>,
    duration_secs: Option<f64>,
    position_secs: f64,
    playing: bool,
    volume: f32,
    frame_rx: Receiver<DecoderMsg>,
    decoder: Option<DecoderHandle>,
    audio: VideoAudio,
    audio_tracks: Vec<AudioOption>,
    audio_track: usize,
    sub_tracks: Vec<SubOption>,
    sub_track: usize,
    cues: Vec<Cue>,
    sub_error: Option<String>,
    probe_hint: Option<String>,
    texture: Option<egui::TextureHandle>,
    escape_requested: bool,
    controls_visible: bool,
    /// While dragging the timeline; None follows `position_secs`.
    scrub_secs: Option<f64>,
    /// ffmpeg is missing: offer to fetch it.
    offer_ffmpeg: bool,
    /// Where the downloaded ffmpeg goes.
    ffmpeg_dir: PathBuf,
    ffmpeg_rx: Option<mpsc::Receiver<Result<(), String>>>,
}

impl VideoView {
    pub fn open(
        catalog: &Catalog,
        key: &str,
        start_secs: u64,
        volume: f32,
        loc: magpiecraft_core::i18n::Lang,
    ) -> Self {
        let tools = catalog.tools().clone();
        let item = match catalog.item(key) {
            Ok(i) => i,
            Err(e) => {
                return error_view(
                    key,
                    String::new(),
                    tlf!(loc, "cannot open video: {err}", "err" => e.to_string().as_str()),
                )
            }
        };
        if item.kind != MediaKind::Video {
            return error_view(
                key,
                item.title,
                tlf!(loc, "{kind} is not a video item", "kind" => item.kind.as_str()),
            );
        }
        let path = match catalog.item_file(key) {
            Ok(p) => p,
            Err(e) => return error_view(key, item.title, format!("cannot open video: {e}")),
        };
        let ffmpeg = match tools.ffmpeg.clone() {
            Some(p) => p,
            None => {
                let mut view = error_view(
                    key,
                    item.title,
                    tl!(
                        loc,
                        "Playing video needs ffmpeg, and it was not found on this computer."
                    ),
                );
                view.offer_ffmpeg = true;
                view.ffmpeg_dir = catalog.paths().tools_dir();
                return view;
            }
        };

        let duration_secs = item
            .progress
            .as_ref()
            .and_then(|p| p.duration_secs)
            .map(|d| d as f64)
            .or_else(|| ffprobe(&tools, &path).ok().and_then(|i| i.duration_seconds));

        let cache_dir = catalog.paths().home().join("cache").join("video");
        let audio_tracks = discover_audio(&tools, &path);
        let sub_tracks = discover_subs(catalog, &path);
        let probe_hint = if magpiecraft_tools::resolve_ffprobe(&tools).is_none() {
            Some(
                "ffprobe not found: install it beside ffmpeg or set MAGPIECRAFT_FFPROBE so audio and embedded subtitles can be listed"
                    .to_string(),
            )
        } else if audio_tracks.is_empty() && sub_tracks.len() <= 1 && ffprobe(&tools, &path).is_ok()
        {
            Some("no audio or embedded subtitle streams in this file (external .srt/.vtt sidecars still appear if present)".to_string())
        } else {
            None
        };
        // First audio track (index 0) whether or not ffprobe listed any.
        let audio_track = 0;
        let sub_track = 0;
        let sub_choice = sub_tracks
            .first()
            .map(|o| o.choice.clone())
            .unwrap_or(SubChoice::Off);
        let (cues, sub_error) = match load_cues(&tools, &cache_dir, &path, key, &sub_choice) {
            Ok(c) => (c, None),
            Err(e) => (Vec::new(), Some(e)),
        };

        let start = start_secs as f64;
        let (decoder, frame_rx) = DecoderHandle::spawn(ffmpeg.clone(), path.clone());
        decoder.start_at(start);

        let mut view = VideoView {
            key: key.to_string(),
            title: item.title,
            tools,
            path,
            cache_dir,
            error: None,
            duration_secs,
            position_secs: start,
            playing: true,
            volume,
            frame_rx,
            decoder: Some(decoder),
            audio: VideoAudio::new(volume),
            audio_tracks,
            audio_track,
            sub_tracks,
            sub_track,
            cues,
            sub_error,
            probe_hint,
            texture: None,
            escape_requested: false,
            controls_visible: true,
            scrub_secs: None,
            offer_ffmpeg: false,
            ffmpeg_dir: PathBuf::new(),
            ffmpeg_rx: None,
        };
        view.sync_audio();
        view
    }

    pub fn take_audio_error(&mut self) -> Option<String> {
        self.audio.take_error()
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

    /// Transport keys from `handle_app_keys` so they work in OS fullscreen too.
    pub fn keyboard_action(&mut self, ctx: &egui::Context) {
        let (esc, space, left, right) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
            )
        });
        if space {
            self.toggle_play();
        }
        if left {
            self.restart_at((self.position_secs - SEEK_STEP_SECS).max(0.0));
        }
        if right {
            let cap = self.duration_secs.unwrap_or(f64::MAX);
            self.restart_at((self.position_secs + SEEK_STEP_SECS).min(cap));
        }
        if esc {
            self.escape_requested = true;
        }
    }

    fn sync_audio(&mut self) {
        self.audio.stop();
        if !self.playing || self.audio_tracks.is_empty() {
            return;
        }
        let track = self
            .audio_tracks
            .get(self.audio_track)
            .map(|t| t.index)
            .unwrap_or(0);
        self.audio.start(
            &self.tools,
            &self.path,
            track,
            self.position_secs,
            self.volume,
        );
    }

    fn restart_at(&mut self, secs: f64) {
        self.position_secs = secs.max(0.0);
        self.playing = true;
        if let Some(dec) = &self.decoder {
            dec.start_at(self.position_secs);
        }
        self.sync_audio();
    }

    fn toggle_play(&mut self) {
        if self.playing {
            self.playing = false;
            if let Some(dec) = &self.decoder {
                dec.stop_session();
            }
            self.audio.stop();
        } else {
            self.restart_at(self.position_secs);
        }
    }

    /// Draws the offer. True once ffmpeg has arrived.
    fn offer_ffmpeg_download(
        &mut self,
        ui: &mut egui::Ui,
        loc: magpiecraft_core::i18n::Lang,
    ) -> bool {
        match self.ffmpeg_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(Ok(()))) => {
                self.ffmpeg_rx = None;
                return true;
            }
            Some(Ok(Err(e))) => {
                self.ffmpeg_rx = None;
                self.error =
                    Some(tlf!(loc, "The ffmpeg download failed: {err}", "err" => e.as_str()));
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => self.ffmpeg_rx = None,
            Some(Err(mpsc::TryRecvError::Empty)) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tl!(loc, "Downloading ffmpeg..."));
                });
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(250));
                return false;
            }
            None => {}
        }
        ui.label(tl!(
            loc,
            "Install it yourself, or let MagpieCraft download a build (about 120 MB from gyan.dev on Windows) into its own data folder."
        ));
        if ui.button(tl!(loc, "Download ffmpeg")).clicked() {
            self.ffmpeg_rx = Some(crate::ffmpeg_setup::download(self.ffmpeg_dir.clone()));
        }
        false
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        viewport: egui::Rect,
        palette: &SkinPalette,
        viewer_fullscreen: bool,
        loc: magpiecraft_core::i18n::Lang,
    ) -> Action {
        self.poll_frames(ui.ctx());
        self.audio.poll();

        if self.escape_requested {
            return Action::Back;
        }

        let show_chrome = if viewer_fullscreen {
            ui.rect_contains_pointer(viewport)
        } else {
            self.controls_visible
        };
        if ui.rect_contains_pointer(viewport) {
            self.controls_visible = true;
        }

        let mut action = Action::None;

        ui.painter().rect_filled(viewport, 0.0, palette.canvas);

        ui.scope_builder(egui::UiBuilder::new().max_rect(viewport), |ui| {
            let chrome_h = if show_chrome { TOP_CHROME_H } else { 0.0 };
            let canvas = egui::Rect::from_min_max(
                egui::pos2(viewport.left(), viewport.top() + chrome_h),
                egui::pos2(viewport.right(), viewport.bottom()),
            );

            if show_chrome {
                ui.horizontal(|ui| {
                    if ui
                        .button("<")
                        .on_hover_text(tl!(loc, "Back to library"))
                        .clicked()
                    {
                        action = Action::Back;
                    }
                    ui.label(
                        egui::RichText::new(&self.title)
                            .strong()
                            .color(palette.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(tl!(
                                loc,
                                "Space play/pause - Left/Right 6 s - F11 fullscreen - Esc exit"
                            ))
                            .small()
                            .color(palette.text_dim),
                        );
                    });
                });
            }

            if let Some(err) = &self.error {
                ui.label(egui::RichText::new(err).color(palette.accent));
                if self.offer_ffmpeg && self.offer_ffmpeg_download(ui, loc) {
                    action = Action::FfmpegReady;
                }
            } else {
                let bar_reserve = if show_chrome { TRANSPORT_BAR_H } else { 0.0 };
                let inner = egui::Rect::from_min_max(
                    canvas.left_top(),
                    egui::pos2(canvas.right(), canvas.bottom() - bar_reserve),
                );
                if let Some(tex) = &self.texture {
                    let size = tex.size_vec2();
                    let scale = (inner.width() / size.x).min(inner.height() / size.y);
                    let draw_rect = egui::Rect::from_center_size(inner.center(), size * scale);
                    let hit = ui.allocate_rect(draw_rect, egui::Sense::click());
                    if hit.double_clicked() {
                        action = Action::ToggleFullscreen;
                    }
                    ui.painter().image(
                        tex.id(),
                        draw_rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                    self.paint_subtitles(ui, draw_rect, palette);
                    if self.playing {
                        ui.ctx().request_repaint_after(Duration::from_millis(16));
                    }
                } else {
                    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                        ui.centered_and_justified(|ui| {
                            ui.spinner();
                            ui.label(if self.playing {
                                tl!(loc, "Loading video...")
                            } else {
                                tl!(loc, "Paused")
                            });
                        });
                    });
                }
                if let Some(sub_err) = &self.sub_error {
                    ui.label(egui::RichText::new(sub_err).small().color(palette.accent));
                }
            }

            if show_chrome {
                self.paint_transport(ui, viewport, palette, &mut action, loc);
            }
        });
        let _ = viewer_fullscreen;
        action
    }

    fn paint_subtitles(&self, ui: &egui::Ui, video_rect: egui::Rect, palette: &SkinPalette) {
        if self.cues.is_empty() {
            return;
        }
        let ms = (self.position_secs * 1000.0).round() as i64;
        let text: String = self
            .cues
            .iter()
            .filter(|c| c.start_ms <= ms && ms <= c.end_ms)
            .map(|c| c.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if text.is_empty() {
            return;
        }
        let pad = 12.0;
        let max_w = video_rect.width() - 2.0 * pad;
        let font = egui::FontId::proportional(22.0);
        let galley = ui.painter().layout(text, font.clone(), palette.text, max_w);
        let size = galley.size();
        let pos = egui::pos2(
            video_rect.center().x - size.x * 0.5,
            video_rect.bottom() - size.y - pad,
        );
        let bg =
            egui::Rect::from_min_size(pos - egui::vec2(8.0, 4.0), size + egui::vec2(16.0, 8.0));
        ui.painter()
            .rect_filled(bg, 4.0, egui::Color32::from_black_alpha(200));
        ui.painter().galley(pos, galley, palette.text);
    }

    fn paint_transport(
        &mut self,
        ui: &mut egui::Ui,
        viewport: egui::Rect,
        palette: &SkinPalette,
        action: &mut Action,
        loc: magpiecraft_core::i18n::Lang,
    ) {
        let bar_h = TRANSPORT_BAR_H;
        let bar = egui::Rect::from_min_size(
            egui::pos2(viewport.left(), viewport.bottom() - bar_h),
            egui::vec2(viewport.width(), bar_h),
        );
        ui.allocate_rect(bar, egui::Sense::hover());
        ui.painter()
            .rect_filled(bar, 0.0, egui::Color32::from_black_alpha(210));
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
            ui.vertical_centered(|ui| {
                if let Some(hint) = &self.probe_hint {
                    ui.label(egui::RichText::new(hint).small().color(palette.accent));
                }
                self.paint_timeline(ui, palette);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(tl!(loc, "Audio"))
                            .small()
                            .color(palette.text_dim),
                    );
                    if self.audio_tracks.is_empty() {
                        ui.label(egui::RichText::new(tl!(loc, "(none)")).small());
                    } else {
                        let current = self
                            .audio_tracks
                            .get(self.audio_track)
                            .map(|t| t.label.clone())
                            .unwrap_or_else(|| "?".to_string());
                        let mut pick_audio: Option<usize> = None;
                        egui::ComboBox::from_id_salt("video-audio")
                            .selected_text(current)
                            .show_ui(ui, |ui| {
                                for (i, t) in self.audio_tracks.iter().enumerate() {
                                    if ui
                                        .selectable_label(self.audio_track == i, &t.label)
                                        .clicked()
                                    {
                                        pick_audio = Some(i);
                                    }
                                }
                            });
                        if let Some(i) = pick_audio {
                            self.audio_track = i;
                            self.sync_audio();
                        }
                    }
                    ui.separator();
                    ui.label(
                        egui::RichText::new(tl!(loc, "Subtitles"))
                            .small()
                            .color(palette.text_dim),
                    );
                    let sub_off = tl!(loc, "Off");
                    let sub_label = self
                        .sub_tracks
                        .get(self.sub_track)
                        .map(|t| t.label.clone())
                        .unwrap_or(sub_off);
                    let mut pick_sub: Option<usize> = None;
                    egui::ComboBox::from_id_salt("video-subs")
                        .selected_text(sub_label)
                        .show_ui(ui, |ui| {
                            for (i, t) in self.sub_tracks.iter().enumerate() {
                                if ui
                                    .selectable_label(
                                        self.sub_track == i,
                                        sub_track_label(&t.choice, &t.label, loc),
                                    )
                                    .clicked()
                                {
                                    pick_sub = Some(i);
                                }
                            }
                        });
                    if let Some(i) = pick_sub {
                        self.sub_track = i;
                        self.apply_sub_track();
                    }
                });
                ui.horizontal_centered(|ui| {
                    if ui.button("< 6 s").clicked() {
                        self.restart_at((self.position_secs - SEEK_STEP_SECS).max(0.0));
                    }
                    let play_label = if self.playing {
                        tl!(loc, "⏸ Pause")
                    } else {
                        tl!(loc, "▶ Play")
                    };
                    if ui.button(play_label).clicked() {
                        self.toggle_play();
                    }
                    if ui.button("6 s →").clicked() {
                        let cap = self.duration_secs.unwrap_or(f64::MAX);
                        self.restart_at((self.position_secs + SEEK_STEP_SECS).min(cap));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(tl!(loc, "F11 fullscreen")).clicked() {
                            *action = Action::ToggleFullscreen;
                        }
                    });
                });
            });
        });
    }

    fn paint_timeline(&mut self, ui: &mut egui::Ui, palette: &SkinPalette) {
        let pos_secs = self.position_secs;
        let max_secs = self
            .duration_secs
            .filter(|d| *d > 0.0)
            .unwrap_or((pos_secs + 30.0).max(1.0));
        let pos_label = format_time(pos_secs);
        let dur_label = self
            .duration_secs
            .map(format_time)
            .unwrap_or_else(|| "?".to_string());
        let shown = self.scrub_secs.unwrap_or(pos_secs).clamp(0.0, max_secs);
        let mut value = shown as f32;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(&pos_label)
                    .small()
                    .color(palette.text_dim),
            );
            let seek_w = (ui.available_width() - 72.0).max(80.0);
            let response = ui.add_sized(
                egui::vec2(seek_w, 20.0),
                egui::Slider::new(&mut value, 0.0..=max_secs as f32).show_value(false),
            );
            let value = f64::from(value);
            if response.dragged() || response.changed() {
                self.scrub_secs = Some(value);
                self.restart_at(value);
            } else if response.drag_stopped() {
                self.restart_at(value);
                self.scrub_secs = None;
            } else if !response.is_pointer_button_down_on() {
                self.scrub_secs = None;
            }
            ui.label(
                egui::RichText::new(&dur_label)
                    .small()
                    .color(palette.text_dim),
            );
        });
    }

    fn apply_sub_track(&mut self) {
        let choice = self
            .sub_tracks
            .get(self.sub_track)
            .map(|o| o.choice.clone())
            .unwrap_or(SubChoice::Off);
        match load_cues(&self.tools, &self.cache_dir, &self.path, &self.key, &choice) {
            Ok(c) => {
                self.cues = c;
                self.sub_error = None;
            }
            Err(e) => {
                self.cues.clear();
                self.sub_error = Some(e);
            }
        }
    }

    fn poll_frames(&mut self, ctx: &egui::Context) {
        let mut latest: Option<DecoderMsg> = None;
        while let Ok(msg) = self.frame_rx.try_recv() {
            latest = Some(msg);
        }
        let Some(msg) = latest else {
            if self.playing {
                ctx.request_repaint_after(Duration::from_millis(16));
            }
            return;
        };
        match msg {
            DecoderMsg::Frame {
                width,
                height,
                rgba,
                timestamp_secs,
            } => {
                if !self.playing {
                    return;
                }
                self.position_secs = timestamp_secs;
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [width as usize, height as usize],
                    &rgba,
                );
                let label = format!("video:{}", self.key);
                if let Some(tex) = &mut self.texture {
                    tex.set(image, egui::TextureOptions::LINEAR);
                } else {
                    self.texture =
                        Some(ctx.load_texture(label, image, egui::TextureOptions::LINEAR));
                }
                if self.playing {
                    ctx.request_repaint_after(Duration::from_millis(16));
                }
            }
            DecoderMsg::Eof => {
                self.playing = false;
                self.audio.stop();
            }
            DecoderMsg::Error(e) => self.error = Some(e),
        }
    }
}

impl Drop for VideoView {
    fn drop(&mut self) {
        self.audio.stop();
        if let Some(dec) = self.decoder.take() {
            dec.shutdown();
        }
    }
}

fn error_view(key: &str, title: String, message: String) -> VideoView {
    VideoView {
        key: key.to_string(),
        title,
        tools: Toolchain::default(),
        path: PathBuf::new(),
        cache_dir: PathBuf::new(),
        error: Some(message),
        duration_secs: None,
        position_secs: 0.0,
        playing: false,
        volume: 1.0,
        frame_rx: mpsc::sync_channel(1).1,
        decoder: None,
        audio: VideoAudio::new(1.0),
        audio_tracks: Vec::new(),
        audio_track: 0,
        sub_tracks: vec![SubOption {
            choice: SubChoice::Off,
            label: "Off".to_string(),
        }],
        sub_track: 0,
        cues: Vec::new(),
        sub_error: None,
        probe_hint: None,
        texture: None,
        escape_requested: false,
        controls_visible: true,
        scrub_secs: None,
        offer_ffmpeg: false,
        ffmpeg_dir: PathBuf::new(),
        ffmpeg_rx: None,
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
