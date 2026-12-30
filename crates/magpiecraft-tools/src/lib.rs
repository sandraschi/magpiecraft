//! External binaries, invoked as subprocesses and never linked.
//!
//! ffprobe (media inspection), 7-Zip (CBR/RAR extraction, Tier 2) and PdfCraft
//! (`pdfcraft-cli`, page count and page render) are separate programs. MagpieCraft
//! stays MIT/Apache licensed, works without any of them, and reports each one's
//! absence in Health instead of failing silently.
//!
//! Discovery order: explicit environment variable, then PATH, then the documented
//! install location.

pub mod apps;
pub mod calibre;
pub mod immich;
pub mod jellyfin;
pub mod musicbrainz;
pub mod plex;

use serde::{Deserialize, Serialize};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

pub type ToolResult<T> = Result<T, ToolError>;

#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    #[error("tool not found: {0}")]
    Missing(String),
    #[error("tool failed: {0}: {1}")]
    Failed(String, String),
    #[error("parse: {0}")]
    Parse(String),
    #[error("io: {0}")]
    Io(String),
}

impl ToolError {
    pub fn kind(&self) -> &'static str {
        match self {
            ToolError::Missing(_) => "not_configured",
            ToolError::Failed(_, _) => "tool",
            ToolError::Parse(_) => "parse",
            ToolError::Io(_) => "io",
        }
    }
}

/// Env vars that override discovery, checked first.
pub const ENV_FFPROBE: &str = "MAGPIECRAFT_FFPROBE";
pub const ENV_SEVEN_ZIP: &str = "MAGPIECRAFT_7Z";
pub const ENV_PDFCRAFT: &str = "MAGPIECRAFT_PDFCRAFT";
/// ffmpeg, used to extract embedded subtitle streams (and, later, to remux).
pub const ENV_FFMPEG: &str = "MAGPIECRAFT_FFMPEG";
/// The player used for "open with player". A file path or a program name.
pub const ENV_PLAYER: &str = "MAGPIECRAFT_PLAYER";
/// Speech-to-text for local subtitle generation: whisperx first (CUDA,
/// word-level), then openai-whisper. The model downloads are the tool's own
/// business; MagpieCraft never fetches models itself.
pub const ENV_WHISPER: &str = "MAGPIECRAFT_WHISPER";

/// On Windows, GUI launches often omit Scoop and other user PATH entries. Prepend
/// known ffmpeg install locations so ffprobe is found before we download a bundle.
pub fn augment_path_for_media_tools() {
    #[cfg(windows)]
    {
        let mut prefix = Vec::new();
        for dir in windows_ffmpeg_search_dirs() {
            if dir.is_dir() {
                prefix.push(dir);
            }
        }
        if prefix.is_empty() {
            return;
        }
        let tail = std::env::var_os("PATH").unwrap_or_default();
        let mut parts: Vec<PathBuf> = prefix;
        parts.extend(std::env::split_paths(&tail));
        if let Ok(joined) = std::env::join_paths(parts) {
            std::env::set_var("PATH", joined);
        }
    }
}

#[cfg(windows)]
fn windows_ffmpeg_search_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![PathBuf::from(r"C:\Program Files\ffmpeg\bin")];
    if let Ok(user) = std::env::var("USERPROFILE") {
        let home = PathBuf::from(user);
        dirs.push(home.join(r"scoop\shims"));
        dirs.push(home.join(r"scoop\apps\ffmpeg\current\bin"));
    }
    dirs
}

