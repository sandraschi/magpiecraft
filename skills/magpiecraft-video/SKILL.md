---
name: magpiecraft-video
description: Films and series: in-app viewer, subtitles, technical identity.
---

# Video in MagpieCraft

The **desktop app** plays video in the built-in viewer (ffmpeg-sidecar decode,
textures in egui). Keyboard: Space play/pause, arrows seek, Esc exit, F11
fullscreen. Audio and embedded subtitle tracks use ffprobe; sidecar `.srt`/`.vtt`
are listed when present. Resume seconds live in `catalogue.db`.

CLI/MCP `open` does **not** hand films to VLC or mpv; use the app or
`progress.set` for automation.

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

All subtitle work goes through `media_transform` and only ever writes new
sidecar files:

- `subs`: list sidecars and embedded tracks for one item.
- `subs_shift`: move every cue by seconds (negative advances).
- `subs_convert`: SRT to WebVTT or back (`to: srt` or `vtt`).
- `subs_extract`: pull an embedded track out with ffmpeg (`stream` index,
  0 is the first).
- `subs_generate`: transcribe speech to SRT on this machine with whisperx or
  whisper (`model`, `lang`); takes minutes, needs the binary on PATH, never
  any cloud service.

## Conversion

`media_transform` operation `presets` lists the named ffmpeg recipes
(remux-mkv, mp4-compat, loudnorm, strip-metadata) and whether ffmpeg exists.
`convert_plan` builds the plan for one item; `media_curate` applies it, and
undo deletes the output. Sources are never edited.