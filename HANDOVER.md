# MagpieCraft handover

Updated: 2026-12-06. Repo: `magpiecraft` on `main` at 0.12.0 (WIP shipped; tag may lag).

## What this is

Pure-Rust inventory + reader shell for media you already own. One command bus, three surfaces: egui app, CLI, MCP stdio. MagpieCraft **never** downloads from trackers, **never** circumvents DRM, and **never** writes into Plex, Jellyfin, or Calibre (harvest and poster sweep only touch MagpieCraft cache and `catalogue.db`).

## Last concrete work

- 0.12: dashboard pillars, enrichment harvest (Plex / Jellyfin / Calibre), poster stats/sweep, browse list/export, shader-first visualizer handoff via butterchurn-mcp, CLI/MCP parity for new commands.
- butterchurn-mcp: four new GLSL scenes; shader engine accepts MagpieCraft loopback audio URL.
- 2026-12-10 (Tier 5 chunk 22, lifeboat side): `backup.lifeboat321` command (plan-only 3-2-1 via LifeboatCraft MCP contract), CLI + MCP + 4 unit tests. No execution path by design; musespark's M3 work untouched.

## Next step (immediate)

1. Tag **v0.12.0** release exes when ready; refresh `mcp-central-docs/projects/magpiecraft` snapshot.
2. Start **M1** below (chat read-only tools for enrichment queries were the first glue item in this pass).
3. **Immich** harvest design before coding (read-only API, path match like Jellyfin).

## Deliberately not done

- **Libation, OpenAudible, or any DRM-removal automation** (legal/product boundary; see AGENTS.md).
- **Audible harvest** until a read-only on-disk contract exists (no account API, no decryption).
- In-app MilkDrop / wgpu visualizer (browser + butterchurn-mcp only).
- Local Whisper subtitle generation (Tier 3 remainder).
- OPDS listener (still undecided; would be the only open port).

## Milestone checklist

Use these as release themes; check boxes in CHANGELOG when a milestone ships.

### M0 — Ship 0.12 (maintenance)

- [ ] Git tag `v0.12.0` and GitHub release assets (`magpiecraft`, `magpiecraft-mcp` exes)
- [ ] `mcp-central-docs/projects/magpiecraft/README.md` snapshot refreshed from repo
- [x] Root `HANDOVER.md` (this file)
- [x] README matrix: drive health → **Partial** (smartctl + snapshots), not "Planned"

### M1 — Agent glue (0.12.1)

- [x] In-app chat: read-only tools for `browse.pillar`, `item.enrichment`, `poster.stats`, `harvest.status`, `library.problems`
- [x] Dashboard agent card: quick actions into chat with seeded prompts
- [x] Chat preprompt lists tools from `tool_specs()` (includes catalog_poster_stats, catalog_harvest_status, etc.)
- [ ] `docs/TOOLS.md` single table for new MCP operations (if drift)

### M2 — Enrichment studio (0.13)

- [ ] **Immich** read-only harvest (photos path/album match → `item_enrichment`)
- [ ] **Audible**: document supported inputs (e.g. sidecar JSON you exported yourself); no Libation
- [ ] Inspector: harvest timestamp, stale badge, per-source re-harvest button
- [ ] `harvest_runs` visible on dashboard (last run, errors, row counts)
- [ ] Browse filters from enrichment (year, series, Calibre tags) where present

### M3 — Polish (0.14)

- [ ] Visualizer scene picker in Settings (gallery ids, not free text only)
- [ ] Optional in-window viz spike (`tidewarp` or `lactea` → egui texture); keep browser path
- [ ] Library problems: bulk export + open-in-Explorer helpers
- [ ] AVIF decode decision for covers/reader

### M4 — Tier 3 remainder

- [ ] Local subtitle generation (Rust engine: whisper-rs / speechcraft); plan/apply/undo like subs today
- [ ] Windows SMART without smartctl-only gap (README still lists as gap)
- [ ] Statistics: decades, languages, collection gaps

### M5 — Strategic (Tier 2/4/5)

- [ ] Identify flows (GCD / MangaBaka / rate-limited APIs)
- [ ] NFO / Jellyfin layout **export** (confirm-gated; outside libraries only)
- [ ] OPDS: decide ship vs defer with written rationale
- [ ] Federated sources / knowledge graph (`magpiecraft-sources`, `magpiecraft-meta`)
- [ ] Physical shelf catalogue (Tier 5)

## Verify before you claim done

```powershell
Set-Location D:\Dev\repos\magpiecraft
cargo test --workspace
$paths = @('src')
if (Test-Path 'tests') { $paths += 'tests' }
uv run ruff check @paths
uv run ruff format --check @paths
```

## DRM / Audible / Libation (for agents)

**Yes — Libation is prohibited because it removes DRM** (Audible/AAX and similar). The fleet rule is broader: no integrating, launching, or automating Libation, OpenAudible, or any DRM-removal tool. Audio-CD rip (Tier 5) is a separate, explicitly allowed case. MagpieCraft may inventory **already-decrypted** files the user placed on disk; it will not run decryption pipelines. **Audible** dashboard button stays `not_configured` until a read-only, non-circumvention source is defined (metadata sidecars, not Libation).