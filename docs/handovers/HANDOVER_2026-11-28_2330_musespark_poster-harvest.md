---
created: 2026-11-28T23:30:00+01:00
agent: musespark
status: ready-for-review
tags: [magpiecraft, rust, poster-harvest]
pinned_head: fe16c8b
pinned_dirty: 0
---

## What's happening right now

Video cards in MagpieCraft show real posters. Plex bundle art (exact file match, series fallback for episodes), sidecar images, Plex preview thumbs and ffmpeg frame grabs feed one import chain that lands JPEGs in the existing cover cache; the grid loads them lazily like page covers.

## Last concrete action

Seven commits on main, all green: `fca19c0` Plex lookup, `c2e0b9c` engine import/sweep ops with fixture test, `d44529c` ffmpeg grab plus drive-letter canon fix, `1121396` MCP `media_posters` tool plus CLI verbs, `8575676` lazy `PosterCache` cards, `2f7e4c5` lockfile, `fe16c8b` README/TOOLS docs. Gates: fmt, clippy `-D warnings`, 234 workspace tests, `--smoke` ok, human CLI and MCP stdio probes green. Live on Goliath: `poster-import` pulled a Plex series poster for an anime episode; `poster-sweep Anime --limit 2` imported 2.

## Next step

One thing: capture a window screenshot of a video library with posters to confirm the cards paint (scripts/capture-window.ps1, DPI-aware).

## Blockers

None.

## Open items from earlier handovers

- HANDOVER_2026-11-24_1440_opencode_in-progress.md (stale, 4 days): Tier 2 exit review by an uninvolved agent. Still open as far as this thread can tell; the tree has moved far past Tier 2 since.
- The bare HANDOVER.md is legacy (HANDOVER_STANDARD v2.0 rule 7). This thread appended one section to it on 2026-11-28 before reading v2.0; left untouched since. Migration is Sandra's or the sweep script's call, not this agent's.

## Context the next agent needs

- Plex matching depends on the drive-letter canon (`E:` -> `E:\`): catalogue roots lack the slash, Plex rows have it. `plex::canon` bridges that; do not "fix" the stored roots without a rescan plan.
- Plex blobs are gzipped index/hash sets, not images: the preview layer only accepts gunzipped JPEG magic and skips the rest with a reason. Verified by dumping blob 3 (67 KB of CSV hashes).
- Provenance is per poster: `import`/`sweep` return `source` (`plex`, `sidecar`, `preview`, `ffmpeg`, `cache`). Nothing ever writes into a library; only the cover cache gains files.
- ffmpeg frame grabs run in the poster worker, one at a time, up to 90 s each: a full sweep of a Plex-less video library is slow by design. `sweep --limit` exists for that.
