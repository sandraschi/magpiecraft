# MagpieCraft Help

Inventory, reader and curator for media you already own. MIT OR Apache-2.0.
No telemetry, no cloud account. This file mirrors the in-app Help Center.

## Get started

### What this app is

MagpieCraft is a desktop catalogue and reader for comics, manga, magazines, film,
music, books and photos you already store on your disks. It indexes folders you
choose into `catalogue.db` under its own data home, shows covers and metadata,
opens comics, photos and video in built-in viewers (video uses **ffmpeg** through
the **ffmpeg-sidecar** crate), plays music and audiobooks in the **audio bar** (rodio),
opens reflowable **EPUB** and **PDF** ebooks in-app (PdfCraft for PDF pages), and uses the OS handler only for formats like MOBI. Optional harvest copies facts and poster JPEGs read-only from
**Plex**, **Jellyfin**, **Calibre**, and **Immich** - see
[docs/PLEX.md](docs/PLEX.md), [docs/JELLYFIN.md](docs/JELLYFIN.md),
[docs/CALIBRE.md](docs/CALIBRE.md), [docs/IMMICH.md](docs/IMMICH.md). Chat and MCP
can search and inspect that catalogue. It never
writes into your library folders.

### What this app is not

Not a downloader, torrenter, stream ripper, or DRM stripper. Not a bulk fix-every-path
database scrubber: missing files are tracked on the dashboard; the **Renames** page
is for uncertain filenames and rename plans you approve. Video and music never launch VLC or mpv from this app; playback is in-app (ffmpeg-sidecar for film, rodio for tracks). CLI `open` is only for ebook types that use the OS handler (not comics, photos, video, or audio).

### Five steps

1. Open Settings and add a library: a name, the folder on your disk, its kind.
2. Scan it. File menu, Scan all libraries, or the Scan button on the library row.
3. Browse: folders and volumes on the Libraries page, whole-collection search with `/`.
4. Read: Enter opens comics in the reader, photos and video in-app, music in the
   audio bar. EPUBs open in the built-in book viewer.
5. Renames: review uncertain scanner names, build rename plans, read the diff,
   apply on confirm; the journal supports undo.

## Functions

- Catalogue: libraries, incremental scan, whole-collection search, series and
  reading progress.
- Reader: CBZ and ZIP pages, CBR through 7-Zip, PDF through PdfCraft,
  ComicInfo metadata, spreads, half-page and right-to-left, fit page or fit
  width (wheel pans vertically in width mode; Ctrl + wheel zooms page or window
  depending on fit).
- Playback: in-app photo and video viewers; EPUB and text-based PDF in the book
  viewer; audio bar for music. Video: timeline slider, audio and subtitle tracks
  (SRT, VTT, ASS as plain text), ← or Esc back to the library. Resume seconds
  stored in the catalogue. See [docs/PLEX.md](docs/PLEX.md) for enrichment from
  servers you already run.
- Renames: film and TV naming presets, rename plans with diff, journal and
  undo, quarantine instead of delete, review queue.
- Verify: BLAKE3 manifests, duplicate and near-duplicate grouping,
  verification schedule, backup status and verified copies.
- Subtitles: list, shift, convert and extract sidecar files next to your films, plus local generation with whisperx/whisper on your own machine.
- Convert plans: FFmpeg presets turned into reviewable plans, applied through
  the same journal as renames.
- Drives: physical disks behind the libraries with health warnings.
- Drive scan: propose one library per level-2 folder of Multimedia Files on each media drive (Settings); confirm what the patterns could not kind.
- Dashboard: four **media pillars** (video, audio, pictures, text); click one to open a cross-library
  item grid (same cap as whole-collection search). Use **Back to browsing** or **Clear pillar** to leave.
- Dashboard also has an **Enrichment studio**
  (poster sweep vs metadata harvest) and an **Agent workflows** card (Chat, MCP skills; deeper automation planned).
- Posters: **Sweep all** imports missing cover JPEGs (Plex, Calibre `cover.jpg`, sidecars, ffmpeg) into
  the app cache only.
- Metadata: **Harvest** from Plex / Jellyfin / Calibre copies read-only facts into the catalogue for the
  metadata panel. Never writes into Plex, Jellyfin or Calibre.
- **Music:** audio tracks play in the bottom bar (rodio). **Visualizer** opens a **built-in WebGL** page on loopback
  (eight GLSL scenes; default **prism-waves**; scene picker and keys 1-9 in the browser; Settings **visualizer scene**
  id). No butterchurn-mcp required. Optional: butterchurn web URL `http://127.0.0.1:10879` for MilkDrop and the full
  shader toolbox. WMA uses desktop-audio mode in the browser.

## Usage

