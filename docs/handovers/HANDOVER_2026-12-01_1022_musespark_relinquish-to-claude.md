---
created: 2026-12-01T10:22:00+01:00
agent: musespark
status: done
tags: [magpiecraft, rust, relinquish]
pinned_head: 67f2300
pinned_dirty: 0
supersedes: HANDOVER_2026-11-30_1151_musespark_audio-formats.md
---

## What's happening right now

I am handing magpiecraft back. The tree is clean on main, everything green, claim released with this handover. Claude takes it from here with fresh Opus budget for December.

## Last concrete action

Four work blocks, all committed and pushed, all gates green at each step (fmt, clippy `-D warnings`, 235 then 238 workspace tests, `--smoke`, MCP stdio probes, live CLI runs, real-window screenshots):
- Shell repair: right rail persists and shows on narrow windows, LLM card first in Settings, real browse/tree errors with offline badges, cancellable scan with progress and 15 s tool timeouts.
- Sidebar: paged/filterable/sortable tree nodes with leaf items; whole cards are the click target (single click selects into the Inspector rail, double click opens).
- Onboarding: Getting started page (auto-shows on empty libraries) with disks, media-app inventory (Plex, Jellyfin, Calibre, Immich, Komga, Kavita), harvest readiness, libraries; `onboard` CLI verb and `media_onboard` MCP tool.
- Video posters: Plex bundle art by exact path (series fallback), sidecars, preview thumbs, ffmpeg frames, all into the cover cache; lazy card loading with a Plex-walk fast path; photo content thumbnails; artist art for audio.
- In-app audio: rodio 0.23 (permissive decoders + symphonia aac/isomp4/alac, no symphonia-opus) with a now-playing bar (play/pause, stop, seek, volume persisted). WMA goes through ffmpeg into memory. Proven on-device with a throwaway test (deleted afterwards).

## Next step

One thing for whoever is next, in this order: Sandra clicks a track and an m4a and a wma to confirm sound and the bar, since no agent here can hear anything.

## Blockers

None. No interim release was cut: Sandra redirected to relinquish before it. Note the release standard assumes Tauri/webapp repos (.mcpb + NSIS); magpiecraft is native egui plus MCP stdio with no such scaffolding, so a release needs a scoping decision first, not just a build.

## Open items from earlier handovers

- HANDOVER_2026-11-24_1440_opencode_in-progress.md: Tier 2 exit review by an uninvolved agent. Still open after all this work.
- The bare HANDOVER.md stays legacy and untouched (v2.0 rule 7). My one append to it predates v2.0 and stays as is.
- Possible follow-ups, none started: composer-specific art for classical (needs a Plex composer lookup that does not exist here), .opus support (zero such files in the catalogue), poster sweep for the remaining video libraries (Anime done at 29k, Photos partial).

## Context the next agent needs

- Build: `pwsh -File start.ps1` (rebuilds when sources are newer), `cargo test --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo fmt --all --check`, MCP probe via `magpiecraft-mcp mcp` (initialize, tools/list, one tools/call), screenshots via `scripts/capture-window.ps1` (DPI-aware, PrintWindow).
- Plex matching depends on the drive-letter canon (`E:` -> `E:\` in `plex::canon`): catalogue roots lack the slash, Plex rows have it.
- Plex preview blobs are gzipped index/hash sets, not images: only gunzipped JPEGs are used, the rest is skipped with a reason.
- The item-count jump to 142,232 with flat pages is Sandra's own daytime scanning after adding drives E and F (2026-11-28), not an engine bug: poster/audio code writes zero catalogue rows.
- Claim file `operations/session-log/craft-claim-musespark-2026-11-27-magpiecraft.md` is deleted with this handover. No agent branches exist; everything is on main.