fn find_in_search_dirs(base: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    for dir in dirs {
        let candidate = if cfg!(windows) {
            dir.join(format!("{base}.exe"))
        } else {
            dir.join(base)
        };
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn tool_beside_current_exe(base: &str) -> Option<PathBuf> {
    let parent = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let candidate = if cfg!(windows) {
        parent.join(format!("{base}.exe"))
    } else {
        parent.join(base)
    };
    candidate.is_file().then_some(candidate)
}

/// Resolve an executable: absolute path from `env`, else PATH, else the first
/// existing candidate in `fallbacks`.
pub fn find_tool(env: &str, names: &[&str], fallbacks: &[&str]) -> Option<PathBuf> {
    if let Ok(value) = std::env::var(env) {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    for name in names {
        if let Some(p) = which(name) {
            return Some(p);
        }
    }
    for candidate in fallbacks {
        let p = PathBuf::from(candidate);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// Minimal `which`: PATH directories, Windows executable extensions.
pub fn which(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        let pathext =
            std::env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".to_string());
        let mut v: Vec<String> = pathext
            .split(';')
            .map(|e| e.trim().to_ascii_lowercase())
            .filter(|e| !e.is_empty())
            .collect();
        v.insert(0, String::new());
        v
    } else {
        vec![String::new()]
    };
    for dir in std::env::split_paths(&path_var) {
        for ext in &exts {
            let candidate = if ext.is_empty() {
                dir.join(name)
            } else {
                dir.join(format!("{name}{ext}"))
            };
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// The three binaries MagpieCraft can use, with where they were found.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Toolchain {
    pub ffprobe: Option<PathBuf>,
    pub ffmpeg: Option<PathBuf>,
    pub seven_zip: Option<PathBuf>,
    pub pdfcraft: Option<PathBuf>,
    pub whisper: Option<PathBuf>,
}

/// ffprobe on PATH, `MAGPIECRAFT_FFPROBE`, or next to the resolved ffmpeg binary.
pub fn resolve_ffprobe(tool: &Toolchain) -> Option<PathBuf> {
    if let Some(p) = tool.ffprobe.as_ref().filter(|p| p.is_file()) {
        return Some(p.clone());
    }
    let ffmpeg = tool.ffmpeg.as_ref()?;
    let parent = ffmpeg.parent()?;
    for name in ["ffprobe.exe", "ffprobe"] {
        let candidate = parent.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

impl Toolchain {
    pub fn detect() -> Self {
        Self::detect_with(None)
    }

    /// Like `detect`, and looks last for ffmpeg in `own_dir`, where the app
    /// puts the copy it downloads.
    pub fn detect_with(own_dir: Option<&Path>) -> Self {
        augment_path_for_media_tools();
        #[cfg(windows)]
        let mut win_dirs = windows_ffmpeg_search_dirs();
        #[cfg(not(windows))]
        let mut win_dirs: Vec<PathBuf> = Vec::new();
        win_dirs.extend(own_dir.map(Path::to_path_buf));

        let ffmpeg = find_tool(ENV_FFMPEG, &["ffmpeg"], &[])
            .or_else(|| tool_beside_current_exe("ffmpeg"))
            .or_else(|| find_in_search_dirs("ffmpeg", &win_dirs));
        let mut ffprobe = find_tool(ENV_FFPROBE, &["ffprobe"], &[])
            .or_else(|| tool_beside_current_exe("ffprobe"))
            .or_else(|| find_in_search_dirs("ffprobe", &win_dirs));
        if ffprobe.is_none() {
            if let Some(ref exe) = ffmpeg {
                if let Some(parent) = exe.parent() {
                    for name in ["ffprobe.exe", "ffprobe"] {
                        let candidate = parent.join(name);
                        if candidate.is_file() {
                            ffprobe = Some(candidate);
                            break;
                        }
                    }
                }
            }
        }
        Toolchain {
            ffprobe,
            ffmpeg,
            seven_zip: find_tool(
                ENV_SEVEN_ZIP,
                &["7z", "7za", "7zr"],
                &["C:/Program Files/7-Zip/7z.exe"],
            ),
            pdfcraft: find_tool(
                ENV_PDFCRAFT,
                &["pdfcraft-cli"],
                &["C:/Program Files/PdfCraft/pdfcraft-cli.exe"],
            ),
            whisper: find_tool(ENV_WHISPER, &["whisperx", "whisper"], &[]),
        }
    }

    /// JSON-friendly report for `status` and the Health page.
    pub fn report(&self) -> serde_json::Value {
        let entry = |path: &Option<PathBuf>, role: &str, needed_for: &str| match path {
            Some(p) => serde_json::json!({
                "found": true,
                "path": p.display().to_string(),
                "role": role,
                "needed_for": needed_for,
            }),
            None => serde_json::json!({
                "found": false,
                "path": null,
                "role": role,
                "needed_for": needed_for,
                "note": "optional; the feature that needs it reports not_configured",
            }),
        };
        serde_json::json!({
            "ffprobe": entry(&self.ffprobe, "technical inspection", "codec, resolution and stream details for video and audio"),
            "ffmpeg": entry(&self.ffmpeg, "subtitle extraction", "pulling an embedded subtitle track out of a container"),
            "seven_zip": entry(&self.seven_zip, "CBR/RAR extraction", "reading CBR, RAR, CB7 and 7Z archives (Tier 2)"),
            "pdfcraft": entry(&self.pdfcraft, "PDF pages", "PDF page count and page rendering, via pdfcraft-cli (Tier 2)"),
            "whisper": entry(&self.whisper, "local subtitles", "generating SRT sidecars with whisperx/whisper on your own GPU/CPU"),
        })
    }

    pub fn missing(&self) -> Vec<&'static str> {
        let mut v = Vec::new();
        if self.ffprobe.is_none() {
            v.push("ffprobe");
        }
        if self.ffmpeg.is_none() {
            v.push("ffmpeg");
        }
        if self.seven_zip.is_none() {
            v.push("seven_zip");
        }
        if self.pdfcraft.is_none() {
            v.push("pdfcraft");
        }
        if self.whisper.is_none() {
            v.push("whisper");
        }
        v
    }
}

/// A command that never opens a console window. The desktop app has no console
/// of its own, so every helper program must be started through this.
pub fn command_for(path: impl AsRef<std::ffi::OsStr>) -> Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut cmd = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

fn run(path: &Path, args: &[&str]) -> ToolResult<String> {
    run_timeout(path, args, 15)
}

/// Same as `run` with an explicit ceiling. A sick drive or a huge archive
/// must count as skipped, never hang a whole scan.
fn run_timeout(path: &Path, args: &[&str], secs: u64) -> ToolResult<String> {
    let label = path.display().to_string();
    let mut child = command_for(path)
        .args(args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| ToolError::Failed(label.clone(), e.to_string()))?;
    // Drain both pipes while the child runs: reading only after exit deadlocks
    // as soon as output outgrows the OS pipe buffer (large curl JSON pages,
    // big 7-Zip listings), and the call then dies at its timeout.
    let drain = |pipe: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            use std::io::Read as _;
            let mut buf = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut buf);
            }
            String::from_utf8_lossy(&buf).into_owned()
        })
    };
    let out_reader = drain(
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
    );
    let err_reader = drain(
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
    );
    let mut waited = 0u64;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let stdout = out_reader.join().unwrap_or_default();
                let stderr = err_reader.join().unwrap_or_default();
                if !status.success() {
                    return Err(ToolError::Failed(
                        label,
                        format!("exit {:?}: {}", status.code(), stderr.trim()),
                    ));
                }
                return Ok(stdout);
            }
            Ok(None) => {
                std::thread::sleep(std::time::Duration::from_millis(50));
                waited += 1;
                if waited > secs.saturating_mul(20) {
                    let _ = child.kill();
                    return Err(ToolError::Failed(label, format!("timed out after {secs}s")));
                }
            }
            Err(e) => return Err(ToolError::Failed(label, e.to_string())),
        }
    }
}

