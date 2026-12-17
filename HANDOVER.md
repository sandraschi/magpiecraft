# MagpieCraft handover

Updated: 2026-12-17 01:50. Repo: `magpiecraft` on `main`. Version **0.13.1** (Cargo.toml). HEAD `fc55442` (2026-12-14): pin craft-biz to tag v0.3.0.

## What this is

Pure-Rust inventory and reader for media you already own. One command bus: egui app, CLI, MCP stdio. No downloads, no DRM circumvention, no writes into Plex, Jellyfin, Calibre, or Immich. Harvest and poster sweep touch MagpieCraft cache and `catalogue.db` only.

## Last concrete work (shipped on main)

- **0.13.0 / 0.13.1** released (notes in CHANGELOG, owner's manual EPUB/PDF on the v0.13.0 GitHub release).
- **M2 enrichment studio:** Immich read-only harvest (`docs/IMMICH.md`), Audible sidecar contract (`docs/AUDIBLE.md`, no Libation), dashboard `harvest_runs`, inspector stale badge and re-harvest, browse filters (year, series, tag).
- **M3 (partial):** Settings visualizer scene gallery (commit `314ff27`).
- **Classical audio:** filename analysis (opus, movement, conductor, soloist, orchestra abbreviations) and MusicBrainz per-track CD lookup.
- **i18n:** craft-i18n TSV catalogs, locale picker, German umlauts, system and CJK fonts (`b85de22`). HELP.md has the seven Help Center sections.
- **Backup glue:** `backup.lifeboat321` is plan-only (no execute path).

## Locales

English is the source catalog. de, es, fr, ja, ko, and zh each have a row for every English source string (case-sensitive), including Help Center and settings copy. Placeholders such as `{n}`, `{label}`, and `{max}` are kept.

## Next step

1. Remaining polish (old M3): in-window visualizer spike, library-problems bulk export, AVIF decode decision.
2. Tier 3 remainder: local subtitle generation (Rust engine), native Windows SMART beyond smartctl, collection-gap statistics.

## Deliberately not done

- Libation, OpenAudible, or any DRM-removal automation.
- Audible cloud login or decryption. Sidecar JSON you already exported is the only Audible path (`docs/AUDIBLE.md`).
- In-app wgpu visualizer (browser handoff to butterchurn-mcp remains).
- OPDS listener (still the only proposed open port; undecided).

## Milestone checklist

### M0 - 0.12 ship

Superseded. **0.13.0** and **0.13.1** are the current releases. Central project page was still the 2026-11-28 snapshot (0.9.0) until the 2026-12-17 refresh.

### M1 - Agent glue

- [x] Chat read-only tools: browse pillar, item enrichment, poster stats, harvest status, library problems
- [x] Dashboard agent shortcuts
- [ ] Confirm `docs/TOOLS.md` still matches MCP if it drifted after 0.13

### M2 - Enrichment studio (shipped in 0.13.0)

- [x] Immich read-only harvest
- [x] Audible sidecar contract (no Libation)
- [x] Inspector timestamp, stale badge, re-harvest
- [x] `harvest_runs` on the dashboard
- [x] Browse filters from enrichment

### M3 - Polish

- [x] Visualizer scene picker in Settings
- [ ] In-window viz spike (`tidewarp` or `lactea`); keep the browser path
- [ ] Library problems: bulk export and open-in-Explorer
- [ ] AVIF decode decision

### M4 - Tier 3 remainder

- [ ] Local subtitle generation (whisper-rs or speechcraft), plan/apply/undo
- [ ] Windows SMART without requiring smartctl
- [ ] Statistics: decades, languages, collection gaps

### M5 - Later

- [ ] Identify (GCD, MangaBaka, rate-limited APIs)
- [ ] NFO / Jellyfin layout export (confirm-gated, outside libraries)
- [ ] OPDS: ship or defer in writing
- [ ] Federated sources (`magpiecraft-sources`, `magpiecraft-meta`)
- [ ] Physical shelf catalogue

## Verify

```powershell
Set-Location D:\Dev\repos\magpiecraft
cargo test --workspace
```

## DRM

Libation is prohibited because it removes DRM (Audible/AAX and similar). Do not integrate, launch, or automate Libation, OpenAudible, or any DRM-removal tool. Audio-CD rip is a separate Tier 5 case. Catalogue files the user already stored in the clear. Audible metadata is sidecar-only.
