# Architecture

## Shape

Pure-Rust ArtCraft three-tier workspace. One language, one lockfile, no web stack, no ports.

```text
magpiecraft/
  crates/
    magpiecraft-core      L1  model, catalogue engine, command bus, covers, image helpers
    magpiecraft-store     L1  SQLite schema, migrations, queries, FTS5
    magpiecraft-scan      L1  read-only walker, natural sort, page-folder detection
    magpiecraft-comics    L1  containers, page sources, ComicInfo, name parsing, reader maths
    magpiecraft-health    L1  BLAKE3, manifests, duplicate grouping
    magpiecraft-tools     L1  ffprobe, 7-Zip, PdfCraft subprocess bridge
    magpiecraft-meta      L1  provider facts, rate limiter, provenance
    magpiecraft-sources   L1  federated source registry
    magpie-adapters       shared  OPDS and Jellyfin read-only adapters (standalone)
    magpiecraft-mcp       L2  CLI with --json, and the MCP stdio server
    magpiecraft-app       L3  egui desktop app
```

Dependencies point one way: `core` depends on the eight L1 leaves; `mcp` and `app` depend on `core`.
`magpie-adapters` depends on nothing in this workspace so HomeServeCraft can pin it as a git dependency
(decision D2). Never give it a `path = "../..."` dependency.

## The command bus

Every capability is one `Command` variant:

```rust
pub enum Command {
    Status, Libraries, LibraryAdd { .. }, LibraryRemove { .. },
    Scan { library, full }, Browse { key }, Search { query, limit, mode },
    Item { key }, Pages { key }, PageOffset { .. }, Rtl { .. },
    ProgressGet { key }, ProgressSet { .. }, Continue { .. },
    Stats, Duplicates { .. }, Hash { key },
    ManifestWrite { .. }, ManifestVerify { .. }, Series { .. }, SeriesRtl { .. },
    Inspect { path }, Tools, Sources, Settings, SettingsSet { .. },
}
```

`dispatch(&mut Catalog, Command) -> serde_json::Value` runs it and encodes the outcome:

```json
{"ok": true,  "command": "browse", ...result fields...}
{"ok": false, "command": "browse", "error": "...", "error_type": "invalid"}
```

Object results are merged at the top level so a CLI user reads fields directly. A list result is wrapped
under `value`. `error_type` is stable (`invalid`, `not_found`, `not_implemented`, `confirm_required`,
`io`, `db`, `parse`, `archive`, `range`, `tool`, `not_configured`, `config`); callers never parse the
message.

The CLI, the MCP server and the desktop app all build these variants. The desktop app additionally
calls typed methods (`catalog.browse`, `catalog.pages`, ...) because it wants the structs, not JSON;
both go through the same `Catalog`, so they cannot drift.

## Item identity

```text
lib:<library id>|<path relative to the library root>
lib:3|Manga/Yotsuba/Yotsuba v05.cbz
lib:3                          (or lib:3|) the library root
```

Why not an absolute path: a drive letter changes, and progress must survive it. Why not a base64 blob:
keys appear in CLI commands and JSON, and a human needs to read them. The key is opaque to callers but
greppable in a terminal.

## Database

One SQLite file, WAL, additive migrations (`SCHEMA_VERSION` in `magpiecraft-store/src/schema.rs`).

| Table | Holds |
|---|---|
| `meta` | Schema version and small flags |
| `libraries` | Root, kind, mature flag, direction default |
| `dirs` | Every directory, and whether it is itself a volume |
| `series` | Series per folder (or per parsed name at the root), with a direction override |
| `items` | One row per volume or issue: path, container, size, mtime, page count, series, direction, page offset, hash, missing flag |
| `progress` | Last page, total, finished, title, timestamp, keyed by item key |
| `scans` | One row per scan: counts, duration, full flag |
| `items_fts` | FTS5 index over title, series, path, library (rowid = item id) |
| `item_enrichment` | Read-only metadata copied from Plex, Jellyfin or Calibre: JSON payload per `(library_id, rel, source)` |
| `harvest_runs` | Audit row per metadata harvest pass (counts and timing) |