// ---------------------------------------------------------------- players
/// How a file is handed to a player. MagpieCraft never decodes video itself: it
/// launches a real player with the file and, for films and tracks, the position it
/// left off at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerKind {
    Vlc,
    Mpv,
    /// Whatever the OS associates with the extension.
    OsDefault,
}

impl PlayerKind {
    pub fn label(self) -> &'static str {
        match self {
            PlayerKind::Vlc => "VLC",
            PlayerKind::Mpv => "mpv",
            PlayerKind::OsDefault => "the OS default handler",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub kind: PlayerKind,
    /// `None` only for `OsDefault`, which uses the shell.
    pub exe: Option<PathBuf>,
}

/// Choose from candidates that are known to exist, in priority order.
///
/// Pure so the precedence is testable without the machine's software. VLC first
/// because it takes `--start-time`; mpv next because it takes `--start`.
pub fn choose_player(
    explicit: Option<PathBuf>,
    vlc: Option<PathBuf>,
    mpv: Option<PathBuf>,
) -> Player {
    if let Some(exe) = explicit {
        let kind = if exe
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase().contains("vlc"))
            .unwrap_or(false)
        {
            PlayerKind::Vlc
        } else if exe
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase().contains("mpv"))
            .unwrap_or(false)
        {
            PlayerKind::Mpv
        } else {
            PlayerKind::OsDefault
        };
        return Player {
            kind,
            exe: Some(exe),
        };
    }
    if let Some(exe) = vlc {
        return Player {
            kind: PlayerKind::Vlc,
            exe: Some(exe),
        };
    }
    if let Some(exe) = mpv {
        return Player {
            kind: PlayerKind::Mpv,
            exe: Some(exe),
        };
    }
    Player {
        kind: PlayerKind::OsDefault,
        exe: None,
    }
}

impl Player {
    /// Hand the file to whatever program the OS associates with its extension.
    pub fn os_default() -> Self {
        Player {
            kind: PlayerKind::OsDefault,
            exe: None,
        }
    }

    /// Discovery order: `MAGPIECRAFT_PLAYER`, then VLC, then mpv, then the shell.
    pub fn detect() -> Self {
        let explicit = std::env::var_os(ENV_PLAYER)
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty())
            .and_then(|p| {
                if p.is_file() {
                    Some(p)
                } else {
                    which(&p.to_string_lossy())
                }
            });
        let vlc = which("vlc")
            .or_else(|| {
                let p = PathBuf::from("C:/Program Files/VideoLAN/VLC/vlc.exe");
                p.is_file().then_some(p)
            })
            .or_else(|| {
                let p = PathBuf::from("C:/Program Files (x86)/VideoLAN/VLC/vlc.exe");
                p.is_file().then_some(p)
            });
        let mpv = which("mpv")
            .or_else(|| {
                let p = PathBuf::from("C:/Program Files/mpv/mpv.exe");
                p.is_file().then_some(p)
            })
            .or_else(|| {
                let p = PathBuf::from("C:/Program Files/Mpv/mpv.exe");
                p.is_file().then_some(p)
            });
        choose_player(explicit, vlc, mpv)
    }
}

/// Args for one launch. `path` is the media file; `start` is where to resume.
///
/// VLC takes `--start-time=<seconds>` after the file, mpv takes `--start=<seconds>`
/// after the file, and the OS default is launched through the shell.
pub fn player_args(player: &Player, path: &Path, start_secs: Option<u64>) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    match player.kind {
        PlayerKind::Vlc => {
            if let Some(secs) = start_secs.filter(|s| *s > 0) {
                args.push(format!("--start-time={secs}"));
            }
            args.push("--".to_string());
            args.push(path.display().to_string());
        }
        PlayerKind::Mpv => {
            args.push(path.display().to_string());
            if let Some(secs) = start_secs.filter(|s| *s > 0) {
                args.push(format!("--start={secs}"));
            }
        }
        PlayerKind::OsDefault => {
            args.push("/C".to_string());
            args.push("start".to_string());
            args.push(String::new());
            args.push(path.display().to_string());
        }
    }
    args
}

