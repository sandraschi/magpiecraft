//! Loopback HTTP server so a browser visualizer (Butterchurn) can play the same
//! file MagpieCraft is holding, with Range seeks for scrub sync.

use std::fs::File;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const CORS: &str =
    "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, HEAD, OPTIONS\r\n";

/// Serves `GET /now-playing` for one file at a time on 127.0.0.1.
pub struct VizStream {
    stop: Arc<AtomicBool>,
    path: Arc<Mutex<PathBuf>>,
    port: u16,
    handle: Option<JoinHandle<()>>,
}

impl VizStream {
    /// Bind a new listener or swap the file on an existing one.
    pub fn serve(path: PathBuf) -> Result<Self, String> {
        if !path.is_file() {
            return Err(format!("{} is not a file", path.display()));
        }
        let stop = Arc::new(AtomicBool::new(false));
        let shared = Arc::new(Mutex::new(path));
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let stop_t = Arc::clone(&stop);
        let path_t = Arc::clone(&shared);
        listener
            .set_nonblocking(true)
            .map_err(|e| e.to_string())?;
        let handle = thread::spawn(move || {
            while !stop_t.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let path = path_t.lock().map(|g| g.clone()).unwrap_or_default();
                        let _ = handle_client(&mut stream, &path);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(40));
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(VizStream {
            stop,
            path: shared,
            port,
            handle: Some(handle),
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn set_path(&self, path: PathBuf) {
        if let Ok(mut g) = self.path.lock() {
            *g = path;
        }
    }

}

impl Drop for VizStream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn handle_client(stream: &mut TcpStream, path: &Path) -> Result<(), String> {
    let mut buf = [0u8; 2048];
    let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
    let req = std::str::from_utf8(&buf[..n]).unwrap_or("");
    let first = req.lines().next().unwrap_or("");
    if first.contains("OPTIONS ") {
        write_all(
            stream,
            "HTTP/1.1 204 No Content\r\n",
            &format!("{CORS}Content-Length: 0\r\n\r\n"),
        )?;
        return Ok(());
    }
    if !(first.starts_with("GET /now-playing") || first.starts_with("HEAD /now-playing")) {
        write_all(
            stream,
            "HTTP/1.1 404 Not Found\r\n",
            &format!("{CORS}Content-Type: text/plain\r\nContent-Length: 9\r\n\r\nNot found"),
        )?;
        return Ok(());
    }
    if !path.is_file() {
        write_all(
            stream,
            "HTTP/1.1 503 Service Unavailable\r\n",
            &format!("{CORS}Content-Type: text/plain\r\nContent-Length: 11\r\n\r\nNo track"),
        )?;
        return Ok(());
    }
    let head_only = first.starts_with("HEAD ");
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let total = meta.len();
    let ctype = content_type(path);
    let range = parse_range(req, total);
    match range {
        None => {
            let headers = format!(
                "{CORS}Content-Type: {ctype}\r\nContent-Length: {total}\r\nAccept-Ranges: bytes\r\n"
            );
            if head_only {
                write_all(stream, "HTTP/1.1 200 OK\r\n", &format!("{headers}\r\n"))?;
                return Ok(());
            }
            write_all(stream, "HTTP/1.1 200 OK\r\n", &format!("{headers}\r\n"))?;
            stream_file(stream, path, 0, total)?;
        }
        Some((start, end)) => {
            let len = end.saturating_sub(start).saturating_add(1);
            let headers = format!(
                "{CORS}Content-Type: {ctype}\r\nContent-Length: {len}\r\nContent-Range: bytes {start}-{end}/{total}\r\nAccept-Ranges: bytes\r\n"
            );
            if head_only {
                write_all(stream, "HTTP/1.1 206 Partial Content\r\n", &format!("{headers}\r\n"))?;
                return Ok(());
            }
            write_all(stream, "HTTP/1.1 206 Partial Content\r\n", &format!("{headers}\r\n"))?;
            stream_file(stream, path, start, len)?;
        }
    }
    Ok(())
}

fn write_all(stream: &mut TcpStream, status: &str, rest: &str) -> Result<(), String> {
    stream
        .write_all(status.as_bytes())
        .and_then(|_| stream.write_all(rest.as_bytes()))
        .map_err(|e| e.to_string())
}

fn stream_file(stream: &mut TcpStream, path: &Path, start: u64, len: u64) -> Result<(), String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    if start > 0 {
        use std::io::Seek;
        file.seek(std::io::SeekFrom::Start(start))
            .map_err(|e| e.to_string())?;
    }
    let mut remaining = len;
    let mut chunk = [0u8; 65536];
    while remaining > 0 {
        let take = remaining.min(chunk.len() as u64) as usize;
        let n = file.read(&mut chunk[..take]).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        stream
            .write_all(&chunk[..n])
            .map_err(|e| e.to_string())?;
        remaining -= n as u64;
    }
    Ok(())
}

fn content_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "mp3" => "audio/mpeg",
        "flac" => "audio/flac",
        "ogg" | "oga" => "audio/ogg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "aiff" | "aif" => "audio/aiff",
        _ => "application/octet-stream",
    }
}

fn parse_range(req: &str, total: u64) -> Option<(u64, u64)> {
    let line = req.lines().find(|l| l.to_ascii_lowercase().starts_with("range:"))?;
    let v = line.split(':').nth(1)?.trim();
    let spec = v.strip_prefix("bytes=")?;
    let (start_s, end_s) = spec.split_once('-')?;
    if start_s.is_empty() {
        return None;
    }
    let start: u64 = start_s.parse().ok()?;
    let end = if end_s.is_empty() {
        total.saturating_sub(1)
    } else {
        end_s.parse().ok()?
    };
    if start > end || start >= total {
        return None;
    }
    Some((start, end.min(total.saturating_sub(1))))
}

/// Percent-encode for query values (RFC 3986 unreserved plus leave `/` for URLs).
pub fn pct_encode_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        let safe = matches!(b, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9')
            || matches!(b, b'-' | b'_' | b'.' | b'~' | b':' | b'/');
        if safe {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn range_parses_suffix() {
        let req = "GET /x HTTP/1.1\r\nRange: bytes=10-\r\n";
        let r = parse_range(req, 100).unwrap();
        assert_eq!(r, (10, 99));
    }

    #[test]
    fn serves_get_with_200() {
        let dir = std::env::temp_dir().join("magpie-viz-stream-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tone.wav");
        let mut f = File::create(&path).unwrap();
        f.write_all(b"RIFFfake").unwrap();
        drop(f);
        let srv = VizStream::serve(path.clone()).unwrap();
        let mut stream =
            std::net::TcpStream::connect(format!("127.0.0.1:{}", srv.port())).unwrap();
        stream
            .write_all(b"GET /now-playing HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let mut out = Vec::new();
        stream.read_to_end(&mut out).unwrap();
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("200 OK"));
        assert!(text.contains("RIFFfake"));
    }
}