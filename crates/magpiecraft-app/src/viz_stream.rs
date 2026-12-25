//! Loopback HTTP server: built-in GLSL visualizer + audio stream for the browser.

use std::fs::File;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const CORS: &str =
    "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, HEAD, OPTIONS\r\n";

const GLSL_HEADER: &str = "#version 300 es\nprecision highp float;\nuniform vec2 u_resolution;\nuniform float u_time;\nuniform float u_bass;\nuniform float u_mid;\nuniform float u_high;\nuniform float u_bpm;\nuniform float u_beat;\nin vec2 v_uv;\nout vec4 fragColor;\n\n";

const BUILTIN_SCENES: &[(&str, &str, &str)] = &[
    (
        "prism-waves",
        "Prism Waves",
        include_str!("../assets/viz/prism-waves.frag"),
    ),
    (
        "cosmic-bloom",
        "Cosmic Bloom",
        include_str!("../assets/viz/cosmic-bloom.frag"),
    ),
    (
        "voronoi-pulse",
        "Voronoi Pulse",
        include_str!("../assets/viz/voronoi-pulse.frag"),
    ),
    (
        "neon-grid",
        "Neon Grid",
        include_str!("../assets/viz/neon-grid.frag"),
    ),
    (
        "gyroid-pulse",
        "Gyroid Pulse",
        include_str!("../assets/viz/gyroid-pulse.frag"),
    ),
    (
        "aurora-curtain",
        "Aurora Curtain",
        include_str!("../assets/viz/aurora-curtain.frag"),
    ),
    (
        "neon-tunnel",
        "Neon Tunnel",
        include_str!("../assets/viz/neon-tunnel.frag"),
    ),
    (
        "plasma-flow",
        "Plasma Flow",
        include_str!("../assets/viz/plasma-flow.frag"),
    ),
];

const VIZ_SHELL_HTML: &str = include_str!("../assets/viz/shell.html");
const VIZ_APP_JS: &str = include_str!("../assets/viz/app.js");

/// Default built-in shader scene id (Settings -> visualizer_scene).
pub const BUILTIN_SCENE_DEFAULT: &str = "prism-waves";

/// Gallery list for the Settings scene picker: `(id, display name, shader)`.
/// The browser gallery is built from this same array, so the picker can
/// never drift out of sync with the shaders that actually ship.
pub fn builtin_scenes() -> &'static [(&'static str, &'static str, &'static str)] {
    BUILTIN_SCENES
}

static VIZ_SCENES_JS: OnceLock<String> = OnceLock::new();

