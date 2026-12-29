---
created: 2026-12-29T14:12:00+01:00
agent: agy
status: done
tags: [magpiecraft, rust, beta-readiness, plex, hygiene, stats, handover]
pinned_head: 037fa17
pinned_dirty: 0
supersedes: HANDOVER_2026-12-17_0150_grok_refresh.md
---

## What's happening right now

All three requested tracks are implemented, tested, and committed on `main` (`6f6a423`, `7bd969d`, `037fa17` + `Cargo.lock`). Workspace gates are green: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, and `cargo test --workspace` (**334 passed, 0 failed**).

## Last concrete actions

1. **Track 1 - Beta-readiness M1-M6 + Onboarding UI (`6f6a423`, 9 files)**:
   - **M1**: Scrubbed remaining personal sample names/paths in `docs/TOOLS.md`, `docs/BENCHMARKS.md`, and `docs/ARCHITECTURE.md` (git history rewrite intentionally not done without Sandra's explicit go).
   - **M2**: Added `decode_subtitle_bytes` (UTF-8 with Windows-1252 / CP1252 fallback) in `crates/magpiecraft-core/src/subs.rs` so older Western-European `.srt` files decode cleanly instead of reporting 0 cues or failing.
   - **M3**: Added `extract_paren_year` in `crates/magpiecraft-core/src/organise.rs` so comic/manga rename presets preserve parenthesised `(YYYY)` years.
   - **M4**: Added `"operations": plan.ops.len()` to `plan_quarantine` response so CLI prints the real operation count instead of `"0 operations planned"`.
   - **M5**: Calmed `README.md` legal paragraph, removed duplicate rows in `docs/FEATURE_MATRIX.md`, and documented the AVIF indexed-only decision (no C `dav1d` toolchain dependency).
   - **M6**: Checked known MCP tool names before requiring `operation` in `crates/magpiecraft-mcp/src/tool.rs` so unknown tools return `unknown tool: <name>`.
   - **First-run UI**: Placed **Add library...** and **Scan drives** buttons directly in the top welcome card of `crates/magpiecraft-app/src/onboard.rs`.

2. **Track 2 - Plex Media Server source adapter (`7bd969d`, 7 files)**:
   - Wired `magpie-adapters::PlexLibrary` into `magpiecraft-core::plex_source` over a read-only curl JSON transport (`MAGPIECRAFT_PLEX_URL`, optional `MAGPIECRAFT_PLEX_TOKEN`/`PLEX_TOKEN`).
   - Exposed `Command::PlexSource` (`plex.source`) across CLI (`magpiecraft-mcp plex-source sections|items|recent|search`) and MCP (`media_catalog` operation `plex_source`).
   - Added offline unit tests via `MapTransport`.

3. **Track 3 - M3/M4 hygiene & stats polish (`037fa17`, 5 files)**:
   - Added `Catalog::export_library_problems_tsv` (`manifests/library-problems-<stamp>.tsv`) and **Export TSV** + **Open folder** (`explorer.exe /select,<path>`) actions in the Library Hygiene card (`crates/magpiecraft-app/src/app.rs`).
   - Added `Store::all_enrichment_payloads`, `enrichment_breakdowns`, and `by_decade` / `by_language` fields on `StatsView` with unit tests.

## Measured gates

- `cargo fmt --all --check`: clean
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean
- `cargo test --workspace`: **334 passed**, 0 failed
- MCP stdio probe (`initialize`, `tools/list`, `media_catalog status`, unknown tool `does_not_exist`): clean JSON-RPC

## Next step

- Remaining M4/M5 items when prioritized: native Rust local subtitle generation (`whisper-rs` / `speechcraft`), native Windows SMART without `smartctl`, metadata identify flows (GCD/MangaBaka), confirm-gated NFO export, OPDS decision, physical shelf catalogue.
- Optional: Sandra's decision on whether to rewrite git history for old M1 docs commits or leave history as is.

## Blockers

None. Claims released in DevCraft and Stigmergy.
