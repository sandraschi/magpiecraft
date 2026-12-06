---
name: magpiecraft-audio
description: Music and audiobooks: in-app audio bar, track order, conversion.
---

# Audio in MagpieCraft

Audio items are tracks and audiobooks. The **desktop app** plays them in the
bottom **audio bar** (rodio): play/pause, seek, volume, scrobble, and an optional
built-in visualizer. Positions are stored in `catalogue.db` and resume on the next play.

CLI/MCP `open` does **not** launch VLC or mpv for audio; use the app or
`progress.set` for automation.

## Order and identity

- Track order follows natural sort inside album folders; leading zeros are
  not required.
- `media_health` operation `inspect` reports codec, duration and bitrate via
  ffprobe for one file.
- `media_search` operation `search` matches artist, album and title words;
  every word must match.
- Covers: `media_posters` operation `import` fetches artist and album art
  (Plex, sidecar `folder.jpg`, ffmpeg frame); `sweep` fills gaps.

## Conversion

- `media_transform` operation `presets` names the same ffmpeg recipes as
  video; loudness normalisation (`loudnorm`) fits compilations.
- `convert_plan` plus `media_curate` apply: plan first, confirm second, undo
  deletes the output. The source track is never rewritten.

## Safety

Ripping an audio CD you own is allowed. Decrypting a protected disc is not,
and no tool here does it. Anything that would need circumvention reports
`not_implemented` with a reason.