fn viz_scenes_js() -> &'static str {
    VIZ_SCENES_JS.get_or_init(|| {
        let scenes: Vec<serde_json::Value> = BUILTIN_SCENES
            .iter()
            .map(|(id, name, body)| {
                serde_json::json!({
                    "id": id,
                    "name": name,
                    "frag": format!("{GLSL_HEADER}{body}")
                })
            })
            .collect();
        format!(
            "window.VIZ_SCENES={};window.VIZ_DEFAULT=\"{BUILTIN_SCENE_DEFAULT}\";",
            // A Vec of json! values always serialises; fall back to no scenes anyway.
            serde_json::to_string(&scenes).unwrap_or_else(|_| "[]".to_string())
        )
    })
}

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
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let handle = thread::spawn(move || {
            while !stop_t.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let path = path_t.lock().map(|g| g.clone()).unwrap_or_default();
                        // One thread per connection, not joined: sending to a paused player
                        // waits until it reads on or goes away, and must hold up neither
                        // other requests nor the end of the server.
                        thread::spawn(move || {
                            let _ = handle_client(&mut stream, &path);
                        });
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

fn request_path(request_line: &str) -> &str {
    let raw = request_line.split_whitespace().nth(1).unwrap_or("/");
    raw.split('?').next().unwrap_or("/")
}

/// Loopback URL for the built-in WebGL page (no butterchurn-mcp required).
pub fn builtin_visualizer_url(
    port: u16,
    start_sec: u64,
    desktop_audio: bool,
    scene: &str,
) -> String {
    let scene_id = normalize_builtin_scene(scene);
    let scene_q = pct_encode_query(scene_id);
    if desktop_audio {
        format!("http://127.0.0.1:{port}/visualizer?desktop=1&scene={scene_q}")
    } else {
        format!("http://127.0.0.1:{port}/visualizer?t={start_sec}&scene={scene_q}")
    }
}

/// Map Settings scene ids to a bundled shader; legacy ids remap to default.
pub fn normalize_builtin_scene(scene: &str) -> &'static str {
    let id = scene.trim();
    if id.is_empty() || id == "liquid-chrome" || id == "spectrum-rings" {
        return BUILTIN_SCENE_DEFAULT;
    }
    for (sid, _, _) in BUILTIN_SCENES {
        if *sid == id {
            return sid;
        }
    }
    BUILTIN_SCENE_DEFAULT
}

fn respond_text(
    stream: &mut TcpStream,
    status: &str,
    ctype: &str,
    body: &str,
    head_only: bool,
) -> Result<(), String> {
    let headers = format!(
        "{CORS}Content-Type: {ctype}\r\nContent-Length: {}\r\n",
        body.len()
    );
    if head_only {
        write_all(stream, status, &format!("{headers}\r\n"))
    } else {
        write_all(stream, status, &format!("{headers}\r\n{body}"))
    }
}

fn handle_client(stream: &mut TcpStream, path: &Path) -> Result<(), String> {
    // Windows and macOS hand the listener's non-blocking mode on to the connection: a late
    // request was dropped, and audio stopped as soon as the player's buffer was full.
    stream.set_nonblocking(false).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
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
    let req_path = request_path(first);
    let head_only = first.starts_with("HEAD ");
    if req_path == "/viz-scenes.js" {
        return respond_text(
            stream,
            "HTTP/1.1 200 OK\r\n",
            "application/javascript; charset=utf-8",
            viz_scenes_js(),
            head_only,
        );
    }
    if req_path == "/viz-app.js" {
        return respond_text(
            stream,
            "HTTP/1.1 200 OK\r\n",
            "application/javascript; charset=utf-8",
            VIZ_APP_JS,
            head_only,
        );
    }
    if req_path == "/visualizer" || req_path == "/" {
        return respond_text(
            stream,
            "HTTP/1.1 200 OK\r\n",
            "text/html; charset=utf-8",
            VIZ_SHELL_HTML,
            head_only,
        );
    }
    if !(req_path == "/now-playing"
        || first.starts_with("GET /now-playing")
        || first.starts_with("HEAD /now-playing"))
    {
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
                write_all(
                    stream,
                    "HTTP/1.1 206 Partial Content\r\n",
                    &format!("{headers}\r\n"),
                )?;
                return Ok(());
            }
            write_all(
                stream,
                "HTTP/1.1 206 Partial Content\r\n",
                &format!("{headers}\r\n"),
            )?;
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
        stream.write_all(&chunk[..n]).map_err(|e| e.to_string())?;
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
    let line = req
        .lines()
        .find(|l| l.to_ascii_lowercase().starts_with("range:"))?;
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
    fn serves_builtin_visualizer_html() {
        let dir = std::env::temp_dir().join("magpie-viz-page-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tone.wav");
        let mut f = File::create(&path).unwrap();
        f.write_all(b"RIFFfake").unwrap();
        drop(f);
        let srv = VizStream::serve(path).unwrap();
        let mut stream = std::net::TcpStream::connect(format!("127.0.0.1:{}", srv.port())).unwrap();
        stream
            .write_all(b"GET /visualizer HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let mut out = Vec::new();
        stream.read_to_end(&mut out).unwrap();
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("200 OK"));
        assert!(text.contains("MagpieCraft"));
        assert!(text.contains("viz-app.js"));
    }

    #[test]
    fn serves_viz_scenes_js() {
        let dir = std::env::temp_dir().join("magpie-viz-js-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tone.wav");
        let mut f = File::create(&path).unwrap();
        f.write_all(b"RIFFfake").unwrap();
        drop(f);
        let srv = VizStream::serve(path).unwrap();
        let mut stream = std::net::TcpStream::connect(format!("127.0.0.1:{}", srv.port())).unwrap();
        stream
            .write_all(b"GET /viz-scenes.js HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let mut out = Vec::new();
        stream.read_to_end(&mut out).unwrap();
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("200 OK"));
        assert!(text.contains("prism-waves"));
        assert!(text.contains("cosmic-bloom"));
    }

    /// A server for a made-up file of `len` bytes in its own folder, and a connection to it.
    fn serve_bytes(name: &str, len: usize) -> (VizStream, TcpStream) {
        let dir = std::env::temp_dir().join(format!("magpie-viz-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tone.wav");
        std::fs::write(&path, vec![7u8; len]).unwrap();
        let srv = VizStream::serve(path).unwrap();
        let stream = TcpStream::connect(("127.0.0.1", srv.port())).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        (srv, stream)
    }

    #[test]
    fn a_request_that_arrives_after_the_connection_is_answered() {
        let (_srv, mut stream) = serve_bytes("late", 8);
        thread::sleep(Duration::from_millis(200));
        let mut out = Vec::new();
        let done = stream
            .write_all(b"GET /visualizer HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .and_then(|()| stream.read_to_end(&mut out));
        assert!(done.is_ok(), "{done:?}");
        assert!(String::from_utf8_lossy(&out).contains("200 OK"));
    }

    #[test]
    fn a_paused_listener_gets_the_whole_file_and_blocks_nobody() {
        // More than the socket buffers hold, so sending has to wait for the reader.
        let len = 24 * 1024 * 1024;
        let (srv, mut paused) = serve_bytes("paused", len);
        paused
            .write_all(b"GET /now-playing HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        thread::sleep(Duration::from_millis(300));

        let mut page = TcpStream::connect(("127.0.0.1", srv.port())).unwrap();
        page.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        page.write_all(b"GET /visualizer HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let mut out = Vec::new();
        page.read_to_end(&mut out).unwrap();
        assert!(String::from_utf8_lossy(&out).contains("200 OK"));

        // Closing the server must not wait for the paused listener either.
        let started = std::time::Instant::now();
        drop(srv);
        assert!(started.elapsed() < Duration::from_secs(2));

        let mut all = Vec::new();
        paused.read_to_end(&mut all).unwrap();
        let head = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        assert_eq!(all.len() - head, len);
        let _ = std::fs::remove_dir_all(
            std::env::temp_dir().join(format!("magpie-viz-paused-{}", std::process::id())),
        );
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
        let mut stream = std::net::TcpStream::connect(format!("127.0.0.1:{}", srv.port())).unwrap();
        stream
            .write_all(b"GET /now-playing HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let mut out = Vec::new();
        stream.read_to_end(&mut out).unwrap();
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("200 OK"));
        assert!(text.contains("RIFFfake"));
    }

    #[test]
    fn gallery_lists_unique_ids_including_default() {
        let scenes = super::builtin_scenes();
        assert!(!scenes.is_empty(), "the picker needs at least one scene");
        let mut ids: Vec<&str> = scenes.iter().map(|(id, _, _)| *id).collect();
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), total, "scene ids must be unique");
        assert!(
            scenes
                .iter()
                .any(|(id, _, _)| *id == super::BUILTIN_SCENE_DEFAULT),
            "the default scene must be in the gallery"
        );
        for (id, name, _) in scenes {
            assert!(!name.is_empty(), "scene {id} needs a display name");
            assert_eq!(super::normalize_builtin_scene(id), *id);
        }
        assert_eq!(
            super::normalize_builtin_scene("not-a-scene"),
            super::BUILTIN_SCENE_DEFAULT
        );
        assert_eq!(
            super::normalize_builtin_scene("  prism-waves  "),
            "prism-waves"
        );
    }
}
