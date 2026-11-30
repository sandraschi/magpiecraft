---
created: 2026-11-30T11:51:00+01:00
agent: musespark
status: done
tags: [magpiecraft, rust, audio-formats]
pinned_head: ae8624e
pinned_dirty: 0
supersedes: HANDOVER_2026-11-30_0311_musespark_in-app-audio.md
---

## What's happening right now

In-app audio now covers m4a and wma on top of mp3/flac/ogg/wav/aiff. Symphonia decodes the Apple formats in-process; WMA goes through ffmpeg into memory because no linkable Rust decoder exists.

## Last concrete action

Commits on main, all green (fmt, clippy `-D warnings`, 238 workspace tests, smoke): `dd58d4d` symphonia features, ffmpeg wav fallback helper, volume setting; `ae8624e` player rework plus now-playing bar wiring; `bcf52bd`+lockfiles along the way. Live proof on Goliath with a throwaway device test (deleted afterwards): a real m4a decoded via symphonia with known duration, a real wma transcoded and decoded, both played with advancing position and working seek. ATTRIBUTION.md records the MPL-2.0 file-level copyleft for the symphonia crates.

## Next step

One thing: Sandra plays an m4a and a wma from the app to confirm sound (headless runs cannot click play).

## Blockers

None. The earlier empty-VLC complaint is resolved for audio; video still hands off to VLC/mpv/OS by decision D8.

## Open items from earlier handovers

- HANDOVER_2026-11-24_1440_opencode_in-progress.md: Tier 2 exit review by an uninvolved agent. Still open, still not this thread.
- The bare HANDOVER.md stays legacy and untouched (v2.0 rule 7).

## Context the next agent needs

- rodio 0.23 API (DeviceSinkBuilder/Player), not the old OutputStream/Sink one. Decoder feature flags are per-codec; `symphonia-opus` does not exist, so .opus honestly reports unsupported (zero such files in the catalogue).
- WMA never touches the library: ffmpeg writes to the app cache (`wma-play.wav`), bytes are read into memory, the file is deleted, then a memory Cursor decodes. A crash can orphan one cache file; it is overwritten next time.
- Duration comes from a header probe; files that hide it still play with position-only display. Non-seekable decodes degrade the same way.