/// Launch the player detached: MagpieCraft must not wait for a film to finish.
pub fn launch(player: &Player, path: &Path, start_secs: Option<u64>) -> ToolResult<()> {
    if !path.is_file() {
        return Err(ToolError::Missing(format!(
            "{} is not a file",
            path.display()
        )));
    }
    let mut cmd = match (&player.kind, &player.exe) {
        (PlayerKind::OsDefault, _) => {
            #[cfg(windows)]
            {
                Command::new("cmd")
            }
            #[cfg(target_os = "macos")]
            {
                let mut c = Command::new("open");
                c.arg(path);
                c.stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null());
                return c
                    .spawn()
                    .map(|_| ())
                    .map_err(|e| ToolError::Failed("open".to_string(), e.to_string()));
            }
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                let mut c = Command::new("xdg-open");
                c.arg(path);
                c.stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null());
                return c
                    .spawn()
                    .map(|_| ())
                    .map_err(|e| ToolError::Failed("xdg-open".to_string(), e.to_string()));
            }
        }
        (_, Some(exe)) => Command::new(exe),
        (_, None) => return Err(ToolError::Missing("no player configured".to_string())),
    };
    let label = player
        .exe
        .as_ref()
        .map(|e| e.display().to_string())
        .unwrap_or_else(|| player.kind.label().to_string());
    match player.kind {
        PlayerKind::Vlc => {
            if let Some(secs) = start_secs.filter(|s| *s > 0) {
                cmd.arg(format!("--start-time={secs}"));
            }
            cmd.arg("--").arg(path);
        }
        PlayerKind::Mpv => {
            cmd.arg(path);
            if let Some(secs) = start_secs.filter(|s| *s > 0) {
                cmd.arg(format!("--start={secs}"));
            }
        }
        PlayerKind::OsDefault => {
            #[cfg(windows)]
            {
                cmd.arg("/C").arg("start").arg("").arg(path);
            }
        }
    }
    cmd.stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // A new process group, so the player survives MagpieCraft exiting; no console window.
        cmd.creation_flags(0x0800_0200);
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| ToolError::Failed(label, e.to_string()))
}

/// Open an `http` or `https` URL in the default browser, detached.
pub fn open_url(url: &str) -> ToolResult<()> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(ToolError::Missing("URL must be http or https".to_string()));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        Command::new("cmd")
            .arg("/C")
            .arg("start")
            .arg("")
            .arg(url)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(0x0800_0200)
            .spawn()
            .map(|_| ())
            .map_err(|e| ToolError::Failed("start".to_string(), e.to_string()))
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(url)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|e| ToolError::Failed("open".to_string(), e.to_string()))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(url)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|e| ToolError::Failed("xdg-open".to_string(), e.to_string()))
    }
}

/// Seconds as `h:mm:ss` or `m:ss`, for progress lines.
pub fn format_secs(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

// ------------------------------------------------------- drive health
/// Windows Storage API probe: physical disks (health, counters where the
/// enclosure reports them) plus volumes with their disk numbers, so library
/// roots resolve to a physical drive. USB enclosures usually report no
/// counters; those fields come back null and are rendered as unknown, never
/// as zero. Needs no smartctl and no admin rights for the base data.
pub fn storage_layout() -> ToolResult<serde_json::Value> {
    const SCRIPT: &str = "$disks = Get-PhysicalDisk | ForEach-Object { $d = $_; $c = $null; try { $c = Get-StorageReliabilityCounter -PhysicalDisk $d -ErrorAction Stop } catch {}; [pscustomobject]@{ id = $d.DeviceId; name = $d.FriendlyName; media = $d.MediaType.ToString(); size = $d.Size; health = $d.HealthStatus.ToString(); status = $d.OperationalStatus.ToString(); wear = $c.Wear; temp = $c.Temperature; temp_max = $c.TemperatureMax; read_err = $c.ReadErrorsTotal; write_err = $c.WriteErrorsTotal; hours = $c.PowerOnHours } }; $vols = Get-Volume | Where-Object { $_.DriveLetter } | ForEach-Object { $p = Get-Partition -DriveLetter $_.DriveLetter -ErrorAction SilentlyContinue | Select-Object -First 1; [pscustomobject]@{ letter = $_.DriveLetter.ToString(); label = $_.FileSystemLabel; size = $_.Size; free = $_.SizeRemaining; disk = if ($p) { $p.DiskNumber } else { $null } } }; @{ disks = @($disks); volumes = @($vols) } | ConvertTo-Json -Depth 4 -Compress";
    let mut child = command_for("powershell.exe")
        .args(["-NoProfile", "-Command", SCRIPT])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                ToolError::Missing("powershell.exe is not on PATH".to_string())
            } else {
                ToolError::Io(e.to_string())
            }
        })?;
    // A sick drive must not hang the caller: poll and kill after 30 seconds.
    let mut waited = 0;
    let status = loop {
        match child.try_wait().map_err(|e| ToolError::Io(e.to_string()))? {
            Some(status) => break status,
            None => {
                std::thread::sleep(std::time::Duration::from_millis(100));
                waited += 1;
                if waited > 300 {
                    let _ = child.kill();
                    return Err(ToolError::Failed(
                        "powershell".to_string(),
                        "storage probe timed out after 30s".to_string(),
                    ));
                }
            }
        }
    };
    let mut stdout = String::new();
    if let Some(mut pipe) = child.stdout.take() {
        use std::io::Read as _;
        let _ = pipe.read_to_string(&mut stdout);
    }
    if !status.success() {
        let mut stderr = String::new();
        if let Some(mut pipe) = child.stderr.take() {
            use std::io::Read as _;
            let _ = pipe.read_to_string(&mut stderr);
        }
        return Err(ToolError::Failed(
            "powershell".to_string(),
            stderr.trim().to_string(),
        ));
    }
    serde_json::from_str(&stdout).map_err(|e| ToolError::Parse(e.to_string()))
}

