---
created: 2026-12-07T18:00:00+01:00
agent: agy
status: done
tags: [magpiecraft, rust, enrichment, m2, handover]
pinned_head: 4ab13ae
pinned_dirty: 2
supersedes: HANDOVER_2026-12-06_2316_claude_immich-harvest.md
---

## What's happening right now

M2 (Enrichment Studio) remainder is implemented, tested, committed and pushed on `main` (`4ab13ae`). All workspace gates are green (fmt, clippy `-D warnings`, **292 passed / 0 failed**, `--smoke`, MCP stdio probe).

## Last concrete action

Commit `4ab13ae` (8 files):
- **Store & Core (`magpiecraft-store`, `magpiecraft-core::enrichment`)**:
  - Added `Store::enrichments_for_library(library_id)` and `Catalog::enrichment_summaries_for_library(library_id)` returning `ItemEnrichmentSummary` (year, series, lowercased tags from subjects/albums/people).
  - Added `Catalog::item_enrichment_sources(key)` and `is_enrichment_stale(harvested_at, now, 30)` (`DEFAULT_ENRICHMENT_STALE_DAYS = 30`).
- **Browse Enrichment Filters (`magpiecraft-app/src/library.rs`)**:
  - Added `Year`, `Series`, and `Tag / subject` filters to `BrowseState` (loaded once per library open, zero per-frame DB queries; filter bar appears when the library has enrichment rows or active filters).
  - Applied consistently across cards, list view, photo slideshow keys, and TSV export.
- **Dashboard `harvest_runs` & Inspector Stale/Re-harvest (`magpiecraft-app/src/app.rs`)**:
  - Dashboard Enrichment Studio card now renders each source's latest `harvest_runs` summary (timestamp, matched/stored/failed counts, ms, and error detail highlighted when present).
  - Inspector now renders an **Enrichment sources** section with harvest timestamps, `[STALE]` badge (>30 days), and per-source **Re-harvest** buttons; `poll_harvest` invalidates `inspect_key` on completion so the inspector refreshes immediately.
- **Audible Read-Only Sidecar Contract (`docs/AUDIBLE.md`, `docs/FEATURE_MATRIX.md`, `CHANGELOG.md`)**:
  - Documented the user-exported JSON sidecar schema (`<stem>.audible.json` / `audible-metadata.json`) and mapping onto `EnrichmentPayload`, preserving the zero-DRM / zero-Libation hard rule.

Measured gates:
- `cargo fmt --all --check`: clean
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean
- `cargo test --workspace`: **292 passed**, 0 failed (up from 287; +5 new tests)
- `magpiecraft-app --smoke`: `ok: true` (`0.12.1`)
- MCP stdio probe (`initialize`, `tools/list`, `tools/call`): verified

## Next step

M2 is complete (pending live Immich verification once Docker/Immich answers on Goliath). Next tiers in order:
1. **M3 Polish (0.14)**: Visualizer scene picker in Settings (gallery ids), library problems bulk export + open-in-Explorer helpers, AVIF decode decision, optional in-window visualizer spike.
2. **M4 Tier 3 remainder**: Native Rust local subtitle generation (`whisper-rs` / `speechcraft`), native Windows SMART without `smartctl`-only gap, statistics (decades, languages, collection gaps).
3. **M5 Strategic (Tier 2/4/5)**: Metadata identify flows (GCD / MangaBaka / rate-limited APIs), confirm-gated NFO export, OPDS decision, federated sources / knowledge graph (`magpiecraft-sources`, `magpiecraft-meta`), physical shelf catalogue.

## Blockers

None. Live Immich check remains blocked only on Docker/Immich answering on Goliath (carried from `HANDOVER_2026-12-06_2316_claude_immich-harvest.md`).

## Context the next agent needs

- Untracked legacy root `HANDOVER.md` and `vlc-help.txt` remain intentionally untouched (`pinned_dirty: 2`).
- Backup `.bak` files created during this session are gitignored (`*.bak`).
- Claim released in DevCraft and Stigmergy.