Three deliberate choices:

- A missing file is marked, not deleted, so reading progress and overrides survive an unplugged drive.
  Browse and search exclude missing rows; statistics count them separately.
- Page lists are not stored. A page list is cheap to rebuild from the archive's central directory, and
  storing 20 million page names for 100,000 items would dwarf the catalogue.
- FTS5 for prefix search, `LIKE` for substring search. `mode: auto` tries FTS first and falls back, so
  typing `loustal` and typing `ousta` both find the volume.

## Scanning contract

```text
walk root read-only
  for each directory: rel path, parent, name, image count, subdirs
  for each file: rel path, name, extension, size, mtime
  a directory is a volume if: not the root, at least N images (default 3),
                              and none of its subdirectories is a volume
compare against the catalogue by (library id, rel path)
  new                     -> probe container (page count, ComicInfo), insert
  size or mtime changed   -> probe, update
  unchanged and known     -> skip entirely, no file opened
  in the catalogue, not seen -> mark missing
```

Guarantees:

- No write, rename or delete inside a library. There is an integration test asserting the cache path is
  outside the library root.
- A corrupt archive does not abort the scan; it is indexed and its page list reports the failure.
- A container this build cannot read (CBR/RAR, PDF pages, AVIF) is still indexed, and asking for pages
  returns `not_implemented` with the reason, never an empty list.

## Covers

Page one of the item, or of the first readable item below a folder. Rendered on a worker thread to a
JPEG in `cache/covers`, then decoded at card size and uploaded as a GPU texture. The UI thread never
opens an archive. At most three covers are uploaded per frame, textures are capped at 400, and a card
that fails gets a "no cover" label rather than an empty rectangle.

Comics, manga and magazines use page-one covers from archives or folders (above). Video, audio, photo
and ebook grids use the **poster cache** instead (see next section).

## Poster cache vs metadata enrichment

Two read-only pipelines from external apps. Neither mutates Plex, Jellyfin or Calibre.

| Pipeline | What it copies | Where it lands | Trigger |
|---|---|---|---|
| Poster import / sweep | JPEG bytes (Plex bundles, Calibre `cover.jpg`, sidecars, preview thumbs, ffmpeg frames) | `cache/covers/<hash>.jpg` plus `.source` sidecar | `poster.import`, `poster.sweep`, dashboard **Sweep all**, background worker |
| Metadata harvest | Titles, summaries, ratings, series, publisher, … as JSON | `item_enrichment` in `catalogue.db` | `harvest`, MCP `media_onboard` `harvest`, dashboard **Harvest metadata** |

Matching is always by the catalogue file's absolute path: Plex `media_parts.file`, Jellyfin Items `Path`,
Calibre `metadata.db` path prefix plus optional `metadata.opf` beside the book. The Inspector reads
enrichment rows only after a harvest pass; until then it says so explicitly.

## The reader

Layout maths live in `magpiecraft-comics::reader` with no UI types:

- `slots()` returns what to draw, in screen order, with a `Crop` per slot.
- `step()` implements one screen forward or back, including the half-page top/bottom alternation and
  the cover-alone exception in two-page mode.
- `position_label()`, `printed_page()`, `goto_printed()`, `prefetch_pages()`.

The egui layer converts slots into textures and rectangles: it decodes on a worker thread at a bounded
width, then paints with a uv rectangle for half-page crops. Because the crop is a uv range, the 12
percent overlap costs nothing extra in memory.

Input is fit-dependent (`magpiecraft-app::reader`):

- **Fit: page** (height-limited, whole page visible): mouse wheel over the canvas turns pages
  (wheel down advances in LTR on Windows/egui); Ctrl + wheel is **window** zoom
  (`theme::handle_ctrl_wheel`, persisted in settings).
- **Fit: width** (column width filled, height may overflow): wheel **pans** vertically inside the
  page; Ctrl + wheel **zooms the page** (0.5x to 3.0x around full width). Window Ctrl + wheel is
  suppressed while the pointer is over the reader canvas so the two zooms do not fight. Pan and
  in-page zoom reset when the page changes or when fit mode toggles.

