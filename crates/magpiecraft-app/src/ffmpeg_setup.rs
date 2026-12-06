//! Ensure ffmpeg and ffprobe exist: augment PATH, then download a Windows bundle
//! next to the executable when still missing (ffmpeg-sidecar / gyan.dev essentials).

use magpiecraft_tools::{augment_path_for_media_tools, Toolchain};

/// Called once before opening the catalogue so video, audio seek bars, and posters work.
pub fn ensure_ffmpeg_ffprobe() {
    augment_path_for_media_tools();
    let tools = Toolchain::detect();
    if tools.ffmpeg.is_some() && tools.ffprobe.is_some() {
        return;
    }
    if let Err(e) = ffmpeg_sidecar::download::auto_download() {
        eprintln!("[magpiecraft] ffmpeg/ffprobe setup: {e}");
    }
}