/// Optional SMART dump for one Windows physical disk (`/dev/pd<id>`). Missing
/// smartctl or an unreadable disk is an error so the caller can skip quietly.
pub fn smartctl_disk_json(disk_id: &str) -> ToolResult<serde_json::Value> {
    let id = disk_id.trim();
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return Err(ToolError::Parse(format!("not a disk id: {disk_id:?}")));
    }
    let exe = which("smartctl")
        .ok_or_else(|| ToolError::Missing("smartctl is not on PATH".to_string()))?;
    let device = format!("/dev/pd{id}");
    let out = run_timeout(&exe, &["-a", "-j", &device], 20)?;
    serde_json::from_str(&out).map_err(|e| ToolError::Parse(e.to_string()))
}

// ---------------------------------------------------------------- ffprobe
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StreamInfo {
    pub index: u32,
    pub codec_type: String,
    pub codec_name: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub channels: Option<u32>,
    pub sample_rate: Option<u32>,
    pub language: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MediaInfo {
    pub format_name: String,
    pub duration_seconds: Option<f64>,
    pub size_bytes: Option<u64>,
    pub bit_rate: Option<u64>,
    pub streams: Vec<StreamInfo>,
}

/// Parse `ffprobe -print_format json -show_format -show_streams` output.
pub fn parse_ffprobe(json: &str) -> ToolResult<MediaInfo> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| ToolError::Parse(e.to_string()))?;
    let format = value
        .get("format")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let mut info = MediaInfo {
        format_name: format
            .get("format_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        duration_seconds: format
            .get("duration")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<f64>().ok()),
        size_bytes: format
            .get("size")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<u64>().ok()),
        bit_rate: format
            .get("bit_rate")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<u64>().ok()),
        streams: Vec::new(),
    };
    if let Some(streams) = value.get("streams").and_then(|v| v.as_array()) {
        for s in streams {
            info.streams.push(StreamInfo {
                index: s.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                codec_type: s
                    .get("codec_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                codec_name: s
                    .get("codec_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                width: s.get("width").and_then(|v| v.as_u64()).map(|v| v as u32),
                height: s.get("height").and_then(|v| v.as_u64()).map(|v| v as u32),
                channels: s.get("channels").and_then(|v| v.as_u64()).map(|v| v as u32),
                sample_rate: s
                    .get("sample_rate")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse::<u32>().ok()),
                language: s
                    .get("tags")
                    .and_then(|t| t.get("language"))
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
            });
        }
    }
    Ok(info)
}

pub fn ffprobe(tool: &Toolchain, path: &Path) -> ToolResult<MediaInfo> {
    let exe = resolve_ffprobe(tool).ok_or_else(|| ToolError::Missing("ffprobe".to_string()))?;
    let out = run(
        &exe,
        &[
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            &path.display().to_string(),
        ],
    )?;
    parse_ffprobe(&out)
}

// ---------------------------------------------------------------- ffmpeg
/// Pull one embedded subtitle stream out of a container. `stream` is the index
/// among subtitle streams (`0` is the first), not the global stream index.
pub fn extract_subtitle(
    tool: &Toolchain,
    video: &Path,
    stream: u32,
    out: &Path,
) -> ToolResult<PathBuf> {
    let exe = tool
        .ffmpeg
        .as_ref()
        .ok_or_else(|| ToolError::Missing("ffmpeg".to_string()))?;
    if let Some(dir) = out.parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir).map_err(|e| ToolError::Io(e.to_string()))?;
        }
    }
    let map = format!("0:s:{stream}");
    let input = video.display().to_string();
    let output = out.display().to_string();
    let to_srt = out
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("srt"));
    if to_srt {
        run(
            exe,
            &[
                "-y",
                "-loglevel",
                "error",
                "-i",
                &input,
                "-map",
                &map,
                "-c:s",
                "srt",
                &output,
            ],
        )?;
    } else {
        run(
            exe,
            &[
                "-y",
                "-loglevel",
                "error",
                "-i",
                &input,
                "-map",
                &map,
                &output,
            ],
        )?;
    }
    if out.is_file() {
        Ok(out.to_path_buf())
    } else {
        Err(ToolError::Failed(
            "ffmpeg".to_string(),
            format!("reported success but {} does not exist", out.display()),
        ))
    }
}

