# MagpieCraft build log

Launch-and-capture proof for shipped executables (Class C release standard).

## v0.13.1 (2026-12-10)

**Tree:** commit `9e2d912` on `main`. Classical filename analysis (opus/KV/BWV/D. and
ensemble abbreviations, movement, conductor, soloist, shown in track subtitles and the
inspector; `parse-classical` command and MCP op); per-track MusicBrainz CD lookup
(`cd-identify`, max 1 req/s, stored as `musicbrainz` enrichment); tree leaf "-" bullet
removed; long tree labels truncate with an ellipsis; docs sync (TOOLS, FEATURE_MATRIX,
ATTRIBUTION, PRD note).

**Gates:** `cargo fmt --all --check` clean; `cargo clippy --workspace --all-targets
--all-features -- -D warnings` clean; `cargo test --workspace` green (322+ passed,
0 failed); release script smoke (CLI `--smoke`, MCP initialize) exit 0.

**Binaries:** `magpiecraft.exe`, `magpiecraft-mcp.exe`,
`magpiecraft-0.13.1-setup.exe`, portable zip on GitHub release `v0.13.1`.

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