# Changelog

All notable changes to MagpieCraft. Newest first. Dates are the day the work landed.

## Unreleased

- Changed: The MCP server reports protocol version 2026-07-28 (was 2024-11-05).

## 0.14.3 - 2026-12-31

### Fixed

- Copy and paste work with other programs. Before, copied text stayed inside MagpieCraft.
- Japanese, Korean and Chinese text shows up properly. Before, it could appear as empty boxes.
- Battle Console, Daylight Studio, Synthwave Outrun and Starship Console stay selected. Before, the app went back to
  Baroque Velvet at the next start.

### Changed

- The space skin is now called "Starship Console" and its card frame "Pill bracket". They look the same.

## 0.14.2 - 2026-12-30

- fix(beta): Windows-1252 `.srt` subtitle decoding fallback; comic rename presets preserve `(YYYY)` years; `plan-quarantine` reports accurate operation count; MCP unknown tool returns `unknown tool` instead of missing `operation`; Getting Started places **Add library...** and **Scan drives** above the fold; scrubbed remaining sample names in `docs/TOOLS.md`, `docs/BENCHMARKS.md`, and `docs/ARCHITECTURE.md`, and aligned `docs/FEATURE_MATRIX.md` and `README.md`.
- feat(plex): wired read-only Plex Media Server source adapter (`magpie-adapters::PlexLibrary`) into `magpiecraft-core`, CLI (`plex-source`), and MCP (`media_catalog` `plex_source`) supporting `sections`, `items`, `recent`, and `search`.
- feat(hygiene, stats): added **Export TSV** and **Open folder** helpers to Library Hygiene problems, documented the AVIF indexed-only decision, and added `by_decade` and `by_language` breakdowns to `StatsView`.
- fix(release): the programs start on a Windows without the Visual C++ runtime. Up to 0.14.1 they needed
  `VCRUNTIME140.dll` and did not start on a fresh Windows.
- fix(app): no black console window opens beside the app, and none flash up when it runs a helper.
- fix(app): with a saved zoom below about 65 percent the app crashed at every start.
- feat(app): Spanish, French, Japanese, Korean and Chinese can be chosen as the language; some texts are still English.
- fix(app): the status line shows messages again, such as where an export went or why a folder did not open. They
  were missing since December 6.
- feat(stats): the statistics page lists numbered series with missing volumes.
- feat(installer): asks you to close MagpieCraft when it is still running.
- fix(app): the ffmpeg you download from the video viewer goes into the data folder, without the unused player.
  Before, it stayed in the program folder after uninstalling.

## 0.14.1 - 2026-12-28

- docs: new owner's manual with a drawn cover; it now prints its chapters in full and includes the help.
- fix(app): the app no longer downloads ffmpeg by itself. It used to fetch about 120 MB at the start when
  ffmpeg was missing; now the video viewer offers a button.
- fix(app): video, music and photo libraries show their covers on the Libraries page instead of
  "cover unavailable".
- fix(app): the buttons in the top bar and above the library tree no longer cover each other in a
  narrow window.
- fix(tools): videos shorter than five seconds get a poster.
- docs: README rewritten, pictures retaken, outdated statements corrected.
- fix(app): the browser visualizer gets the whole track. Sending stopped as soon as the player's
  buffer was full, and a request that arrived a moment after its connection was dropped (Windows
  and macOS). A paused player no longer holds up other requests.

## 0.14.0 - 2026-12-24

Changes since v0.13.1 (commit subjects, newest first):

- test(core): integration fixtures use the long temp path too
- test(core): give the Plex fixture the long path the catalogue stores
- i18n: fill every locale catalog to match the English source
- Pin craft-biz to tag v0.3.0 instead of a ../craft-biz path
- docs(help): HELP.md gets the seven Help Center sections
- feat(fonts): install system and CJK faces; glyphs must be drawable
- i18n(de): real umlauts, the bundled font draws them
- refactor(i18n): move onto craft-i18n for CLDR plurals and formatting
- refactor(i18n): use the shared craft-i18n-tsv engine
- i18n: remaining chrome migration, locale picker and plural tree counts
- i18n: Help bodies and dialogs through t(), 100 en rows plus ASCII German
- i18n: migrate chrome to English-as-key tl!, auto locale picker, plural tree counts, BOM-tolerant parse
- i18n: menu, tree, dialog, inspector, onboard catalog rows
- i18n: English-as-key UI migration, auto locale picker, plural tree counts
- i18n: sys-locale lockfile, locale setting accepts auto
- i18n: StudioCraft TSV catalogs, 7 locales, fallback, plurals, fmt, system locale
- dashboard hero wraps buttons when squeezed, taller with explainer lines, KPI stripe no longer covers text

