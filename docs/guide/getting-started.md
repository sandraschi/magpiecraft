# Getting Started

MagpieCraft indexes folders you already own without modifying them. Scans, cover thumbnails, checksum manifests, and enrichment metadata live under MagpieCraft's own data folder.

## Installing

On Windows, download and run the per-user installer (`magpiecraft-<version>-setup.exe`) from GitHub Releases. No administrator rights are required. The installer places `magpiecraft.exe` (desktop app) and `magpiecraft-mcp.exe` (CLI and MCP server) under `%LOCALAPPDATA%\Programs\MagpieCraft`.

To build from source (Rust 1.82 or newer):

```powershell
git clone https://github.com/sandraschi/magpiecraft
cd magpiecraft
cargo build --release --workspace
```

For optional helper tools (`ffmpeg` / `ffprobe` for video, `7z` for CBR/RAR/CB7/7Z, `pdfcraft-cli` for scanned PDF pages), see `INSTALL.md`. Every helper is detected at runtime and never required to start the app.

## First Run: Four Steps

When you launch MagpieCraft with no libraries yet, the **Getting Started** page opens automatically:

1. **Add a library** - click **Add library...** at the top of the welcome card (or open **Settings > Libraries**), choose a name, point it at a folder on your disk, and pick its media kind (`comics`, `manga`, `magazines`, `video`, `audio`, `ebook`, `photo`, or `other`).
2. **Or scan your media drives** - click **Scan drives** to inspect mounted volumes and propose libraries automatically from standard folders.
3. **Scan** - open **File > Scan all libraries** or click **Scan** on a single library row.
4. **Browse and open** - single-click any card or tree node to inspect it in the right rail; double-click or press `Enter` to open it.

![Libraries grid and navigation tree](../screenshots/library-grid.png)

## How Incremental Scanning Works

- The first scan walks every folder read-only and records path, size, modification time, and container info.
- Subsequent scans skip unchanged files by path, size, and mtime, so rescanning a large collection finishes quickly without reopening archives.
- If an external drive is unplugged, its items are marked **missing** rather than deleted so your reading progress and overrides survive. Plug the drive back in and scan again to restore them.

## Where Your Data Lives

MagpieCraft stores its own files in `%LOCALAPPDATA%\magpiecraft` on Windows (`$XDG_DATA_HOME/magpiecraft` on Linux/macOS, or the folder in `MAGPIECRAFT_HOME`):

| Path | Purpose |
|---|---|
| `catalogue.db` | Libraries, items, series, reading progress, enrichment rows, FTS5 search index |
| `settings.json` | Selected skin, zoom, locale, mature library visibility, LLM and visualizer settings |
| `cache/covers/` | Rendered cover thumbnails and harvested poster JPEGs |
| `manifests/` | BLAKE3 checksum manifests and exported TSV tables |
| `quarantine/` | Files moved out of libraries via confirmed quarantine plans (reversible with undo) |
