# MagpieCraft build log

Launch-and-capture proof for shipped executables (Class C release standard).

## v0.12.0 (2026-12-05)

**Tree:** persisted `item_enrichment` / `harvest_runs` (schema 7); harvest Plex, Jellyfin (HTTP GET), Calibre;
dashboard trade-dress rework (media pillars, enrichment studio, agent banner); `SANDRASCHI_TRADE_DRESS.md`.

**Gates:** `cargo test --workspace` green.

## v0.11.0 (2026-12-05)

**Tree:** poster stats/sweep, Calibre covers and OPF, browse list/sort/export, Plex metadata in inspector.

**Gates:** `cargo test --workspace` green.

## v0.10.1 (2026-12-05)

**Tree:** dashboard drive health (snapshot, smartctl), library hygiene, sidebar batch folder counts.

**Gates:** `cargo test --workspace` green; `cargo build --release -p magpiecraft-app -p magpiecraft-mcp`;
`magpiecraft.exe --smoke` exit 0.

## v0.9.1 (2026-12-05)

**Tree:** left sidebar resize, truncated labels, parent-prefix scrub, async `browse_sidebar` loads.

**Gates:** `cargo test --workspace`, `cargo build --release -p magpiecraft-app -p magpiecraft-mcp`,
`magpiecraft.exe --smoke` exit 0.

## v0.9.0 (2026-12-05)

**Tree:** release commit on `main` after reader fit-width wheel/pan/zoom, Windows playback path
normalisation for VLC/mpv, and UI polish from the December session.

**Gates (local, same tree as `cargo build --release`):**

- `cargo fmt --all --check` - pass
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` - pass
- `cargo test --workspace` - pass (measured 247 tests across workspace binaries and integration tests)

**Binaries built:**

```powershell
cargo build --release -p magpiecraft-app -p magpiecraft-mcp
```

**Smoke:**

- `target\release\magpiecraft.exe --smoke` - exit 0, JSON `ok: true`
- `cargo test -p magpiecraft-mcp mcp::tests::handshake_then_tools_list_then_a_call` - pass (stdio MCP on the sidecar binary)

**Notes:** Unsigned Windows exes; SmartScreen step documented in INSTALL.md. No window capture this
build (headless smoke only); GUI verified manually during development on the same exes.