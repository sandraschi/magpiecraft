//! In-app audio playback through rodio (crates.io).
//!
//! Video plays in-app via ffmpeg-sidecar; music was opening
//! an empty VLC window, so tracks play here instead. The device handle lives
//! in this struct: dropping it stops the sound, which is why playback state
//! is owned by the app, not by a fire-and-forget call.
//!
//! Decoders: permissive crates (minimp3, claxon, lewton, hound) for mp3,
//! flac, vorbis and wav; symphonia (MPL-2.0, file-level copyleft, see
//! docs/ATTRIBUTION.md) for aac/m4a/alac/opus. WMA has no linkable Rust
//! decoder, so it goes through the ffmpeg subprocess into memory, the same
//! invoked-not-linked pattern the rest of the fleet uses for ffprobe/7-Zip.
//! Anything else reports unsupported instead of stalling.

use magpiecraft_tools::{ffprobe, Toolchain};
use rodio::source::Source;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player};
use std::fs::File;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Extensions rodio decodes in-process (native or via symphonia). Opus is
/// deliberately absent: no enabled decoder handles it, so it reports
/// unsupported instead of failing mid-play.
const NATIVE: &[&str] = &[
    "mp3", "flac", "ogg", "oga", "wav", "aiff", "aif", "m4a", "aac",
];
/// Extensions that play through the ffmpeg subprocess instead.
const TRANSCODED: &[&str] = &["wma"];

/// Current track, kept while its player is alive.
pub struct Track {
    pub title: String,
    pub duration: Option<Duration>,
    pub path: PathBuf,
}

/// Lazily opened: no audio device is touched until the first play, so
/// headless runs (`--smoke`, CI) never need one.
pub struct AudioPlayer {
    sink: Option<MixerDeviceSink>,
    player: Option<Player>,
    current: Option<Track>,
    volume: f32,
    last_error: Option<String>,
}

impl AudioPlayer {
    pub fn new(volume: f32) -> Self {
        AudioPlayer {
            sink: None,
            player: None,
            current: None,
            volume: volume.clamp(0.0, 1.0),
            last_error: None,
        }
    }

    pub fn current(&self) -> Option<&Track> {
        self.current.as_ref()
    }

    pub fn current_path(&self) -> Option<&Path> {
        self.current.as_ref().map(|t| t.path.as_path())
    }

    pub fn is_playing(&self) -> bool {
        match self.player.as_ref() {
            Some(p) => !p.is_paused() && !p.empty(),
            None => false,
        }
    }

    /// True when a track ran to its natural end. The app turns that into a
    /// "finished" status line and clears the player.
    pub fn finished(&self) -> bool {
        match (&self.player, &self.current) {
            (Some(p), Some(_)) => p.empty(),
            _ => false,
        }
    }

    pub fn position(&self) -> Duration {
        self.player
            .as_ref()
            .map(|p| p.get_pos())
            .unwrap_or_default()
    }

    pub fn duration(&self) -> Option<Duration> {
        self.current.as_ref().and_then(|t| t.duration)
    }

    pub fn volume(&self) -> f32 {
        self.volume
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        if let Some(p) = self.player.as_ref() {
            p.set_volume(self.volume);
        }
    }

    pub fn is_supported_name(name: &str) -> bool {
        name.rsplit('.').next().is_some_and(|ext| {
            NATIVE.iter().any(|s| s.eq_ignore_ascii_case(ext))
                || TRANSCODED.iter().any(|s| s.eq_ignore_ascii_case(ext))
        })
    }

    fn extension_of(path: &Path) -> String {
        path.extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
    }

    /// Rodio often returns no total for MP3; ffprobe fills the gap for the seek bar.
    fn duration_for_path(
        tools: &Toolchain,
        path: &Path,
        decoder_hint: Option<Duration>,
    ) -> Option<Duration> {
        if let Some(d) = decoder_hint.filter(|d| !d.is_zero()) {
            return Some(d);
        }
        ffprobe(tools, path)
            .ok()
            .and_then(|info| info.duration_seconds)
            .filter(|s| *s > 0.0)
            .map(Duration::from_secs_f64)
    }

    fn ensure_sink(&mut self) -> Result<(), String> {
        if self.sink.is_none() {
            let handle = DeviceSinkBuilder::open_default_sink()
                .map_err(|e| format!("no audio device: {e}"))?;
            self.sink = Some(handle);
        }
        Ok(())
    }

