---
created: 2026-11-29T16:57:00+01:00
agent: musespark
status: done
tags: [magpiecraft, rust, poster-music-photo-click]
pinned_head: 525f2b6
pinned_dirty: 0
supersedes: HANDOVER_2026-11-29_0045_musespark_poster-verify.md
---

## What's happening right now

Video posters grew into music and photos, and cards are clickable everywhere: the whole card (art plus title) single-clicks into the inspector rail and double-clicks opens. Verified with screenshots of a video grid and a photo grid.

## Last concrete action

Commits on main, all gates green (fmt, clippy, 235 tests, smoke, CLI + MCP probes): `25ed0ee` music/photo sources plus whole-card click targets and rail auto-open, `db1371d` worker fast-path fix with both screenshots, `525f2b6` fast local-only import. Live proof: audio poster from Plex (535 KB), photo thumbnails from file content, sweep of Photos clean, video sweep 29,069 imported earlier.

## Next step

One thing: nothing outstanding from this thread. If Sandra wants classical to prefer composer portraits over album art, that needs a Plex composer-entity lookup which does not exist yet.

## Blockers

None. Note the user's last message was cut off mid-sentence ("double click shou"); double-click opens was kept from the existing design. If they meant something else, it is still open.

## Open items from earlier handovers

- HANDOVER_2026-11-24_1440_opencode_in-progress.md: Tier 2 exit review by an uninvolved agent. Still open, still not this thread.
- The bare HANDOVER.md stays legacy and untouched (v2.0 rule 7).

## Context the next agent needs

- Sweep covers video, audio and photo items now (`media_kind` in video/audio/photo); comics, ebooks and the rest still use page covers. Default sweep limit is 200, 0 means all.
- Photo posters render straight from the file (100 MiB cap, no slurp of big files); artist art for pop/jazz comes from the normal Plex parent chain. For classical the chain yields album/artist art, because Plex exposes no separate composer poster entity here.
- Single click anywhere on a card selects and opens the right rail on the Inspector tab (session-only, not persisted); double click opens (read/launch/folder). Title-only click targets are gone: cover and folder art are `Sense::click` responses OR-combined with the title response.
- PlexIndex walks are lazy: the worker serves cache, content and sidecars without ever opening the Plex database; only a real miss builds the index.
