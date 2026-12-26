# Feature matrix

Status is `Implemented`, `Partial` or `Planned`. Nothing is implied by omission.
The primary [README](../README.md) stays short; this file is the detailed contract for what is built,
what is partial, and what is still planned.

Binding product tiers and decisions: [PRD.md](PRD.md) and fleet `mcp-central-docs/projects/mediacraft/`.

## A. Inventory and catalogue

| Feature | Status | Notes |
|---|---|---|
| Library roots, multiple kinds, mature flag | Implemented | Mature libraries are hidden from the grid, from search and from the CLI until enabled |
| Every media kind indexed: video, audio, ebook, comic, manga, magazine, photo | Implemented | Kind comes from the file's format and the library's kind; subtitles, `.opf` and other sidecars are not items |
| Kind totals in statistics | Implemented | Items, bytes and pages per kind |
| Incremental scan by path, size and mtime | Implemented | Unchanged archives are not reopened |
| CBZ / ZIP page listing and page count | Implemented | Natural order, `__MACOSX` and dotfiles skipped |
| Numbered image folders as volumes | Implemented | Leaf-most folder with at least N images (default 3, configurable) |
| CBR / RAR / CB7 / 7Z | Implemented | Page list from the 7-Zip index (no extraction); pages extracted once into the app cache with a lock and a size cap |
| PDF | Implemented | Page count from `pdfcraft-cli info`, pages rendered by PdfCraft at 200 dpi into the cache |
| AVIF | Partial | Indexed; the decoder decision (native library cost) is still open |
| ComicInfo.xml | Implemented | Series, number, year, page count, credits, right-to-left flag |
| Series grouping from folders and file names | Implemented | Parsing with confidence; uncertain names go to the review queue |
| Review queue | Implemented | `review`, and `media_curate review`; clears when the name or ComicInfo is fixed |
| BLAKE3 on demand | Implemented | `hash`, or `media_health hash` |
| Exact duplicates | Implemented | Size first, then hash |
| Checksum manifests and verification | Implemented | Tab separated, written outside the library |
| Verification schedule | Implemented | `verify` says what is due (default 30 days); `verify-run` writes the baseline, compares afterwards, and records every run |
| Cleanup: empty folders, orphan sidecars, samples, junk | Implemented | A plan of quarantines with reasons; an ebook library is never touched automatically |
| Backup status (3-2-1 view) | Implemented | Compares each library with the copies under the configured backup roots; a count, not a checksum |
| Verified backup copy | Implemented | `backup-plan --to <root>` copies what is missing, checksums every copy against its source, never overwrites, and undo removes only the copies |
| ffmpeg presets, planned and applied like everything else | Implemented | `presets` lists the four recipes; `plan-convert --preset` plans one video or track, apply encodes with ffmpeg, undo deletes the output |
| Subtitles: list sidecars and embedded tracks | Implemented | `subs <key>` shows sidecars with their cue count and the embedded streams ffprobe reports |
| Subtitles: shift and convert (SRT/VTT) | Implemented | Pure text: `subs-shift --by <seconds>`, `subs-convert --to srt\|vtt`. New file only, never overwrites; ASS shift/convert via ffmpeg first |
| Subtitles: extract an embedded track | Implemented | `subs-extract --stream N --out file` through ffmpeg |
| Subtitles: local generation | Partial | `subs-generate` runs an installed whisperx or whisper; a built-in Rust engine (whisper-rs or speechcraft) is planned |
| Near-duplicate detection | Implemented | Images by perceptual hash (dHash, 10 of 64 bits); videos by title, year, episode marker and Part/CD suffix. The report says which is which |
| Verified backup copy | Implemented | `backup-plan --to <root>` copies what is missing, checksums every copy against its source, never overwrites, and undo removes only the copies |
| ffmpeg presets: remux, MP4 compat, loudness, strip metadata | Implemented | Planned per item with `plan-convert`, encoded on apply, output verified, undo deletes it |
| Drive health (SMART) | Partial | Dashboard probes free space, growth snapshots, and smartctl JSON when on PATH; native Windows SMART API still a gap |
| FTS5 search | Implemented | Prefix tokens, diacritics folded, substring fallback |
| Offline drive catalogue | Partial | Per-volume item counts and online state; dashboard probes free space and growth between checks |
| Technical inspection (ffprobe) | Implemented | Video and audio files; ffprobe is optional |
| Broken-file detection | Partial | A corrupt archive reports an unreadable page list; decode checks are Tier 3 |
| Statistics and reports | Partial | Sizes, pages, kinds, drives; decades, languages and gaps are Tier 3+ |
| Physical items (shelf catalogue) | Planned | Tier 5 |

## B. Identify, tag and organise

