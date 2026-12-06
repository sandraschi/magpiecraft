//! PCM audio from a video file (one ffmpeg stream, rodio playback).

use magpiecraft_tools::{spawn_video_audio_pcm, Toolchain};
use rodio::source::Source;
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player};
use std::io::Read;
use std::num::{NonZeroU16, NonZeroU32};
use std::path::Path;
use std::process::Child;
use std::sync::mpsc::{self, Receiver};
use std::thread::JoinHandle;
use std::time::Duration;

const PCM_RATE: u32 = 48_000;
const PCM_CHANNELS: u16 = 2;
const RATE: NonZeroU32 = match NonZeroU32::new(PCM_RATE) {
    Some(n) => n,
    None => NonZeroU32::MIN,
};
const CHANNELS: NonZeroU16 = match NonZeroU16::new(PCM_CHANNELS) {
    Some(n) => n,
    None => NonZeroU16::MIN,
};
const PCM_CHUNK_BYTES: usize = 8192;

struct PcmStream {
    rx: Receiver<Vec<u8>>,
    /// Current chunk; `pos` is the read cursor. Draining two bytes off the
    /// front per sample used to shift the whole buffer every sample.
    leftover: Vec<u8>,
    pos: usize,
    done: bool,
}

impl PcmStream {
    fn new(rx: Receiver<Vec<u8>>) -> Self {
        Self {
            rx,
            leftover: Vec::new(),
            pos: 0,
            done: false,
        }
    }

    fn next_sample_f32(&mut self) -> Option<f32> {
        loop {
            if let Some(&[lo, hi]) = self.leftover.get(self.pos..self.pos + 2) {
                self.pos += 2;
                return Some(f32::from(i16::from_le_bytes([lo, hi])) / 32768.0);
            }
            if self.done {
                return None;
            }
            // Keep an odd trailing byte: the next chunk completes the sample.
            self.leftover.drain(..self.pos);
            self.pos = 0;
            match self.rx.recv() {
                Ok(chunk) => self.leftover.extend_from_slice(&chunk),
                Err(_) => self.done = true,
            }
        }
    }
}

impl Iterator for PcmStream {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_sample_f32()
    }
}

impl Source for PcmStream {
    fn sample_rate(&self) -> NonZeroU32 {
        RATE
    }

    fn channels(&self) -> NonZeroU16 {
        CHANNELS
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }

    fn current_span_len(&self) -> Option<usize> {
        None
    }
}

pub struct VideoAudio {
    sink: Option<MixerDeviceSink>,
    player: Option<Player>,
    pcm_child: Option<Child>,
    reader: Option<JoinHandle<()>>,
    err_rx: Option<Receiver<String>>,
    last_error: Option<String>,
    volume: f32,
}

impl VideoAudio {
    pub fn new(volume: f32) -> Self {
        Self {
            sink: None,
            player: None,
            pcm_child: None,
            reader: None,
            err_rx: None,
            last_error: None,
            volume: volume.clamp(0.0, 1.0),
        }
    }

    pub fn take_error(&mut self) -> Option<String> {
        self.last_error.take()
    }

    pub fn poll(&mut self) {
        if let Some(rx) = &self.err_rx {
            if let Ok(msg) = rx.try_recv() {
                self.last_error = Some(msg);
                self.err_rx = None;
            }
        }
        let Some(child) = &mut self.pcm_child else {
            return;
        };
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    let msg = format!("audio ffmpeg exited with {status}");
                    self.last_error = Some(if self.last_error.is_some() {
                        format!("{} ({msg})", self.last_error.take().unwrap_or_default())
                    } else {
                        msg
                    });
                }
                self.pcm_child = None;
            }
            Ok(None) => {}
            Err(e) => {
                self.last_error = Some(format!("audio: cannot poll ffmpeg ({e})"));
                self.pcm_child = None;
            }
        }
    }

    pub fn stop(&mut self) {
        self.err_rx = None;
        if let Some(mut child) = self.pcm_child.take() {
            let _ = child.kill();
        }
        if let Some(handle) = self.reader.take() {
            let _ = handle.join();
        }
        if let Some(p) = self.player.take() {
            p.stop();
        }
    }

    fn ensure_sink(&mut self) -> Result<(), String> {
        if self.sink.is_none() {
            let handle = DeviceSinkBuilder::open_default_sink()
                .map_err(|e| format!("no audio device: {e}"))?;
            self.sink = Some(handle);
        }
        Ok(())
    }

    pub fn start(
        &mut self,
        tools: &Toolchain,
        path: &Path,
        audio_stream_index: u32,
        start_secs: f64,
        volume: f32,
    ) {
        self.stop();
        self.volume = volume.clamp(0.0, 1.0);
        if let Err(e) = self.ensure_sink() {
            self.last_error = Some(format!("audio: {e}"));
            return;
        }
        let mut child = match spawn_video_audio_pcm(tools, path, audio_stream_index, start_secs) {
            Ok(c) => c,
            Err(e) => {
                self.last_error = Some(format!("audio: {e}"));
                return;
            }
        };
        let stdout = match child.stdout.take() {
            Some(s) => s,
            None => {
                self.last_error = Some("audio: ffmpeg produced no stdout".to_string());
                let _ = child.kill();
                return;
            }
        };
        let stderr = child.stderr.take();
        let (byte_tx, byte_rx) = mpsc::sync_channel(4);
        let (err_tx, err_rx) = mpsc::sync_channel(1);
        self.pcm_child = Some(child);
        let reader = std::thread::spawn(move || {
            let mut stdout = stdout;
            let mut buf = [0u8; PCM_CHUNK_BYTES];
            loop {
                match stdout.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if byte_tx.send(buf[..n].to_vec()).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            let mut err_text = String::new();
            if let Some(mut stderr) = stderr {
                let _ = stderr.read_to_string(&mut err_text);
            }
            let trimmed = err_text.trim();
            if !trimmed.is_empty() {
                let _ = err_tx.send(format!("audio ffmpeg: {trimmed}"));
            }
        });
        self.err_rx = Some(err_rx);
        self.reader = Some(reader);

        // ensure_sink() succeeded above, so this only guards against a future refactor.
        let Some(sink) = self.sink.as_ref() else {
            return;
        };
        let player = Player::connect_new(sink.mixer());
        player.set_volume(self.volume);
        player.append(PcmStream::new(byte_rx));
        player.play();
        self.player = Some(player);
    }
}

impl Drop for VideoAudio {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::PcmStream;

    #[test]
    fn samples_split_across_chunks_are_reassembled_in_order() {
        let (tx, rx) = std::sync::mpsc::channel();
        // 1, -1, 16384 as little-endian i16, the middle sample split 1 + 1 bytes.
        let bytes = [0x01, 0x00, 0xff, 0xff, 0x00, 0x40];
        tx.send(bytes[..3].to_vec()).unwrap_or_default();
        tx.send(bytes[3..].to_vec()).unwrap_or_default();
        drop(tx);
        let got: Vec<f32> = PcmStream::new(rx).collect();
        assert_eq!(got, vec![1.0 / 32768.0, -1.0 / 32768.0, 0.5]);
    }
}
