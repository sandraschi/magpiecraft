# MagpieCraft build log

Launch-and-capture proof for shipped executables (Class C release standard).

## v0.12.0 (2026-12-06)

**Tree:** commit `579d7cb` on `main` plus release-notes commit; schema 7 enrichment harvest; dashboard trade dress;
photo slideshow/zoom/fullscreen; Statistics library menu and hygiene filters; Last.fm scrobble settings.

**Gates:** `cargo test --workspace` green; `cargo build --release -p magpiecraft-app -p magpiecraft-mcp`;
`magpiecraft.exe --smoke` exit 0.

**Binaries:** `magpiecraft-0.12.0.exe`, `magpiecraft-mcp-0.12.0.exe` on GitHub release `v0.12.0`.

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