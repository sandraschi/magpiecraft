---
name: magpiecraft-video
description: Films and series: in-app viewer, subtitles, technical identity.
---

# Video in MagpieCraft

The **desktop app** plays video in the built-in viewer (ffmpeg-sidecar decode,
textures in egui).

## In-app viewer

- **←** (top bar) or **Esc**: back to the library; resume seconds saved in
  `catalogue.db`.
- **Space**: play/pause. **←/→**: seek ±6 s. **F11**: fullscreen.
- **Timeline slider** on the transport bar (current / duration when ffprobe
  reports length).
- **Audio** combo: pick an embedded track (ffprobe list); second ffmpeg decode
  to PCM (rodio).
- **Subtitles** combo: Off, sidecars with the same stem (`.srt`, `.vtt`,
  `.ass`, `.ssa`), or embedded tracks (extracted to cache as SRT). Soft render
  at the bottom: plain text only; ASS override tags are stripped, not styled.

Requires **ffmpeg** on PATH or `MAGPIECRAFT_FFMPEG`; ffprobe strongly
recommended for duration, audio and embedded subtitle listing.

CLI/MCP `open` for video still targets VLC/mpv when used from automation; use
the app for in-app playback or `progress.set` for resume data.

## Identity and inspection

- `media_health` operation `inspect` runs ffprobe and reports container,
  codecs, resolution and duration. ffprobe missing means no identity, never a
  guess.
- `media_search` operation `search` finds titles; `media_catalog` operation
  `browse` walks season folders.
- `media_posters` operation `import` fetches the best available cover for one
  item (Plex bundle art, sidecar, preview thumb, ffmpeg frame); `sweep`
  fills gaps for video, audio, photo and ebook items missing a cached poster.
  External libraries are read-only; only the JPEG cache is written.

## Metadata (not posters)

- `media_onboard` operation `harvest` with `source: plex` or `jellyfin` copies
  title, year, summary and ratings into `item_enrichment` by file path match.
  Jellyfin needs a running server and usually `MAGPIECRAFT_JELLYFIN_API_KEY`.
- `harvest_status` lists stored row counts and last runs. The Inspector shows
  enrichment after harvest; it does not live-scrape Plex on every click.

## Subtitles

Catalogue and MCP work goes through `media_transform` and only ever writes new
sidecar files (never edits sources):

- `subs`: list sidecars and embedded tracks for one item.
- `subs_shift`: move every cue by seconds (negative advances); SRT/VTT only.
- `subs_convert`: SRT to WebVTT or back (`to: srt` or `vtt`).
- `subs_extract`: pull an embedded track out with ffmpeg (`stream` index,
  0 is the first).
- `subs_generate`: transcribe speech to SRT on this machine with whisperx or
  whisper (`model`, `lang`); takes minutes, needs the binary on PATH, never
  any cloud service.

Playback uses parsed cues in the app; ASS shift/convert in the catalogue still
needs ffmpeg first.

## Conversion

`media_transform` operation `presets` lists the named ffmpeg recipes
(remux-mkv, mp4-compat, loudnorm, strip-metadata) and whether ffmpeg exists.
`convert_plan` builds the plan for one item; `media_curate` applies it, and
undo deletes the output. Sources are never edited.