## 0.13.1 - 2026-12-10

- Classical filename analysis (opus, movement, conductor, soloist, orchestras) and MusicBrainz per-track CD lookup; tree leaf bullet and spill fixes; docs sync.

## 0.13.0 - 2026-12-08

Changes since v0.12.1 (commit subjects, newest first):

- test(core): serialize the tests that touch MAGPIECRAFT_PLEX_HOME
- fix(text): repair PowerShell escape and mojibake damage
- feat(enrichment): finish M2 studio (dashboard runs, inspector stale/re-harvest, browse filters, Audible sidecar contract)
- docs(booklet): add DesignCraft A5 PDF + EPUB 3 Owner's Manual and vendored builder
- Drop unused dependencies (core: magpiecraft-meta, meta: thiserror, store: serde_json).
- Clear clippy -D warnings in magpiecraft-app.
- Fix tree label panic on multibyte names and O(n) per-sample audio drain.
- Docs: Immich harvest setup, scoped key, path map; harvest takes a positional source.
- Read-only Immich harvest into item_enrichment.
- Clear clippy -D warnings in tools, store and core.
- Drain subprocess pipes while tools run.

## Unreleased

## 0.14.2 - 2026-12-30

Added:

- **Immich harvest** (read-only): dashboard button and `harvest immich` copy capture time, place, camera and lens,
  description, rating, favourite, people and albums into `item_enrichment`. Matches by `MAGPIECRAFT_IMMICH_PATH_MAP`-mapped
  path, raw path, then a unique file name + size. Needs `MAGPIECRAFT_IMMICH_API_KEY`; a key scoped to `asset.read`,
  `album.read` and `person.read` is enough, so Immich itself refuses writes. See docs/IMMICH.md.
- Inspector rows: Taken, Location, Camera, People, Albums.
- **M2 Enrichment Studio completion:**
  - Dashboard Enrichment Studio now displays each source's latest `harvest_runs` summary (timestamp, matched/stored/failed counts, duration, and error detail when present).
  - Inspector now shows harvested enrichment sources with timestamps, a `[STALE]` badge for rows older than 30 days, and per-source **Re-harvest** buttons that refresh the inspector on completion.
  - Browse view adds enrichment filters (**Year**, **Series**, **Tag / subject**) when the active library has harvested enrichment rows, applied to cards, list, slideshow, and TSV export.
  - Added read-only Audible sidecar metadata contract (`docs/AUDIBLE.md`); zero DRM circumvention or cloud login.

Fixed:

- External tools (curl, 7-Zip, ffprobe) no longer stall until timeout when their output outgrows the pipe buffer:
  stdout and stderr are drained while the process runs.
- Inspector summary no longer panics on long non-ASCII text (cut on a character boundary).
- Docs: `harvest` takes the source as a positional argument (`harvest jellyfin`), not `--source`.

## 0.12.1 - 2026-12-06 (in-app video and ebook reader)

Added:

- **In-app video viewer** (ffmpeg-sidecar decode, rodio audio): timeline slider with scrubbing, `<` back to the
  library. Needs ffmpeg/ffprobe on PATH; common install locations are added automatically.
- **Soft subtitles** in the video viewer: SRT, ASS/SSA sidecars and embedded tracks (cached as SRT); ASS override
  and drawing codes are stripped, plain text overlay only.
- **EPUB and PDF text reader** for ebooks (PDF text layer via `pdf-extract`; scanned PDFs still use the comic reader).

Changed:

- Desktop app opens video, audio and photos in-app instead of handing them to an external player. The CLI `open`
  command still documents VLC/mpv for automation.
- Mouse wheel direction in the comic reader and ebook view now matches Windows conventions.
- HELP, README, ARCHITECTURE, FEATURE_MATRIX, READER_PARITY and the `magpiecraft-video` / `magpiecraft-ebooks`
  MCP skills updated for the new viewers.