    /// Play a file from `start`, replacing whatever is playing. Native
    /// formats decode straight from the file; WMA goes through ffmpeg into
    /// memory first (the wav never touches the library). Duration comes
    /// from a header probe; files that hide it still play, they just show
    /// position without a total.
    pub fn play(
        &mut self,
        tools: &Toolchain,
        cache_dir: &Path,
        path: &Path,
        title: &str,
        start: Duration,
    ) {
        self.stop();
        let outcome: Result<(), String> = (|| {
            self.ensure_sink()?;
            let handle = self
                .sink
                .as_ref()
                .ok_or_else(|| "no audio device".to_string())?;
            let ext = Self::extension_of(path);
            let is_native = NATIVE.iter().any(|s| *s == ext);
            let is_transcoded = TRANSCODED.iter().any(|s| *s == ext);
            if !is_native && !is_transcoded {
                return Err(format!(
                    "unsupported audio ({}): needs mp3, flac, ogg, wav, aac, m4a or wma",
                    path.display()
                ));
            }
            let player = Player::connect_new(handle.mixer());
            if is_native {
                let file =
                    File::open(path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
                let decoder_hint = Decoder::try_from(
                    file.try_clone()
                        .map_err(|e| format!("cannot open {}: {e}", path.display()))?,
                )
                .ok()
                .and_then(|d| d.total_duration());
                let duration = Self::duration_for_path(tools, path, decoder_hint);
                let source = Decoder::try_from(file)
                    .map_err(|e| format!("unsupported audio ({}): {e}", path.display()))?;
                player.append(source);
                player.set_volume(self.volume);
                if !start.is_zero() {
                    let _ = player.try_seek(start);
                }
                player.play();
                self.player = Some(player);
                self.current = Some(Track {
                    title: title.to_string(),
                    duration,
                    path: path.to_path_buf(),
                });
            } else {
                let out = cache_dir.join("wma-play.wav");
                magpiecraft_tools::audio_to_wav(tools, path, &out, 90)
                    .map_err(|e| format!("cannot convert {}: {e}", path.display()))?;
                let bytes = std::fs::read(&out)
                    .map_err(|e| format!("cannot convert {}: {e}", path.display()))?;
                let _ = std::fs::remove_file(&out);
                let decoder_hint = Decoder::try_from(Cursor::new(bytes.clone()))
                    .ok()
                    .and_then(|d| d.total_duration());
                let duration = Self::duration_for_path(tools, path, decoder_hint);
                let source = Decoder::try_from(Cursor::new(bytes))
                    .map_err(|e| format!("unsupported audio ({}): {e}", path.display()))?;
                player.append(source);
                player.set_volume(self.volume);
                if !start.is_zero() {
                    let _ = player.try_seek(start);
                }
                player.play();
                self.player = Some(player);
                self.current = Some(Track {
                    title: title.to_string(),
                    duration,
                    path: path.to_path_buf(),
                });
            }
            Ok(())
        })();
        if let Err(message) = outcome {
            self.stop();
            self.current = None;
            self.last_error = Some(message);
        }
    }

    /// Pause without clearing the track (hand off to a browser visualizer).
    pub fn pause(&mut self) {
        if let Some(p) = self.player.as_ref() {
            p.pause();
        }
    }

    pub fn toggle(&mut self) {
        if let Some(p) = self.player.as_ref() {
            if p.is_paused() || p.empty() {
                p.play();
            } else {
                p.pause();
            }
        }
    }

    pub fn seek(&mut self, pos: Duration) -> bool {
        self.player
            .as_ref()
            .is_some_and(|p| p.try_seek(pos).is_ok())
    }

    pub fn stop(&mut self) {
        if let Some(p) = self.player.take() {
            p.stop();
        }
        self.current = None;
        self.last_error = None;
    }

    pub fn take_error(&mut self) -> Option<String> {
        self.last_error.take()
    }
}

/// Whole seconds as `m:ss`, for the player bar.
pub fn fmt_time(total: Duration) -> String {
    let secs = total.as_secs();
    format!("{}:{:02}", secs / 60, secs % 60)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn times_read_as_minutes_and_seconds() {
        assert_eq!(fmt_time(Duration::from_secs(0)), "0:00");
        assert_eq!(fmt_time(Duration::from_secs(59)), "0:59");
        assert_eq!(fmt_time(Duration::from_secs(754)), "12:34");
        assert_eq!(fmt_time(Duration::from_secs(3600)), "60:00");
    }

    #[test]
    fn supported_names_cover_the_bundled_decoders() {
        for name in [
            "a.mp3", "b.FLAC", "c.ogg", "d.wav", "e.aiff", "f.m4a", "g.aac",
        ] {
            assert!(AudioPlayer::is_supported_name(name), "{name}");
        }
        assert!(AudioPlayer::is_supported_name("h.wma"), "wma via ffmpeg");
        for name in ["i.opus", "j.mkv", "k.avi", "l.txt", "noext"] {
            assert!(!AudioPlayer::is_supported_name(name), "{name}");
        }
    }

    #[test]
    fn a_new_player_touches_no_device() {
        let player = AudioPlayer::new(0.8);
        assert!(player.current().is_none());
        assert!(!player.is_playing());
        assert_eq!(player.position(), Duration::ZERO);
        assert_eq!(player.volume(), 0.8);
    }
}