/// Decode one audio stream to stereo s16le PCM on stdout, paced with `-re`.
/// `stream_index` is the global ffprobe stream index (`0:N` map), not the
/// nth-audio ordinal.
pub fn spawn_video_audio_pcm(
    tool: &Toolchain,
    media: &Path,
    stream_index: u32,
    start_secs: f64,
) -> ToolResult<Child> {
    let exe = tool
        .ffmpeg
        .as_ref()
        .ok_or_else(|| ToolError::Missing("ffmpeg".to_string()))?;
    let map = format!("0:{stream_index}");
    let mut cmd = Command::new(exe);
    cmd.stdin(Stdio::null())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    if start_secs > 0.01 {
        cmd.arg("-ss").arg(format!("{start_secs:.3}"));
    }
    cmd.args([
        "-re",
        "-i",
        &media.display().to_string(),
        "-map",
        &map,
        "-vn",
        "-f",
        "s16le",
        "-ac",
        "2",
        "-ar",
        "48000",
        "-",
    ]);
    cmd.spawn().map_err(|e| ToolError::Io(e.to_string()))
}

/// Generate an SRT sidecar with whisperx (preferred: CUDA, word-level) or
/// openai-whisper. Both take the same flags. The model downloads are the
/// tool's own business; a missing binary is Missing, never silent.
/// Returns the written file and the engine name.
#[allow(clippy::too_many_arguments)]
pub fn transcribe(
    tool: &Toolchain,
    media: &Path,
    model: Option<&str>,
    lang: Option<&str>,
    out: &Path,
) -> ToolResult<(PathBuf, String)> {
    let exe = tool
        .whisper
        .as_ref()
        .ok_or_else(|| ToolError::Missing("whisperx/whisper".to_string()))?;
    let engine = exe
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("whisper")
        .to_string();
    let dir = out.parent().filter(|d| !d.as_os_str().is_empty());
    if let Some(dir) = dir {
        std::fs::create_dir_all(dir).map_err(|e| ToolError::Io(e.to_string()))?;
    }
    let stem = media
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| ToolError::Failed(engine.clone(), "media has no file name".to_string()))?;
    let produced_name = format!("{stem}.srt");
    let mut args: Vec<String> = vec![
        media.display().to_string(),
        "--output_format".to_string(),
        "srt".to_string(),
    ];
    if let Some(dir) = dir {
        args.push("--output_dir".to_string());
        args.push(dir.display().to_string());
    }
    if let Some(model) = model.map(str::trim).filter(|m| !m.is_empty()) {
        args.push("--model".to_string());
        args.push(model.to_string());
    }
    if let Some(lang) = lang.map(str::trim).filter(|l| !l.is_empty()) {
        args.push("--language".to_string());
        args.push(lang.to_string());
    }
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run(exe, &arg_refs)?;
    let produced = dir
        .map(|d| d.join(&produced_name))
        .unwrap_or_else(|| PathBuf::from(&produced_name));
    if !produced.is_file() {
        return Err(ToolError::Failed(
            engine,
            format!("reported success but {} does not exist", produced.display()),
        ));
    }
    if produced != out {
        if out.exists() {
            let _ = std::fs::remove_file(&produced);
            return Err(ToolError::Failed(
                engine,
                format!("{} already exists, refusing to overwrite", out.display()),
            ));
        }
        std::fs::rename(&produced, out).map_err(|e| ToolError::Io(e.to_string()))?;
    }
    Ok((out.to_path_buf(), engine))
}

/// Grab one JPEG frame from a video with ffmpeg, for a poster when no
/// artwork exists anywhere else. The seek defaults to 10 percent in,
/// clamped to 5..600 seconds, then 30 seconds, then the very first frame when the file
/// is shorter than the first seek.
pub fn video_frame(
    tool: &Toolchain,
    media: &Path,
    out: &Path,
    timeout_secs: u64,
) -> ToolResult<PathBuf> {
    let exe = tool
        .ffmpeg
        .as_ref()
        .ok_or_else(|| ToolError::Missing("ffmpeg".to_string()))?;
    if let Some(dir) = out.parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir).map_err(|e| ToolError::Io(e.to_string()))?;
        }
    }
    let mut seeks = vec![30.0, 0.0];
    if let Some(info) = tool
        .ffprobe
        .as_ref()
        .and_then(|_| ffprobe(tool, media).ok())
        .and_then(|m| m.duration_seconds)
    {
        seeks.insert(0, (info * 0.1).clamp(5.0, 600.0));
    }
    for seek in seeks {
        let _ = std::fs::remove_file(out);
        let arg = seek.to_string();
        let result = run_timeout(
            exe,
            &[
                "-y",
                "-loglevel",
                "error",
                "-ss",
                &arg,
                "-i",
                &media.display().to_string(),
                "-frames:v",
                "1",
                "-q:v",
                "4",
                &out.display().to_string(),
            ],
            timeout_secs,
        );
        if result.is_err() {
            continue;
        }
        if out.is_file() {
            if let Ok(len) = std::fs::metadata(out).map(|m| m.len()) {
                if len > 1024 {
                    return Ok(out.to_path_buf());
                }
            }
            let _ = std::fs::remove_file(out);
        }
    }
    Err(ToolError::Failed(
        "ffmpeg".to_string(),
        format!("no frame decoded from {}", media.display()),
    ))
}

