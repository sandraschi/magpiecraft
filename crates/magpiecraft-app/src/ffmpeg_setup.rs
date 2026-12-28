//! Fetch ffmpeg and ffprobe, only when the person asks for it.
//!
//! The app never downloads anything by itself. The video viewer offers a button when
//! ffmpeg is missing; pressing it unpacks a build into the app's data folder. Not into the
//! program folder: the uninstaller does not know these files and would leave them behind.

use ffmpeg_sidecar::download::{download_ffmpeg_package, ffmpeg_download_url, unpack_ffmpeg};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

/// Start the download on a worker thread. The receiver gets one message.
pub fn download(dir: PathBuf) -> Receiver<Result<(), String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(fetch(&dir));
    });
    rx
}

fn fetch(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let url = ffmpeg_download_url().map_err(|e| e.to_string())?;
    let archive = download_ffmpeg_package(url, dir).map_err(|e| e.to_string())?;
    unpack_ffmpeg(&archive, dir).map_err(|e| e.to_string())?;
    let exe = |name: &str| dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    // The player that comes along is about 100 MB and never used here.
    let _ = std::fs::remove_file(exe("ffplay"));
    if exe("ffmpeg").is_file() {
        Ok(())
    } else {
        Err(format!("no ffmpeg in {}", dir.display()))
    }
}