In this window: Libraries page (folders, volumes, Continue reading, `/`
search), Reader (arrows, Space, H, T, R, Home, End), Renames (Review, Plans,
Journals), Settings (libraries, media drives with AI-assisted proposals, reading
preferences, skins including DevCraft LCARS palettes, zoom, LLM provider and chat, plus a separate classifier
pair that defaults to the chat pair), Statistics (totals plus per-library items, pages, bytes).
Left sidebar: drive and folder tree (Ctrl+B to hide). Right rail: Chat and Metadata
tabs (Ctrl+J, Ctrl+I). Single-click selects for metadata; double-click or Enter opens.

Command line (same engine, `--json` for scripts): `magpiecraft-mcp status`,
`libraries`, `propose-libraries`, `scan`, `browse`, `browse-pillar`, `search`, `stats`,
`poster-stats`, `export-browse`, `harvest`, `harvest-status`, `library-problems`,
`review`, `plan-rename`, `apply-plan`, `journals`, `undo`, `duplicates`,
`manifest-write`, `manifest-verify`, `verify-status`, `verify-run`, `backup-status`,
`drives`, `llm` (`status`, `list`, `use [--for classify]`, `set-key`, `evict`, `test`).

MCP server: `magpiecraft-mcp mcp` speaks MCP over stdio (`tools/list`, then
`tools/call`). Portmanteau tools: `media_catalog` (including `browse_pillar`,
`poster_stats`, `browse_export_tsv`, `library_problems`), `media_search`
(`search`, `item`, `enrichment`), `media_read`, `media_transform`,
`media_health`, `media_curate`, `media_onboard` (apps, disks, `harvest`,
`harvest_status`), `media_posters` (import, sweep, `stats`), plus
`magpie_skill_read`. Skill texts are MCP resources too:
`resources/list` shows every `skill://` URI, `resources/read` returns the body.

## Tips and tricks

- The search row searches the whole collection. The filter above the grid
  narrows the folder you are in.
- Scan is incremental: unchanged files are skipped by path, size and time.
  Full rescan re-reads everything and takes longer.
- Removed or unplugged files are kept as missing, so progress is never lost.
  Plug the drive back and scan again.
- Keyboard: arrows, Space, Shift+Space turn pages. H half page, T two pages,
  R right to left. Home and End jump. Escape goes back. `/` jumps to search.
  Enter opens the selected card or folder. Single click selects for metadata,
  double-click opens. Ctrl+J opens the chat tab, Ctrl+I the metadata tab,
  Ctrl+B toggles the library sidebar. F11 toggles reader fullscreen.
- Reader mouse wheel (over the page canvas): **Fit: page** - wheel down turns to
  the next page in LTR (wheel up = previous); Ctrl + wheel zooms the whole
  window. **Fit: width** (toolbar) - wheel pans vertically inside the page;
  Ctrl + wheel zooms the page (about 0.5x to 3x). Book viewer scroll follows the
  same vertical direction. Use Prev/Next or the keyboard when you want a new page
  in fit-width mode.
- Video viewer: Space play/pause, ←/→ seek 6 s, timeline slider in the transport
  bar, F11 fullscreen, ← top bar or Esc back to the library (saves resume).
- Skins: Magpie palettes plus DevCraft imports (Battle Console, Daylight Studio,
  Synthwave Outrun, Star Trek LCARS). Card frame styles include LCARS brackets
  and neon glow; backdrops include starfield warp and sparkle club (animated).

## Common pitfalls and safety

- Mature-flagged libraries are hidden from the grid, search and exports until
  Settings shows them. That is a filter, not a lock.
- Removing a library drops its index rows. The files stay on disk, but rescan
  the folder to get them back.
- Rename, move and convert plans show a diff first and write a journal.
- MagpieCraft writes into your library folders only through a plan you applied, or when you ask for a
  subtitle file, which is saved beside the film unless you name another place; for plans the
  journal can undo it, and quarantine replaces deleting.
- Harvest from Plex, Jellyfin, Calibre and Immich only reads; it never writes into those apps.
- Chat with a cloud model sends your question and catalogue details to that provider; a local
  model keeps them on your machine.
- The visualizer page listens on loopback (127.0.0.1) only.
- Not a downloader, ripper or DRM tool, and none will be added.

## Planned extensions

Marked Planned in `docs/FEATURE_MATRIX.md` (as of 2026-12-13):

- Local subtitle generation on the GPU with a Rust engine (whisper-rs or SpeechCraft).
- A catalogue of physical items on the shelf (Tier 5).
- NFO files and artwork in the Jellyfin and Kodi layout, and tag writing (Tier 2).
- A knowledge graph over federated sources (Tier 4).
- Gaps, a wishlist and a curated guide to legitimate sources (Tier 5).

## Other crafts

- **PdfCraft** renders PDF pages for the reader.
- **DevCraft** skins (Battle Console, Daylight Studio, Synthwave Outrun, Star Trek LCARS) are
  available as palettes.
- **ComicCraft** is the comics module inside MagpieCraft, not a separate app.
- No catalogue data is exchanged with other crafts (as of 2026-12-13).