Fixed:

- Stale catalogue test that still expected the external-player reason for video.
- `cargo test` no longer pops a Windows "file not found" dialog (the ebook open test launched the OS handler on a
  temp PDF it then deleted).

## 0.12.0 - 2026-12-06 (persisted enrichment harvest)

Added:

- **Photo folders:** in-app viewer with wheel zoom, F11 fullscreen, and folder **Slideshow** queue.
- **Statistics:** multi-column library and drive cards; click a library to browse; **...** menu (scan, copy path, settings, missing-only hygiene view, TSV export, Plex/Jellyfin/Calibre harvest, remove library).
- **Library hygiene:** shared dashboard and Organise card; filter to one library and missing paths only from Statistics.
- **Last.fm scrobbling:** optional username/session key in Settings; `LASTFM_API_KEY` / `LASTFM_API_SECRET` in the environment.
- **Layout:** compact dashboard header; chat rail no longer hidden behind the audio bar.
- **Dashboard** rework (trade dress): media pillars (click opens cross-library browse), enrichment studio (visual vs metadata), agent workflows banner.
- Fleet standard **`SANDRASCHI_TRADE_DRESS.md`** (`sandraschi_trade_dress`) for harness, visuals, personas, and storyboard acts.
- **Enrichment store** (schema 7): `item_enrichment` and `harvest_runs` in the MagpieCraft catalogue only.
- **Harvest from Plex / Jellyfin / Calibre** (dashboard buttons + `harvest` / `harvest.status` commands): read-only Plex
  and Calibre databases plus Jellyfin Items API (HTTP GET only); metadata persisted for inspector display. **Never writes
  to Plex, Jellyfin or Calibre.**
- **Jellyfin:** `MAGPIECRAFT_JELLYFIN_URL` (default `http://127.0.0.1:8096`) and `MAGPIECRAFT_JELLYFIN_API_KEY` when the
  server requires a token; matches catalogue files by `Path`.
