//! Fetch ffmpeg and ffprobe, only when the person asks for it.
//!
//! The app never downloads anything by itself. The video viewer offers a button when
//! ffmpeg is missing; pressing it unpacks a build next to the executable.

use std::sync::mpsc::{self, Receiver};

/// Start the download on a worker thread. The receiver gets one message.
pub fn download() -> Receiver<Result<(), String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let done = ffmpeg_sidecar::download::auto_download().map_err(|e| e.to_string());
        let _ = tx.send(done);
    });
    rx
}
