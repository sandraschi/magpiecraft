# MagpieCraft Help

Inventory, reader and curator for media you already own. MIT OR Apache-2.0.
No telemetry, no cloud account. This file mirrors the in-app Help Center.

## Get started

1. Open Settings and add a library: a name, the folder on your disk, its kind.
2. Scan it. File menu, Scan all libraries, or the Scan button on the library row.
3. Browse: folders and volumes on the Libraries page, whole-collection search with `/`.
4. Read: Enter opens a comic, manga or magazine in the reader. Anything else
   offers Launch, which hands the file to VLC, mpv or your system handler.
   Nothing plays inside this app.
5. Curate: the Organise page plans renames, verifies checksums and tracks
   backups. Every plan is a diff first, applied on confirm, recorded in a
   journal you can undo.

## Functions

- Catalogue: libraries, incremental scan, whole-collection search, series and
  reading progress.
- Reader: CBZ and ZIP pages, CBR through 7-Zip, PDF through PdfCraft,
  ComicInfo metadata, spreads, half-page and right-to-left, fit page or fit
  width (wheel pans vertically in width mode; Ctrl + wheel zooms page or window
  depending on fit).
- Playback handoff: films, tracks, books and photos launch in VLC, mpv or the
  system handler with resume positions. No decoder lives here.
- Organise: film and TV naming presets, rename plans with diff, journal and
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
  Inspector. Never writes into Plex, Jellyfin or Calibre.
- **Music:** audio tracks play in the bottom bar (rodio). **Visualizer** opens the butterchurn-mcp webapp
  (`just web` in `butterchurn-mcp`, port 10879): default **GLSL shader** scenes (e.g. `liquid-chrome`) or classic
  **MilkDrop** (`engine=butterchurn`). Settings: web URL, engine, and shader scene id. Same track streams over
  loopback HTTP with seek (`t=`); WMA uses desktop-audio mode in the browser.

## Usage

In this window: Libraries page (folders, volumes, Continue reading, `/`
search), Reader (arrows, Space, H, T, R, Home, End), Organise (Review, Plans,
Journals), Settings (libraries, media drives with AI-assisted proposals, reading
preferences, skins, zoom, LLM provider and chat, plus a separate classifier
pair that defaults to the chat pair), Statistics (totals plus per-library items, pages, bytes).
Left sidebar: drive and folder tree (Ctrl+B to hide). Right rail: Chat and Inspector
tabs (Ctrl+J, Ctrl+I). Single-click selects for the inspector; double-click or Enter opens.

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
  Enter opens the selected card or folder. Single click selects for the
  inspector, double-click opens. Ctrl+J opens the chat tab, Ctrl+I the
  inspector tab, Ctrl+B toggles the library sidebar. F11 toggles reader fullscreen.
- Reader mouse wheel (over the page canvas): **Fit: page** - wheel turns pages;
  Ctrl + wheel zooms the whole window. **Fit: width** (toolbar) - wheel pans
  vertically inside the page; Ctrl + wheel zooms the page (about 0.5x to 3x).
  Use Prev/Next or the keyboard when you want a new page in fit-width mode.

## Common pitfalls and safety

- Mature-flagged libraries are hidden from the grid, search and exports until
  Settings shows them. That is a filter, not a lock.
- Removing a library drops its index rows. The files stay on disk, but rescan
  the folder to get them back.
- Rename, move and convert plans show a diff first and write a journal.
  Deletes go to quarantine, and Undo reverses the journal.
- CBR needs 7-Zip and PDF needs PdfCraft on PATH; video identity needs
  ffprobe. The status command reports what was found.
- Playback is a handoff: positions resume where you left off, but chapters,
  subtitle rendering and transcoding belong to the player.
- A chat answer is grounded in this catalogue, not the internet. With a cloud
  provider selected, the app says so before anything is sent.

## Planned extensions

- SMART drive health: read the disks your libraries sit on and warn before
  they fail.
- Local subtitle generation with a Rust engine, no cloud service.
- Undecided: an OPDS listener for e-readers. It would be the only network port
  in the product, so it stays undecided until the rest is solid.

## Bundled skills

Ten skill texts ship inside the app and double as the chat preprompt: one
source for agents, the chat model and you. One per media type and task:
`magpiecraft-workflow`, `magpiecraft-comics`, `magpiecraft-manga`,
`magpiecraft-magazines`, `magpiecraft-video`, `magpiecraft-audio`,
`magpiecraft-ebooks`, `magpiecraft-photos`, `magpiecraft-curate`,
`magpiecraft-verify`.

Agents read them over MCP (`resources/list`, `resources/read`,
`magpie_skill_read`) or from the command line: `magpiecraft skills list`,
`magpiecraft skills show <name>`, `magpiecraft skills export --to <dir>`.

## Other crafts

- PdfCraft renders the PDF pages (`pdfcraft-cli info` and `render`). Its repo
  is upstream and read-only from here.
- 7-Zip extracts CBR and RAR (`7z` on PATH, Igor Pavlov's tool, invoked only).
- FFmpeg probes (`ffprobe`) and converts (`ffmpeg`) video and audio. Invoked
  only, never linked.
- VLC first, mpv second, then the OS handler for playback. No decoder,
  subtitle renderer or transcoder lives in this repo.