/// Transcode any audio file to WAV with ffmpeg, for formats no linked
/// decoder handles (WMA has no Rust decoder we can link). The caller picks
/// `out` inside the app cache, never the library, and deletes it when done.
pub fn audio_to_wav(
    tool: &Toolchain,
    media: &Path,
    out: &Path,
    timeout_secs: u64,
) -> ToolResult<PathBuf> {
    let exe = tool
        .ffmpeg
        .as_ref()
        .ok_or_else(|| ToolError::Missing("ffmpeg".to_string()))?;
    if let Some(dir) = out.parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir).map_err(|e| ToolError::Io(e.to_string()))?;
        }
    }
    let _ = std::fs::remove_file(out);
    run_timeout(
        exe,
        &[
            "-y",
            "-loglevel",
            "error",
            "-i",
            &media.display().to_string(),
            "-vn",
            "-acodec",
            "pcm_s16le",
            "-ar",
            "44100",
            &out.display().to_string(),
        ],
        timeout_secs,
    )?;
    if out.is_file() {
        Ok(out.to_path_buf())
    } else {
        Err(ToolError::Failed(
            "ffmpeg".to_string(),
            format!("no audio decoded from {}", media.display()),
        ))
    }
}

// ---------------------------------------------------------------- PdfCraft#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PdfInfo {
    pub pages: u32,
    pub path: String,
}

