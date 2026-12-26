# MagpieCraft

**One catalogue for the comics, manga, films, music, books and photos you already own**, written in pure Rust.
Point it at your folders and it lists what is there, shows covers, opens most of it right in the window, and
helps you tidy up with plans you can check first and undo afterwards. No account, no telemetry.

**[Download for Windows](https://github.com/sandraschi/magpiecraft/releases/download/v0.14.0/magpiecraft-0.14.0-setup.exe)** | [First steps](#first-steps) | [What works and what does not yet](#status)

![Libraries page: a tree of libraries on the left, cards with covers on the right](docs/screenshots/library-grid.png)

> **This project is not for piracy.** It contains no and will accept no features, advice or examples
> for obtaining copyrighted works from unauthorised sources (piracy sites, torrent or Usenet
> indexers, trackers, shadow libraries, scene sources), automating such downloads, breaking DRM, or
> scraping metadata from grey sources. Metadata comes from embedded data, your own files, openly
> licensed dumps and official APIs under their terms. Issues and pull requests that add any of the
> above are rejected. **It does not second-guess where your existing files came from** - we are not
> the copyright police; MagpieCraft indexes and organises folders you choose and does not audit the
> provenance of what is already on your disks.

## What you can do

- **Index everything you own** - video, audio, ebooks, comics, manga, magazines, and photos. After the first
  scan only new and changed files are opened again. Drives you unplug stay in the catalogue.
- **Read comics in-app** - double pages, half-page mode, right to left for manga, series from ComicInfo files,
  zoom inside the page. CBZ and folders of images work directly, CBR and PDF with a helper program.
- **Watch and listen in-app** - photos, video with audio tracks and subtitles, music in a bar at the bottom,
  EPUB and PDF books. MOBI and similar open in your usual reader.
- **Search and inspect** - one search box for the whole collection, statistics per library and per drive.
- **Curate safely** - rename plans with a before and after list, quarantine instead of delete, undo.
- **Check and back up** - exact and near duplicates, checksums that reveal damaged files, verified copies to a
  backup drive.
- **Subtitles** - shift, convert, extract, and write them from speech with Whisper if you have it installed.
- **Enrich from servers you already run** - read-only posters and details from **[Plex](docs/PLEX.md)**,
  **[Jellyfin](docs/JELLYFIN.md)**, **[Calibre](docs/CALIBRE.md)**, and **[Immich](docs/IMMICH.md)** go into
  MagpieCraft's own database, never into their stores.

## Install

**Windows 11:** download
[magpiecraft-0.14.0-setup.exe](https://github.com/sandraschi/magpiecraft/releases/download/v0.14.0/magpiecraft-0.14.0-setup.exe)
and run it. It needs no admin rights and adds a Start menu entry and an uninstaller. The file is not signed, so
Windows may show a warning: **More info**, then **Run anyway**.

The [release page](https://github.com/sandraschi/magpiecraft/releases/latest) also has a portable zip, the plain
**`magpiecraft.exe`** (app) and **`magpiecraft-mcp.exe`** (command line and MCP server), and checksums.

**Linux and macOS:** no download, and not tested. Only Windows is built and tested automatically.

**Optional helpers.** The app starts without them; the features that need one say so. `magpiecraft-mcp status`
lists what was found.

| Helper | Needed for |
|---|---|
| ffmpeg and ffprobe | playing video, poster pictures from films, converting |
| 7-Zip | CBR, RAR, CB7 and 7Z comics |
| [PdfCraft](https://github.com/storytold/pdfcraft) | scanned PDFs and PDF comics |
| Whisper or WhisperX | subtitles from speech |

> **Owner's Manual (Read on iPhone / Tablet / Desktop)**: Download the [**EPUB 3 e-book**](https://github.com/sandraschi/magpiecraft/releases/download/v0.14.0/magpiecraft-manual-v0.14.0.epub) (Apple Books, Kindle, Kobo, Calibre) or the [**Print-Ready A5 PDF**](https://github.com/sandraschi/magpiecraft/releases/download/v0.14.0/magpiecraft-manual-v0.14.0.pdf) ([source files](docs/booklet/)).

## First steps

1. Start MagpieCraft and choose **File > Add library...**: a name, a folder on your disk, and its kind.
2. Choose **File > Scan all libraries**. The first scan of a large comics collection can take an hour, because
   every archive is opened once for its page count.
3. Double-click a card to read, watch or listen. `/` jumps to the search box, `Escape` goes back.
4. In the reader: arrows and `Space` turn pages, `T` two pages, `H` half page, `R` right to left, `F11` full screen.
5. To tidy up, open **Renames**, build a plan, read it, and only then apply it.

More keys and tips are in [HELP.md](HELP.md), which is also the help inside the app.

## Screenshots

All pictures show a small generated demo collection, not real media.

| Comic folders | Comics reader | Photo viewer |
|---|---|---|
| ![Folders](docs/screenshots/browse-volumes.png) | ![Reader](docs/screenshots/reader-page.png) | ![Photo viewer](docs/screenshots/photo-viewer.png) |

| Video library | Renames | Neon Shelf skin |
|---|---|---|
| ![Video library](docs/screenshots/library-video.png) | ![Renames](docs/screenshots/organise.png) | ![Neon Shelf skin](docs/screenshots/skins-neon-grid.png) |

Eleven skins are built in. More pictures: [skin settings](docs/screenshots/skins-settings.png),
[Paper Library volumes](docs/screenshots/skins-paper-volumes.png),
[Neon reader](docs/screenshots/skins-neon-reader.png).

## Use it with an AI assistant

`magpiecraft-mcp` is an MCP server with 15 tools, so an assistant can search and organise the same catalogue.
Setup for Claude Desktop is in [INSTALL.md](INSTALL.md#4-register-the-mcp-server). Then ask, for example:

- "How many items and pages does each library have, and what is missing?"
- "List up to 20 items in my catalogue that cannot be opened."
- "Make a rename plan for the library Demo and tell me what it would change."

Applying or undoing a plan needs an explicit confirmation in the call. The app has its own chat too, with a local
model or a cloud provider you set up.

## Your files and your privacy

- **Scanning only reads.** Covers, checksums and the database live in MagpieCraft's own folder.
- **Renames, moves, conversions and backup copies** happen only when you apply a plan, and can be undone.
- **New files next to your films** appear only when you ask for them: a converted copy, or a subtitle file.
- **Network:** a cloud chat model gets your question and the catalogue details it needs; a CD lookup asks
  MusicBrainz; Last.fm is off until you enter your keys; enrichment talks to your own servers.
- **The music visualizer** opens in your browser through a port that only your own computer can reach.

## Status

Version 0.14.0, used by its author on Windows 11 with well over 100,000 items. Windows 10 is not tested. The full list is in
[docs/FEATURE_MATRIX.md](docs/FEATURE_MATRIX.md).

| Area | State |
|---|---|
| Catalogue, search, comics reader, photo and book viewers | Implemented |
| Rename plans, quarantine, undo, duplicates, checksums, backup copies | Implemented |
| Details from Plex, Jellyfin, Calibre, Immich | Implemented |
| Video viewer | Partial: styled subtitles show as plain text |
| AVIF pages | Partial: listed, but not shown |
| Interface languages | English and German; some texts are still English only |
| Writing tags or NFO files, OPDS server, physical shelf | Planned |

**Known in 0.14.0, fixed for the next release:** if ffmpeg is missing, the app fetches it (about 120 MB) at the
start without asking; from the next release it asks. Video, music and photo libraries show "cover unavailable" on
the Libraries page.

## Documentation

| Doc | Contents |
|---|---|
| [HELP.md](HELP.md) | Keys, what works in the window, what does not |
| [INSTALL.md](INSTALL.md) | Releases, first library, MCP config, data directory, env vars, troubleshooting |
| [docs/PLEX.md](docs/PLEX.md), [JELLYFIN](docs/JELLYFIN.md), [CALIBRE](docs/CALIBRE.md), [IMMICH](docs/IMMICH.md), [AUDIBLE](docs/AUDIBLE.md) | Read-only enrichment, one page per source |
| [docs/FEATURE_MATRIX.md](docs/FEATURE_MATRIX.md) | Implemented / partial / planned features |
| [docs/TOOLS.md](docs/TOOLS.md) | CLI commands and MCP tools |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Crates, command bus, schema; each crate has its own README under `crates/` |
| [docs/READER_PARITY.md](docs/READER_PARITY.md) | Reader contract vs prototype |
| [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) | Tests, fixtures, quality gates, screenshots, contributing |
| [docs/BENCHMARKS.md](docs/BENCHMARKS.md) | Measured scan performance |
| [docs/ATTRIBUTION.md](docs/ATTRIBUTION.md) | Provider terms and tool licences |
| [docs/PRD.md](docs/PRD.md) | Pointers to product requirements |
| [CHANGELOG.md](CHANGELOG.md) | Version history |

## Build from source

You need a current stable Rust toolchain and a working graphics driver.

```powershell
git clone https://github.com/sandraschi/magpiecraft
cd magpiecraft
cargo build --release --workspace
.\target\release\magpiecraft.exe
```

The app, the command line and the MCP server share one engine and call it directly, without a background
service. Details: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Licence

MIT OR Apache-2.0, at your choice. No copyrighted media in this repository - fixtures are generated in
tests. External tools are subprocesses, not linked ([docs/ATTRIBUTION.md](docs/ATTRIBUTION.md)).
