---
created: 2026-11-30T03:11:00+01:00
agent: musespark
status: ready-for-review
tags: [magpiecraft, rust, in-app-audio]
pinned_head: bcf52bd
pinned_dirty: 0
supersedes: HANDOVER_2026-11-29_1657_musespark_poster-music-photo-click.md
---

## What's happening right now

Clicking a music track no longer opens an empty VLC window. Audio plays in-app through rodio with a now-playing bar (play/pause, stop, seek, volume, close); video still hands off to VLC/mpv/OS.

## Last concrete action

Commits on main, all gates green (fmt, clippy `-D warnings`, 238 workspace tests, `--smoke`): `765e1d0` in-app playback plus bar, `bcf52bd` lockfile. Device proven on Goliath with a throwaway ignored test (decoded WAV, position advanced, seek ok, stop ok; file removed afterwards, nothing of it committed). Decoder set is permissive-only (minimp3, claxon, lewton, hound): mp3/flac/ogg/wav/aiff play, m4a/wma refuse with a reason instead of stalling.

## Next step

One thing: Sandra clicks a track and confirms sound plus the bar (play/pause, seek, volume persist). Headless verification cannot click.

## Blockers

None. Note the earlier message was cut off ("double click shou"); double-click opens was kept.

## Open items from earlier handovers

- HANDOVER_2026-11-24_1440_opencode_in-progress.md: Tier 2 exit review by an uninvolved agent. Still open, still not this thread.
- The bare HANDOVER.md stays legacy and untouched (v2.0 rule 7).

## Context the next agent needs

- rodio 0.23 API (DeviceSinkBuilder/MixerDeviceSink/Player), not the old OutputStream/Sink one. Decision: no symphonia, so no MPL-2.0 in the tree; the binary stays MIT/Apache-only. Re-adding symphonia-aac/isomp4 later would cover the 179 m4a files, at the cost of MPL file-level copyleft.
- `AudioPlayer` owns the device handle; dropping it stops sound. Volume persists in Settings (`volume`, defaults to 1.0 for old files so nothing goes silent on upgrade).
- Single click selects into the rail inspector (session-only, not persisted); double click opens. Cards are fully clickable since the poster slice.