The desktop app plays **video** and **audio** in-app (see Playback below). CLI/MCP `open` for video
still normalises Windows paths before spawning VLC or mpv when used elsewhere: drive-relative roots
(`E:folder`), `canonicalize` verbatim prefixes (`\\?\`), and native `Command::arg(path)` - see
`magpiecraft-core::paths` and fleet **BUG-096** / TRAPS #51 in `mcp-central-docs`.

## Containers that need an external tool

| Container | Listing pages | Reading a page |
|---|---|---|
| CBZ / ZIP | `zip` crate, central directory | read the entry |
| Image folder | directory listing | read the file |
| CBR / RAR / CB7 / 7Z | `7z l -slt -ba`: an index read, no extraction | extract once into `cache/extract/<key>` behind a `.lock` file, then read the file |
| PDF | `pdfcraft-cli info` page count | `pdfcraft-cli render --page N --dpi 200` into `cache/pdf/<key>`, then read the PNG |

`magpiecraft-comics::Helpers` carries the two tool paths, the cache root, the dpi and the two size caps.
`Catalog::helpers()` builds it from the detected toolchain and the settings, and hands it to every
`PageSet`. A missing tool produces `not_configured` with the variable to set, never an empty page list,
and `Catalog::container_readable` reports a CBR as unreadable when 7-Zip is absent.

The cache key is path, size and mtime, so an edited archive gets a fresh extraction. `enforce_cap`
deletes the least recently touched extraction directories until the cap fits; covers survive because
they are separate JPEGs.

## Organise: plans, journals, quarantine

```text
plan_rename   -> Plan { ops: [Move { from, to }], skipped }  saved to <home>/plans/<id>.json
apply --confirm -> move files, update items/dirs/series + progress keys, journal, rescan the library
undo --confirm  -> move them back, update the keys again, journal marked undone
```

- The naming rules are pure functions (`NamingInput` to a target relative path), so a golden test pins
  the exact output.
- A plan refuses to overwrite: an existing target, two items mapping to the same target, or a source
  that vanished all become `skipped` entries shown in the diff.
- `sanitise_segment` strips Windows-hostile characters, collapses `..` runs and bounds the length, so a
  metadata field cannot escape its folder.
- Reading progress is keyed by the item key, so `move_item_path` rewrites the progress key with the new
  path. Without that, a rename would silently lose the reader's place; there is a round-trip test.
- A delete is `plan_quarantine`, a move into `<home>/quarantine/<timestamp>/<library>/`.
- Applying a plan runs an incremental scan of that library afterwards, so folders and series match the
  new layout immediately.

## The media kind is the first-class axis

The catalogue is not a comics index with extras. Every item carries its own kind, and the library kind
decides how a file is interpreted:

```text
scan::family_of(name)        what the file looks like (archive, pdf, image, video, audio, ebook)
        +
library.kind                 what the library is for
        =
core::classify_item()        (container, media kind) or nothing
```

Rules, all tested:

| File | In a comics library | In a video library | In a photo library | In an ebook library |
|---|---|---|---|---|
| `.mkv` | video | video | video | video |
| `.jpg` | a page, not an item | not an item | a photo | not an item |
| `.cbz` | a volume | not an item | not an item | not an item |
| `.pdf` | a comic | not an item | not an item | a book |
| `.epub` | a book | a book | a book | a book |
| `.srt`, `.opf` | never an item | never an item | never an item | never an item |

Page folders (a folder of images as one volume) exist only in comics, manga and magazine libraries.
Naming presets follow the kind: comics and manga by series and volume, films by title and year, TV
episodes by series folder and SxxExx. Books, music and photos are left alone with a reason, because
their owning app or their tags know better than a file name does.

## Integrity: manifests, the verification schedule, cleanup and backup status

```text
manifest_write  -> blake3 of every file, written under the app data home
verify (status) -> per library: last run, days since, due?          (default 30 days)
verify_run      -> no manifest yet  => write it, record a baseline
                   manifest exists  => compare, record ok/missing/changed
cleanup plan    -> empty folders, orphan sidecars, samples, junk => quarantine
backup status   -> per library: how many of its files exist under each backup root
```

Rules worth knowing:

- A baseline proves nothing yet, and says so (`baseline: true`). The second run is the
  first real verification.
- Every run is a row in `verifications`, so "what is due" is a query, not a guess, and the
  UI or an agent can nag at the right time.
- Cleanup is kind-aware and conservative. Sidecars are `srt/sub/ass/ssa/vtt/idx/sup/nfo`; a
  sidecar whose stem matches a media file in the same folder is kept. `Thumbs.db`,
  `.DS_Store` and `desktop.ini` are junk everywhere. Video samples are small files named
  like a sample next to a much larger file. An ebook library is never cleaned automatically,
  because Calibre keeps `.opf`, covers and `metadata.db` on purpose.
- Cleanup moves things into `quarantine/<timestamp>/<library>/`, so undo is a move back and
  nothing is ever deleted.
- Backup status is a count of files per library under each configured root. It catches a
  backup that never started, one that stopped halfway, and one that is stale. It is not a
  checksum check; manifests and `verify_run` are.
- A backup copy is a plan like any other mutation: `backup-plan --to <root>` lists only the files
  the backup is missing, refuses a root that is inside the library or not mounted, and never
  overwrites a file whose size differs (it reports it instead). On apply each copy is hashed with
  BLAKE3 against its source; a copy that does not match is deleted and reported as a failure,
  because a wrong backup is worse than a missing one. Undo removes the copies, never the library.
  There is a `Copy` op next to `Move` and `Write` for exactly this.
- Near duplicates answer two different questions and say which one they answered:
  - **Images**: a 64-bit dHash (9x8 grayscale, one bit per horizontal neighbour pair) compared
    by Hamming distance. Resized and recompressed copies land within 10 bits; a different photo
    does not. Capped at 5,000 photos per report.
  - **Videos**: the same title, year, episode marker and `Part`/`CD` suffix. That is a name
    comparison, not a fingerprint, and it is labelled as such. Every episode of a series is its
    own key, so a series is not reported as one giant duplicate group; a two-part film is not a
    duplicate of itself; a cast note in brackets is not part of the identity.

## Conversions: presets, plans, encode, undo

A preset is a named, fixed ffmpeg argument list (`presets` shows the exact args):

| Preset | What it does |
|---|---|
| `remux-mkv` | Copy every stream into Matroska. No re-encode: fast and lossless |
| `mp4-compat` | H.264 CRF 20 + AAC 192k with faststart. Plays anywhere |
| `loudnorm` | Copy video, re-encode audio through EBU R128 loudness normalisation (-16 LUFS) |
| `strip-metadata` | Copy the streams, drop every metadata tag |

`plan-convert <key> --preset <id>` plans one video or track into `<stem>.<preset>.<ext>` beside the
source, so two presets never collide. Refuses comics, books and photos, a missing source, an existing
target, and a missing ffmpeg (with the variable to set). Apply runs ffmpeg; the output must probe as
media with a positive duration or it is deleted and counted as a failure. Undo deletes the output.
A backup-style plan does not trigger a pointless rescan, and a conversion never lands on top of the
original.

## Subtitles: catalogue tools and in-app soft cues

- Sidecars are found by stem: `Film 2020.srt` belongs to `Film 2020.mkv`.
- SRT and WebVTT are parsed into cues and rendered back. Timestamps accept `HH:MM:SS,mmm`,
  `HH:MM:SS.mmm` and `MM:SS.mmm`; output always uses full hours so a file can exceed an hour.
- A shift moves every cue. A cue pushed before zero is truncated at zero, not stretched, because
  otherwise the text would appear after it has already finished; a cue pushed entirely before zero is
  dropped and counted.
- Everything writes a *new* file (`<stem>.shifted.srt`, `<stem>.converted.vtt`, or `--out`) and refuses
  to overwrite. The source is never modified.
- ASS/SSA sidecars are parsed for cue times and dialogue in the video viewer; override tags (`{\fn…}`,
  `{\fs…}`, draw codes) are stripped to plain text. Writing ASS back is not built - convert with ffmpeg
  instead.
- Extracting an embedded track is `ffmpeg -map 0:s:N`, invoked as a subprocess. Embedded streams are
  cached as SRT when the viewer needs them. No subtitle decoder is linked into the app.

**In-app video viewer:** soft subtitles only (bottom-centred plain text, no styles). Pick Off, a
sidecar (`.srt`, `.vtt`, `.ass`, `.ssa`), or an embedded track from the transport bar. Not built:
styled ASS layout, subtitle burn-in, or HDR timed text.

Local subtitle generation (whisperx/whisper) writes new SRT sidecars; it is catalogue/MCP work, not
playback.

## Playback (D8, updated 2026-12)

| Kind | Desktop app | CLI `open` / MCP |
|---|---|---|
| Comics | In-app reader | N/A (use app) |
| Photos | In-app viewer | OS hand-off |
| **Video** | In-app viewer via [`ffmpeg-sidecar`](https://crates.io/crates/ffmpeg-sidecar) (subprocess **ffmpeg**, not linked) | VLC / mpv / OS (unchanged) |
| Audio | In-app rodio bar (+ ffmpeg transcode for WMA) | External player |
| Ebooks | In-app text reader for **EPUB** and text-extractable **PDF**; MOBI and similar use the OS handler | OS handler for non-in-app formats |

The fleet rule stays **invoke ffmpeg, do not link libav**: the sidecar crate spawns the same binary as
poster extraction (`MAGPIECRAFT_FFMPEG`, then `PATH`). The viewer runs a second ffmpeg for PCM audio
(rodio) and soft subtitles from sidecars or embedded tracks extracted to cache. Chrome: **←** back to
the library (same as Esc, saves resume), timeline slider, audio and subtitle track combos, ±6 s and
Space transport.

External players when automation or codecs need them:

| Player | Discovery | Resume argument |
|---|---|---|
| VLC | `MAGPIECRAFT_PLAYER`, then `vlc` on PATH, then `C:\Program Files\VideoLAN\VLC\vlc.exe` | `--start-time=<seconds>` |
| mpv | `MAGPIECRAFT_PLAYER`, then `mpv` on PATH | `--start=<seconds>` |
| OS handler | when neither is installed | `cmd /C start "" <file>` |

What the app owns: duration (ffprobe cache), position seconds in `progress`, continue row, and
in-app video position saved on **←** or Esc back from the viewer.

Not built: styled ASS rendering, subtitle burn-in, HDR passthrough, transcoding inside the viewer,
streaming server (HomeServeCraft).

## Why no ports

The desktop app calls the engine in process. The MCP server speaks stdio. There is no localhost HTTP
surface, so nothing has to be registered, firewalled or port-claimed. An opt-in OPDS listener is a Tier
2 decision and would be the only exception.

## Skins, kind colours and backdrops

Three curated skins live in `magpiecraft-app::skins`, after djcraft's skin engine but fitted to a
collector: Magpie Ink (high-contrast dark), Paper Library (warm paper light) and Neon Shelf (black
glass with neon glow). A skin is the whole visual identity: canvas, card, border, text, accent, one
colour per media kind, a card decor (drop shadow or neon glow) and a procedural backdrop (book-cloth
weave, starfield dots, or solid).

Rules that keep it honest:

- The palette is the *only* source of colour. Nothing in the UI hard-codes a grey that could strand a
  light skin on a dark text or vice versa.
- Kind colours are for stripes, dots and glows, never body text: a neon stays legal on any card.
- Backdrops paint inside the page rect only. Painting the whole window covers the menu bar (found on
  camera, during this build).
- The window clear colour comes from the palette too, because eframe's default is hard-coded
  near-black and would frame a light skin in black.
- Contrast is locked per skin in a test: primary text 7:1, secondary 4.5:1, on canvas and on cards.

## Failure behaviour

- Opening the catalogue fails loudly; no silent fallback to memory.
- Settings are written atomically; a corrupt file falls back to defaults instead of blocking startup.
- External tools are optional. Missing ones produce `not_configured`, never a fake success.
- Any unbuilt path says `not_implemented` with a reason a user can act on.