- **Calibre `metadata.db`**: path-prefix match plus `metadata.opf` merge when present.
- **Immich / Audible** buttons reserved; return `not_configured` until read-only sources are defined.
- **Audio visualizer:** now-playing bar **Visualizer** opens [butterchurn-mcp](http://127.0.0.1:10879) with the same
  track over loopback HTTP (seek synced via `t=`); WMA uses desktop-audio mode. Setting: `butterchurn_web_url`.
- **CLI / MCP parity:** `browse.pillar`, `item.enrichment`, `poster.stats`, `browse.export_tsv`, `harvest`,
  `harvest.status`, `library.problems` on the command bus; MCP `media_catalog` / `media_search` /
  `media_posters` operations aligned; matching `magpiecraft-mcp` subcommands.

## 0.11.0 - 2026-12-05 (posters, browse UI, Plex and Calibre metadata)

Added:

- **Poster coverage:** `poster.stats` and dashboard card with source breakdown; background **Sweep all**
  (`poster-sweep` / `poster.sweep`, limit 0); `.source` sidecar beside cached JPEGs; ebooks included in sweeps.
- **Calibre covers:** `cover.jpg` beside each book (and in sidecar chain); tagged as `calibre` in poster stats.
- **Browse:** Cards vs **List** view, sort (title, size, mtime), **Export list** (filtered TSV under manifests/).
- **Inspector on click:** Calibre `metadata.opf` fields for ebooks; Plex library row (title, year, summary, …) for
  video/audio; poster source line when known.

## 0.10.1 - 2026-12-05 (drive health, library hygiene, sidebar counts)

Added:

- **Dashboard drive probe:** refreshes automatically when you open the dashboard (and every 30
  minutes while the app runs); Stats reuses the same report.
- **Free-space bars fixed:** volume rows use the correct `size_bytes` / `free_bytes` fields from the
  health report (progress bars and GB lines work again).
- **Growth hints:** `drive_snapshot.json` in the app data folder records free space per letter;
  the dashboard warns when a volume shrinks by 0.5 GB or more since the last check.
- **smartctl enrichment:** when `smartctl` is on PATH, unknown USB/NVMe counters are filled from
  `smartctl -a -j /dev/pdN` and warnings are recomputed.
- **Library hygiene:** `library_problems` lists missing files and containers that did not open during
  scan; dashboard card with click-through to the inspector; MCP `media_catalog` operation
  `library_problems`.
- **Sidebar folder counts:** batch SQL for immediate child folders (`count_items_under_children`) so
  huge trees show `N items` without N separate queries.

## 0.9.1 - 2026-12-05 (left library tree)

Added:

- **Draggable left sidebar:** drag the splitter between the tree and the browse grid; width persists
  in settings (`left_width`).
- **Truncated tree labels:** long folder and item names clip inside the sidebar instead of spilling out.
- **Shorter child names:** when a child repeats the parent prefix (e.g. `Rachmaninov - Concerto`
  under folder `Rachmaninov`), the tree shows the suffix only.
- **Non-blocking tree loads:** expanding huge folders uses `browse_sidebar` on a background thread
  (spinner while loading) instead of freezing the UI on per-folder SQL.

## 0.9.0 - 2026-12-05 (reader input and playback paths)

Added:

- **Fit width wheel behaviour:** over the reader canvas, the mouse wheel pans vertically inside the
  page instead of turning pages; Ctrl + wheel zooms the page (0.5x to 3.0x). Fit page mode is unchanged:
  wheel turns pages, Ctrl + wheel still zooms the whole window.
- **Playback path handoff:** library roots and item paths are normalised on Windows before VLC/mpv
  (drive-relative `E:folder`, strip `\\?\` from `canonicalize`, spawn with native path arguments).

Docs: `docs/READER_PARITY.md` (R25-R28), `docs/ARCHITECTURE.md`, `HELP.md`.

## 0.9.0 - 2026-11-25 (Tier 3: ffmpeg presets)

Added:

- **`presets`**: the four named ffmpeg recipes with what each one runs: `remux-mkv` (copy to
  Matroska, fast, lossless), `mp4-compat` (H.264 CRF 20 + AAC 192k, faststart), `loudnorm` (copy
  video, EBU R128 to -16 LUFS), `strip-metadata` (drop every tag).
- **`plan-convert --preset`**: a conversion plan for one video or track. Refuses comics, books and
  photos ("presets apply to video and audio"), refuses a missing source and an existing target, and
  plans into `<stem>.<preset>.<ext>` beside the source so two presets never collide.
- **Apply encodes with ffmpeg, invoked not linked.** The output must probe as media with a positive
  duration or it is deleted and counted as a failure. Undo (`Encode` op) deletes the output, never
  the source. A backup-style plan does not trigger a pointless rescan.
- Live on the real collection: La Traviata 1982.avi (1.4 GB) remuxed to MKV in 31 s, output probed
  at 6617 s, then undone with the library byte-identical.

180 tests. Still planned in Tier 3: SMART drive health, local subtitle generation (Rust engine only).

Still planned in Tier 3: SMART drive health, local subtitle generation (Rust engine only).

## 0.9.0 - 2026-11-25 (Tier 3: skins)

The beauty pass, modelled on djcraft's skin system but built for a collector, not a club.

Added:

- **Three curated skins**: Magpie Ink (high-contrast dark, the default), Paper Library (warm paper
  light, for daylight cataloguing), Neon Shelf (black glass with neon glow). `View > Skin`, the
  command palette, `set-settings --skin`, or MCP `settings_set skin`. The skin is authoritative:
  `theme` follows it, and the old `--theme` flag maps to the default skin of that mode.
- **Per-kind accent colours** (comics orange, manga pink, video azure, ...), used for cover stripes,
  kind dots and glows; never for body text, so neon stays legal on any card.
- **Card shadows and rounded corners** (drop shadow on Ink and Paper, neon glow on Neon Shelf),
  kind-striped covers, breadcrumb kind chips, ruled section headers, and a thin accent progress bar
  under the reader toolbar.
- **Procedural backdrops**: book-cloth weave on Ink, sparse starfield dots on Neon, solid paper.
  Painted only inside the page area, never over the menu bar (that bug was caught on camera and is
  fixed).
- Every skin locks the fleet contrast rule in a test: primary text 7:1 (AAA) and secondary text
  4.5:1 (AA) on canvas and card; kind accents stay distinct and readable on a card.

Still planned in Tier 3: SMART drive health, local subtitle generation (Rust engine only).

## 0.8.0 - 2026-11-25 (Tier 3: subtitles)

Added:

- **`subs <key>`**: sidecar subtitles for an item (with their cue count) and the embedded subtitle
  tracks ffprobe reports (codec, language, subtitle index).
- **`subs-shift <path> --by <seconds>`**: moves every cue by a signed offset. A cue pushed before zero is
  truncated at zero (never stretched, or the text would appear after it finished); a cue pushed entirely
  before zero is dropped and counted. Writes `<stem>.shifted.srt` and refuses to overwrite.
- **`subs-convert <path> --to srt|vtt`**: SRT to WebVTT and back, with a proper `WEBVTT` header and
  `.` millisecond separators. ASS/SSA is read-only with a reason (it carries styling sections worth
  more than anything this app could regenerate); convert it with ffmpeg.
- **`subs-extract <key> --stream N --out file`**: pulls an embedded track out with
  `ffmpeg -map 0:s:N`, invoked, never linked. ffmpeg is now part of the detected toolchain.
- Parsing is tolerant on purpose: BOM, CRLF, a missing SRT index, WebVTT headers, `NOTE` blocks, cue ids
  and settings after the end time all parse. Non-UTF-8 subtitle files are refused by name rather than
  mangled.

173 tests. Still planned in Tier 3: ffmpeg presets (remux/normalise) and SMART drive health; local
subtitle generation is planned with the other transcription work.

## 0.7.0 - 2026-11-25 (Tier 3: verified backup copy)

Added:

- **`backup-plan --to <root>`** (MCP `media_health backup_plan`) plans the copies a backup still
  needs: only files missing at the target, never a file whose size differs (reported, not clobbered),
  and it refuses a root that is not mounted or that sits inside the library.
- **Verified copies.** Applying a backup plan copies each file and hashes both sides with BLAKE3. A
  copy that does not match is deleted again and reported as a failure. `--fast` keeps the size check
  only.
- **`Copy` as a plan operation**, next to `Move` and `Write`, with undo that removes the copies and
  never touches the library. A backup run no longer triggers a pointless rescan.
- Measured on the real collection: 55 files / 993 MB copied and verified in 10 s, 0 failures; backup
  status then reported "complete, 55 files, 55 items"; undo removed all 55 and left the library
  untouched.

166 tests. Still planned in Tier 3: ffmpeg presets, subtitle tools (extract, convert, shift, local
generation), SMART drive health.

## 0.6.0 - 2026-11-25 (Tier 3: near duplicates)

Added:

- **`near-dupes`** (MCP `media_health near_duplicates`), report only:
  - Images by perceptual hash: 64-bit dHash over a 9x8 grayscale, Hamming distance <= 10. A
    resized or recompressed copy matches; a mirrored picture does not. Capped at 5,000 photos
    per report.
  - Videos by identity key: title, year, episode marker (`S01E02`, `1x02`, season 0 specials and
    episode 0 both accepted) and a `Part`/`CD`/`Disc`/`Vol` suffix. Cast notes in brackets are not
    part of it, so the same recording kept under two names is found.
  - The note says which kind of comparison produced the group.
- Verified against the real collection: 17,381 videos produce exactly one possible duplicate
  (La Traviata 1982, kept twice with and without its cast note), and no false positives from
  series episodes or the two-part Shoah. The first version did group every episode of a series
  and Shoah Part 1 with Part 2; the identity key now carries the episode marker and the part
  suffix, and there is a test for each.

164 tests. Still planned in Tier 3: the verified backup copy, ffmpeg presets, subtitle tools
(extract, convert, shift, local generation), SMART drive health.

## 0.5.0 - 2026-11-25 (Tier 3: integrity)

Pillar C, the part after "find duplicates".

Added:

- **Verification schedule.** `verify` reports which libraries are due (default 30 days) with what
  the last run found; `verify-run` writes the manifest as a baseline the first time, compares
  afterwards, and records every run in a new `verifications` table (schema 6). A corrupt file is
  named by the next run ("changed 1").
- **Cleanup planner.** `plan-cleanup` proposes empty folders, orphan sidecars (`srt`, `sub`, `ass`,
  `ssa`, `vtt`, `idx`, `sup`, `nfo` whose stem matches nothing), sample files and junk
  (`Thumbs.db`, `.DS_Store`, `desktop.ini`) as quarantines, with a reason per file. Kind-aware: an
  ebook library is never cleaned automatically because Calibre keeps `.opf`, covers and
  `metadata.db` on purpose. Apply on confirm, undo restores.
- **Backup status.** `backup` compares each library with the copies under the configured backup
  roots (`backup-roots`) and says complete, partial or not backed up per library. A count, not a
  checksum: `verify_run` is what proves integrity. Verified copy plans are next.
- The scan walker reports files per folder, which is what makes "empty folder" and "orphan
  sidecar" answerable without a second pass over the disk.

Measured: a baseline of 55 files (1 GB) in 8 s. 158 tests.

Still planned in Tier 3: near-duplicate detection (perceptual), SMART drive health, ffmpeg presets,
subtitle tools (extract, convert, shift, local generation), and the verified backup copy.

## 0.4.0 - 2026-11-25 (Open with player, decision D8)

Playback is a hand-off, not a dead end.

Added:

- `open <key>` (CLI, MCP `media_read open`, and a click on a film card in the app) launches the
  configured player with the file and the position it left off at. VLC first (`--start-time`), then mpv
  (`--start`), then the OS handler; `MAGPIECRAFT_PLAYER` overrides discovery. The player is spawned
  detached in its own process group, so it outlives MagpieCraft.
- Films and tracks resume in seconds: schema 5 adds `progress.position_secs` and `duration_secs` and an
  `items.duration_secs` cache filled once by ffprobe. "Continue" lists a film and a comic in one row,
  in the right units (`1:30 / 1:44:28` versus `p.7/220`), and `open` records the attempt before
  launching so a missing player does not lose the film from the queue.
- Comics are refused with a reason ("comics are read in the reader, not handed to a player").
- Pure, tested pieces: `choose_player` precedence, `player_args` per player (including "zero means no
  flag"), and `format_secs`.

Still out, by the same decision: a built-in decoder, subtitle rendering, transcoding, and any streaming
server. 152 tests.

## 0.3.0 - 2026-11-24 (Tier 2: every kind, not just comics)

The catalogue is a collection-wide index. Comics are one module of it.

Added:

- **Every readable file is an item, with its own media kind.** `scan::family_of` classifies the name,
  `core::classify_item` combines it with the library kind: a `.mkv` is a video in any library, a `.jpg`
  is a page in a comics library and a photo in a photo library, a `.cbz` is an item only in a
  comics-like library, a book PDF is a book. Subtitles, `.opf` and other sidecars are never items.
- Schema 4 with an additive migration: `items.media_kind`, backfilled from the library kind for rows
  written before the column existed.
- Statistics per kind, and the app's section headings and cards follow the kind ("VIDEOS (7)", a film
  card says "video", a comic card shows its cover).
- **Kind-aware naming presets**: comics and manga as before, films as `Title (Year).ext` (release tags
  dropped, text after the year kept so a two-part film does not collapse), TV episodes as
  `Series - SxxExx - Title.ext` using the series folder and the `s01e02` / `1x02` marker, specials in
  season 0 included. Books, music and photos are left alone with a reason.
- `plan-rename --preset auto` picks per item; an explicit preset still overrides.
- Page counts are only probed for comic-like containers, so a book library does not pay for a PDF page
  count it never uses.

Measured on the reference collection: 44,493 items across 17 libraries, 5.0 TiB, 1,696,651 pages.
Video library (17,399 items) scanned in 8 s, book library (14,320 items) in 11 s. On the video library
the planner proposes 545 in-place renames and skips 16,785, mostly films whose name has no year.

Fixed:

- `magpiecraft-mcp libraries` printed "no libraries yet" because a list result is wrapped by `dispatch`;
  the printer now looks inside `value`. Regression test added.

## 0.2.0 - 2026-11-24 (Tier 2, first slice)

Reading every container in the collection, and organising it without losing anything.

Added:

- **CBR / RAR / CB7 / 7Z pages through 7-Zip.** Page lists come from the archive index without
  extracting; a page extracts the archive once into the app cache behind a cross-process lock, and the
  cache has a size cap with oldest-first eviction. A missing 7-Zip is `not_configured`, not an empty
  list.
- **PDF pages through PdfCraft.** Page count from `pdfcraft-cli info`, pages rendered at a configurable
  dpi into the cache. No PDF library is linked.
- **Page export**: `page <key> <n> --out path` writes one page byte for byte, and `media_read
  page_export` does the same over MCP.
- **Organise with plans, diffs and an undo journal.** `plan-rename` builds a deterministic plan from
  pure naming rules (golden tested), `apply --confirm` moves the files, updates the catalogue and the
  reading-progress keys, and rescans that library; `undo --confirm` puts everything back. Collisions,
  duplicate targets and vanished sources are reported as skipped, never overwritten. `sanitise_segment`
  stops a metadata field from escaping its folder.
- **Quarantine instead of delete**: `plan-quarantine` moves an item into
  `<home>/quarantine/<timestamp>/<library>/`, and undo brings it back.
- **Review queue**: items whose filename parse was uncertain are stored with a confidence and listed by
  `review`; they clear when the name or the ComicInfo is fixed.
- **`media_curate`** MCP tool (plan, apply, undo, quarantine, review) with `confirm` required for
  anything that touches a file.
- Schema 2 with an additive migration (confidence and review flag on items).
- 146 tests, including golden rename plans, apply/undo round trips with progress migration, quarantine
  round trips, and the CBR end-to-end path.

Not in this version: identify from metadata dumps or APIs, NFO and artwork writing, tag writing, the
Jellyfin/OPDS clients, the OPDS server.

## 0.1.0 - 2026-11-24 (Tier 0 and Tier 1)

First build. Scaffolding plus the inventory engine and the comics reader.

Added:

- Workspace of eleven crates under the ArtCraft containment harness: `magpiecraft-core`, `-store`,
  `-scan`, `-comics`, `-health`, `-tools`, `-meta`, `-sources`, `magpie-adapters`, `-mcp`, `-app`.
  Workspace lints deny `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`.
- SQLite catalogue (WAL, additive schema, FTS5 index): libraries, dirs, items, series, progress,
  scans. Item identity is `lib:<id>|<relative path>`, so moving a drive does not orphan progress.
- Read-only inventory walker: natural sort, skipped system folders, leaf-most page-folder detection.
- Incremental scan by path, size and mtime. Unchanged archives are not reopened. A vanished file is
  marked missing, never deleted, and keeps its reading progress.
- CBZ/ZIP page source (natural order, `__MACOSX` and dotfiles skipped), numbered page folders,
  explicit `not_implemented` for CBR/RAR and PDF pages.
- ComicInfo.xml parser: series, number, volume, title, writer, penciller, publisher, year, summary,
  page count, language, genre, manga flag.
- Filename parsing for series and volume with a confidence score and a review flag.
- Reader layout maths: cover alone in two-page mode, spread pairing, right-to-left display order,
  half-page top and bottom with a 12 percent overlap, printed-page offset, prefetch list, clamping.
- Cover rendering to a JPEG cache under the app data home, from a worker thread in the app.
- Integrity: BLAKE3 on demand, exact duplicates by size then hash, checksum manifests and verification.
- External tool bridge: ffprobe (JSON parse), 7-Zip and PdfCraft discovery with honest
  `not_configured` results.
- CLI with `--json` for every command, and an MCP stdio server with four compound tools
  (`media_catalog`, `media_search`, `media_read`, `media_health`). A synthetic 100,000-file scan
  benchmark (`bench-scan`).
- egui desktop app: library grid with covers, breadcrumbs, folder filter, continue-reading row,
  whole-collection search, reader with spreads, half page, RTL, page jump, offset, progress, keyboard,
  Ctrl + wheel zoom, dark and light high-contrast themes, menu bar with the five-item Help suite.
- 117 tests, clippy clean with the deny gates, fmt clean, MCP probe verified.

Not in this version (see [docs/FEATURE_MATRIX.md](docs/FEATURE_MATRIX.md)): CBR/RAR and PDF page reading, identify/tag/rename,
near-duplicates, backup planner, conversions, federated sources, the collection guide, installer.

## Unreleased

## 0.14.2 - 2026-12-30

Nothing yet.