| Feature | Status | Notes |
|---|---|---|
| Rename plan with diff | Implemented | Pure naming rules, golden tested; collisions are reported and refused, never overwritten |
| Kind-aware presets: comics, manga, films, TV episodes | Implemented | `auto` picks by item kind; a rename never moves an item out of its folder |
| Books and music naming | Partial | Files are never renamed by guesswork (Calibre, BookCraft and your tagger own that); classical file names are read-only analysed (opus, movement, conductor, soloist, orchestra) and shown in the item and inspector |
| Apply on confirm | Implemented | `apply --confirm`; refuses without it |
| Undo journal | Implemented | Every applied plan is journalled; `undo --confirm` restores paths and reading progress; a journal undoes once |
| Quarantine instead of delete | Implemented | Moves into `quarantine/<timestamp>/<library>/`; undo returns the file |
| Reading progress follows a rename | Implemented | The progress key is rewritten with the item path |
| Identify from metadata | Partial | MusicBrainz CD lookup per track (`cd-identify`: work, conductor and year become a recording search, releases come back as CD candidates, the pick is stored as `musicbrainz` enrichment); local dumps first (GCD, MangaBaka), other APIs still planned |
| Classical filename analysis: catalogue numbers, movements, conductor, soloist, orchestras | Implemented | Pure string parse (`parse-classical`); opus/KV/BWV/D./Hob/WoO/RV/HWV and Sandra's ensemble abbreviations; tree leaves strip the parent prefix and truncate with an ellipsis |
| NFO and artwork in Jellyfin/Kodi layout | Planned | Tier 2 remainder |
| Tag writing | Planned | Tier 2 remainder |

## C to F (later tiers)

| Pillar | Status |
|---|---|
| C. Near duplicates, backup planner, SMART | Implemented (Tier 3) |
| D. Convert, subtitle generation (incl. local whisper), CD ripping, print scanning | Partial: sidecars listed/shifted/converted/extracted/generated locally; the rest planned |
| E. Knowledge graph and federated sources | Planned (Tier 4; the source registry exists) |
| F. Gaps, wishlist and the curated source guide | Planned (Tier 5) |

## Reader and interfaces

| Feature | Status |
|---|---|
| egui library grid with covers, breadcrumbs, folder filter | Implemented |
| Hideable left sidebar: drives and folder hierarchy, single click opens and selects | Implemented |
| Single-click select with inspector, double-click/Enter opens | Implemented |
| Right rail with Chat and Inspector tabs (Ctrl+J, Ctrl+I, closable) | Implemented |
| Dashboard landing page: totals, per-drive usage, curation pipeline, warnings | Implemented |
| Continue-reading row | Implemented |
| Whole-collection search box | Implemented |
| Reader: single page, spread with cover alone, half page, RTL, page jump, offset | Implemented |
| Reader: fit width wheel pan and Ctrl+wheel in-page zoom (fit page: wheel down = next page LTR, Ctrl+wheel window) | Implemented |
| In-app EPUB and text-extractable PDF reader (chapter/page nav; scanned PDF via PdfCraft comics path) | Implemented | MOBI and similar still use the OS handler |
| Reader: CBR/RAR and PDF pages (7-Zip and PdfCraft) | Implemented |
| Reader: prefetch and decode off the UI thread | Implemented |
| In-app video viewer (`ffmpeg-sidecar` + subprocess ffmpeg); timeline slider, ← back, switchable audio and soft subs (SRT/VTT/ASS plain text); music in audio bar | Partial | No styled ASS or burn-in; CLI `open` for video still VLC/mpv |
| Open with player (CLI/MCP): resume, VLC/mpv/OS discovery, continue row | Implemented |
| Video/audio/photo/ebook posters: Plex bundles, Calibre `cover.jpg`, sidecars, preview thumbs, ffmpeg frames; photos use their own image | Implemented | `poster.sweep` / dashboard **Sweep all**; sources tracked in `poster.stats` |
| Metadata enrichment: Plex, Jellyfin, Calibre, Immich into inspector fields | Implemented | See [PLEX.md](PLEX.md), [JELLYFIN.md](JELLYFIN.md), [CALIBRE.md](CALIBRE.md), [IMMICH.md](IMMICH.md), [AUDIBLE.md](AUDIBLE.md) (sidecar contract; no DRM tools); inspector shows harvest timestamps, stale badge (>30d), per-source re-harvest; dashboard shows `harvest_runs` |
| Metadata enrichment: MusicBrainz CD lookup for classical tracks | Implemented | `cd-identify` per track (one request per second, fleet user agent); releases come back as CD candidates, the pick is stored as `musicbrainz` enrichment and shown in the inspector |
| Browse: cards vs list, sort, filter, enrichment filters (year/series/tags), export TSV | Implemented | Preferences in settings; enrichment filter bar appears in enriched libraries |
| Linked libav / libmpv, styled ASS layout / burn-in, in-viewer transcoding, streaming server | Not built | Video decode stays subprocess ffmpeg; soft plain-text subs only |
| Ctrl + wheel zoom; eleven skins, Baroque Velvet trade dress by default | Implemented |
| Per-kind accent colours, card shadows, procedural backdrops | Implemented |
| CLI with `--json` | Implemented |
| MCP stdio server with tool calls, skill resources, and a redacted LLM surface | Implemented |
| OPDS server, static site export | Planned (Tier 2/3) |
| Release exes, installer and portable zip on GitHub | Implemented |
| Interface languages: English and German in the picker; fr, es, ja, ko, zh catalogs exist but are not offered yet | Partial |
| .mcpb bundle | Planned (release tier) |