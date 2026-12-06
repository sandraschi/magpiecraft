---
created: 2026-12-06T23:16:00+01:00
agent: claude
model: claude-opus-5-5
status: done-unverified-live
tags: [magpiecraft, rust, immich, harvest, handover]
pinned_head: 6e69374
supersedes: HANDOVER_2026-12-06_2247_cursor_playback-viewer-docs.md
---

## What's happening right now

Read-only Immich harvest is implemented, tested with fixtures and pushed (`0ad3901`, docs `6e69374`). Not yet run against a live Immich: on Goliath port 2283 listens but `/api/server/ping` timed out and `docker ps` hung (Docker looked stuck), and no Immich API key is set.

## Last concrete actions (this session, all on origin/main)

| Commit | Summary |
|--------|---------|
| `8363879` | Stale video test (expected mpv reason) fixed; `main` was red under `cargo test --workspace` |
| `d44eb0a`..`8067c59` | rustfmt pass, 4 commits (fmt check was failing) |
| `0681fd8` | Ebook open test no longer spawns `cmd /C start` on a deleted temp PDF (the recurring "Byte 1976.pdf not found" popup on every test run) |
| `54367ee` + tag `v0.12.1` | Release: plain exes on GitHub |
| `8bb39c2` | `run_timeout` drains pipes on threads (large curl/7-Zip output used to stall until timeout) |
| `4fe90e1` | clippy `-D warnings` clean for tools, store, core |
| `0ad3901` | Immich harvest (`magpiecraft-tools::immich`, `Catalog::harvest_immich_from`) |
| `6e69374` | Docs: IMMICH.md rewritten; `harvest <source>` is positional (docs said `--source`) |

## Next step

Live check once Immich answers:
1. Create an Immich API key with only `asset.read`, `album.read`, `person.read`.
2. Set `MAGPIECRAFT_IMMICH_API_KEY`, `MAGPIECRAFT_IMMICH_PATH_MAP` (`/container/prefix=D:\local\prefix`), maybe `MAGPIECRAFT_IMMICH_URL`.
3. `magpiecraft-mcp harvest immich --json`; check matched vs missed, then the Inspector rows (Taken, Location, Camera, People, Albums).
4. If Immich returns a different search response shape on its version, adjust `assets_items` in `immich.rs`.

## Blockers

Immich on Goliath not answering (Docker). Not a code blocker.

## Open items

- `cargo clippy --workspace -D warnings` still fails with 29 pre-existing errors, all in `magpiecraft-app` (Cursor/earlier code), incl. `if has identical blocks` at app.rs ~5473 worth a real look, and a large enum variant in `epub_view.rs`. `just ci` stays red until those are fixed.
- Unused deps warned: `magpiecraft-meta` (core), `thiserror`, `serde_json`.
- Manual UI smoke from the cursor handover still open (subs tag stripping, timeline, `<` back, wheel direction).
- M2 remainder: Audible sidecar contract, inspector stale badge / per-source re-harvest, harvest_runs on dashboard, browse filters from enrichment.
- Untracked legacy root `HANDOVER.md` left untouched (its M0 "tag v0.12.0" box is stale: v0.12.0 and v0.12.1 are released).

## Context the next agent needs

- Immich listing uses `POST /api/search/metadata` (a query; no GET listing has `originalPath`). Everything else is GET. Never add write calls.
- Matching order: mapped path, raw path, unique (file name, size). Ambiguous name+size is never guessed.
- `EnrichmentPayload` is `#[serde(default)]` so new fields do not break old rows.
- Commit gate: max 10 files per commit; `*.bak` is gitignored (fileops leaves `name_TIMESTAMP.rs.bak` sidecars).