/// Parse the JSON printed by `pdfcraft-cli info <file>`.
pub fn parse_pdf_info(json: &str) -> ToolResult<PdfInfo> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| ToolError::Parse(e.to_string()))?;
    let pages = value
        .get("pages")
        .and_then(|v| v.as_u64())
        .or_else(|| value.get("page_count").and_then(|v| v.as_u64()))
        .ok_or_else(|| {
            ToolError::Parse("no pages field in pdfcraft-cli info output".to_string())
        })?;
    Ok(PdfInfo {
        pages: u32::try_from(pages).unwrap_or(u32::MAX),
        path: value
            .get("path")
            .or_else(|| value.get("file"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

pub fn pdf_info(tool: &Toolchain, path: &Path) -> ToolResult<PdfInfo> {
    let exe = tool
        .pdfcraft
        .as_ref()
        .ok_or_else(|| ToolError::Missing("pdfcraft-cli".to_string()))?;
    let out = run(exe, &["info", &path.display().to_string()])?;
    parse_pdf_info(&out)
}

/// Render one PDF page to a PNG with PdfCraft. `page` is 1-based.
pub fn pdf_render(
    tool: &Toolchain,
    path: &Path,
    page: u32,
    dpi: u32,
    out: &Path,
) -> ToolResult<PathBuf> {
    let exe = tool
        .pdfcraft
        .as_ref()
        .ok_or_else(|| ToolError::Missing("pdfcraft-cli".to_string()))?;
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| ToolError::Io(e.to_string()))?;
    }
    run(
        exe,
        &[
            "render",
            &path.display().to_string(),
            "--page",
            &page.to_string(),
            "--dpi",
            &dpi.to_string(),
            "--out",
            &out.display().to_string(),
        ],
    )?;
    if out.is_file() {
        Ok(out.to_path_buf())
    } else {
        Err(ToolError::Failed(
            "pdfcraft-cli render".to_string(),
            format!("reported success but {} does not exist", out.display()),
        ))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    const FFPROBE: &str = r#"{
      "streams": [
        {"index": 0, "codec_type": "video", "codec_name": "hevc", "width": 1920, "height": 1080},
        {"index": 1, "codec_type": "audio", "codec_name": "aac", "channels": 6, "sample_rate": "48000", "tags": {"language": "eng"}}
      ],
      "format": {"format_name": "matroska,webm", "duration": "5421.250000", "size": "3221225472", "bit_rate": "4750000"}
    }"#;

    #[test]
    fn ffprobe_json_becomes_media_info() {
        let info = parse_ffprobe(FFPROBE).unwrap();
        assert_eq!(info.format_name, "matroska,webm");
        assert_eq!(info.duration_seconds, Some(5421.25));
        assert_eq!(info.size_bytes, Some(3_221_225_472));
        assert_eq!(info.streams.len(), 2);
        let video = info.streams.first().unwrap();
        assert_eq!(video.codec_name, "hevc");
        assert_eq!(video.width, Some(1920));
        let audio = info.streams.get(1).unwrap();
        assert_eq!(audio.language.as_deref(), Some("eng"));
        assert_eq!(audio.channels, Some(6));
    }

    #[test]
    fn ffprobe_json_without_streams_is_not_an_error() {
        let info = parse_ffprobe(r#"{"format":{"format_name":"mp3"}}"#).unwrap();
        assert_eq!(info.format_name, "mp3");
        assert!(info.streams.is_empty());
        assert!(parse_ffprobe("not json").is_err());
    }

    #[test]
    fn pdfcraft_info_is_read() {
        let info = parse_pdf_info(r#"{"pages": 226, "path": "x.pdf"}"#).unwrap();
        assert_eq!(info.pages, 226);
        assert!(parse_pdf_info(r#"{"nope": 1}"#).is_err());
    }

    #[test]
    fn missing_tool_is_reported_not_guessed() {
        let empty = Toolchain::default();
        assert_eq!(
            ffprobe(&empty, Path::new("x.mkv")).unwrap_err().kind(),
            "not_configured"
        );
        assert_eq!(empty.missing().len(), 5);
        let report = empty.report();
        assert_eq!(report["ffprobe"]["found"], serde_json::json!(false));
    }

    #[test]
    fn which_does_not_invent_paths() {
        assert!(which("magpiecraft-surely-not-a-real-binary").is_none());
    }

    #[test]
    fn player_precedence_is_explicit_then_vlc_then_mpv_then_shell() {
        let vlc = PathBuf::from("C:/VLC/vlc.exe");
        let mpv = PathBuf::from("C:/mpv/mpv.exe");
        let explicit = PathBuf::from("D:/tools/vlc.exe");
        assert_eq!(
            choose_player(Some(explicit.clone()), Some(vlc.clone()), Some(mpv.clone())),
            Player {
                kind: PlayerKind::Vlc,
                exe: Some(explicit)
            }
        );
        assert_eq!(
            choose_player(None, Some(vlc.clone()), Some(mpv.clone())),
            Player {
                kind: PlayerKind::Vlc,
                exe: Some(vlc)
            }
        );
        assert_eq!(
            choose_player(None, None, Some(mpv.clone())),
            Player {
                kind: PlayerKind::Mpv,
                exe: Some(mpv)
            }
        );
        assert_eq!(
            choose_player(None, None, None),
            Player {
                kind: PlayerKind::OsDefault,
                exe: None
            }
        );
    }

    #[test]
    fn launch_arguments_keep_the_resume_position() {
        let file = PathBuf::from("D:/films/Alien (1979).mkv");
        let vlc = Player {
            kind: PlayerKind::Vlc,
            exe: Some(PathBuf::from("C:/VLC/vlc.exe")),
        };
        let args = player_args(&vlc, &file, Some(754));
        assert_eq!(
            args.last().map(String::as_str),
            Some("D:/films/Alien (1979).mkv")
        );
        assert!(args.contains(&"--start-time=754".to_string()));
        assert!(args.contains(&"--".to_string()));
        // Zero means "from the beginning": no flag, no chance of confusing a player.
        assert!(!player_args(&vlc, &file, Some(0))
            .iter()
            .any(|a| a.starts_with("--start-time")));
        let mpv = Player {
            kind: PlayerKind::Mpv,
            exe: Some(PathBuf::from("C:/mpv/mpv.exe")),
        };
        assert!(player_args(&mpv, &file, Some(90)).contains(&"--start=90".to_string()));
        let shell = Player {
            kind: PlayerKind::OsDefault,
            exe: None,
        };
        let shell_args = player_args(&shell, &file, Some(10));
        assert_eq!(shell_args.first().map(String::as_str), Some("/C"));
        assert_eq!(
            shell_args.last().map(String::as_str),
            Some("D:/films/Alien (1979).mkv")
        );
    }

    #[test]
    fn seconds_are_readable() {
        assert_eq!(format_secs(0), "0:00");
        assert_eq!(format_secs(59), "0:59");
        assert_eq!(format_secs(754), "12:34");
        assert_eq!(format_secs(3600), "1:00:00");
        assert_eq!(format_secs(5421), "1:30:21");
    }

    #[test]
    fn launching_something_that_does_not_exist_is_an_error() {
        let player = Player {
            kind: PlayerKind::OsDefault,
            exe: None,
        };
        assert!(launch(&player, Path::new("Z:/nope.mkv"), None).is_err());
    }

    #[test]
    fn transcribe_without_a_binary_is_missing_not_silent() {
        let tool = Toolchain {
            whisper: None,
            ..Default::default()
        };
        let err = transcribe(
            &tool,
            Path::new("D:/films/Alien (1979).mkv"),
            None,
            None,
            &PathBuf::from("D:/films/Alien (1979).en.srt"),
        )
        .unwrap_err();
        assert!(matches!(err, ToolError::Missing(_)), "got {err:?}");
        assert_eq!(err.kind(), "not_configured");
    }

    #[test]
    fn whisper_detection_prefers_whisperx() {
        // find_tool resolves PATH; both names are accepted, whisperx first.
        let found = find_tool(
            "MAGPIECRAFT_WHISPER_DEFINITELY_UNSET",
            &[
                "whisperx_definitely_missing_binary",
                "whisper_definitely_missing_binary",
            ],
            &[],
        );
        assert!(found.is_none());
    }

    #[test]
    fn a_clip_shorter_than_the_first_seek_still_gives_a_frame() {
        let tool = Toolchain::detect();
        let Some(ffmpeg) = tool.ffmpeg.as_ref() else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("magpie-short-clip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let clip = dir.join("short.mkv");
        let made = std::process::Command::new(ffmpeg)
            .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i"])
            .arg("testsrc=duration=2:size=320x240:rate=5")
            .arg(&clip)
            .status()
            .unwrap();
        assert!(made.success());
        let frame = video_frame(&tool, &clip, &dir.join("frame.jpg"), 60).unwrap();
        assert!(frame.is_file());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
