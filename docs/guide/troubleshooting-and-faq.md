# Troubleshooting and FAQ

## Common Issues

### Video viewer says ffmpeg is missing
MagpieCraft does not bundle or silently download `ffmpeg` at startup. Click the download button inside the video viewer to place `ffmpeg` into MagpieCraft's own data folder, or install `ffmpeg` on your `PATH`.

### CBR / RAR or scanned PDF pages do not open
CBR/RAR/CB7/7Z archives require `7z` (7-Zip) on `PATH` (or `MAGPIECRAFT_SEVEN_ZIP`), and scanned PDF pages require `pdfcraft-cli`. Run `magpiecraft-mcp status` to see which external tools were detected. Text-based PDFs open directly in the built-in book viewer without PdfCraft.

### Older German or French `.srt` subtitles looked empty
As of v0.14.x, MagpieCraft decodes UTF-8 first and falls back to Windows-1252 (CP1252) automatically, so older Western-European `.srt` files read and shift without losing accents.

### An external drive is unplugged and items show as missing
This is deliberate. MagpieCraft marks unreachable files as **missing** rather than deleting rows, so reading progress, page offsets, and enrichment survive. Reconnect the drive and run **Scan** to clear the missing flag.

### Mature-flagged libraries do not appear in search or grid
Mature libraries are hidden by default across the grid, search, and exports. Enable mature visibility in **Settings** when you want to browse them.

### Installer says MagpieCraft is running
The Windows installer checks for a running `magpiecraft.exe` before overwriting binaries so unsaved state is never lost. Close every MagpieCraft window and click **Retry**.

### Immich or Jellyfin harvest returns `not_configured`
Both servers require a read-only API token in the environment (`MAGPIECRAFT_IMMICH_API_KEY` scoped to `asset.read`, `album.read`, `person.read`; or `MAGPIECRAFT_JELLYFIN_API_KEY`). For Dockerized Immich, also set `MAGPIECRAFT_IMMICH_PATH_MAP` to map container paths to your local drive letters. See `docs/IMMICH.md` and `docs/JELLYFIN.md`.

## Frequently Asked Questions

**Does MagpieCraft ever write into my media folders?**
Only when you explicitly confirm a rename/quarantine/convert plan (all reversible via undo), or when you run a subtitle shift/convert/extract/generate command (which writes a new sidecar file and never overwrites the original). Scanning, cover caching, manifests, and Plex/Jellyfin/Calibre/Immich harvest never touch your media folders or those servers.

**Why does the audio visualizer open a localhost URL?**
The built-in WebGL visualizer serves the current track over loopback (`127.0.0.1`) only, so your browser can render the audio-reactive GLSL shaders locally without opening any external port.

**Can MagpieCraft download missing comics, episodes, or strip Audible DRM?**
No. MagpieCraft works strictly on media files you already own. It contains no downloaders, tracker/indexer integrations, or DRM-removal tools, and none will be added.
