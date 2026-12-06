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
const PCM_CHUNK_BYTES: usize = 8192;

struct PcmStream {
    rx: Receiver<Vec<u8>>,
    leftover: Vec<u8>,
    done: bool,
}

impl PcmStream {
    fn new(rx: Receiver<Vec<u8>>) -> Self {
        Self {
            rx,
            leftover: Vec::new(),
            done: false,
        }
    }

    fn next_sample_f32(&mut self) -> Option<f32> {
        loop {
            while self.leftover.len() >= 2 {
                let s = i16::from_le_bytes([self.leftover[0], self.leftover[1]]);
                self.leftover.drain(..2);
                return Some(f32::from(s) / 32768.0);
            }
            if self.done {
                return None;
            }
            match self.rx.recv() {
                Ok(chunk) => self.leftover.extend_from_slice(&chunk),
                Err(_) => {
                    self.done = true;
                    if self.leftover.len() >= 2 {
                        continue;
                    }
                    return None;
                }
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
        NonZeroU32::new(PCM_RATE).expect("rate")
    }

    fn channels(&self) -> NonZeroU16 {
        NonZeroU16::new(PCM_CHANNELS).expect("channels")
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

        let sink = self.sink.as_ref().expect("sink ensured");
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
