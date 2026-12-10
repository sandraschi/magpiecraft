---
created: 2026-12-10T06:15:00+01:00
agent: musespark
status: done
tags: [magpiecraft, rust, classical-metadata]
pinned_head: 61e5035
pinned_dirty: 0
supersedes: HANDOVER_2026-12-10_0545_musespark_classical-parse.md
---

## What's happening right now

Sandra's orchestra abbreviations now expand in the classical breakdown (commit `61e5035`, 2 files). `BePh` shows as Berlin Philharmonic, `AcSMF` as Academy of St Martin in the Fields, and 24 more ensembles resolve the same way. The raw credit is always kept verbatim next to the expansion.

## Last concrete action

Commit `61e5035`:
- `classical.rs`: `ORCHESTRAS` lookup table plus `find_orchestras()`, scanning the trailing performer credits for standalone abbreviation tokens. New `ClassicalInfo.orchestras` field (serde default, so old payloads still read). 4 new tests (18 classical tests total): BePh/AcSMF/EngConc/QuaIta/ViePh/WiePh/WPh expansions, raw credit preserved, pop credits (`SalaAM ReMi LP Mix`) matching nothing.
- `app.rs`: inspector shows one `Orchestra` row per expansion, after the Performer row.
- Table contents, all surveyed from the 7,210 real performer credits in libraries 27/28/29/37: AcSMF, BePh, BostSO/BostonSO, CamAc (Camerata Academica), ChSO/ChiSym, ConcgebO, EngChaO, EngConc, EnsOrganum, Hesperion XX, LCRdC (La Capella Reial de Catalunya), LonPhil/LonPhO, LonSinf, LSO, NewPhilO, NYPh, PhilO (Philharmonia Orchestra), QuaIta (Quartetto Italiano), RuNaO, ViePh/WiePh/WPh (Vienna Philharmonic).

Gates: fmt clean, clippy `-D warnings` clean (one `unused_mut` fixed), 104 core + 37 app + 13 mcp tests green, no flakes this run. Live proof: the Kleiber Symphony #5 item returns `"orchestras": ["Vienna Philharmonic"]` from its `WiePh 75` credit.

## Next step

One thing: rebuild the release app so the Orchestra rows appear in the inspector Sandra uses.

## Blockers

- `mcp-central-docs` still claimed by muse, so the session-log entry and handover mirror could not be written there. Due whenever the claim clears.
- Deliberately unmapped, need Sandra's word: `SOBR` (16x, Kubelik: Bavarian Radio Symphony?), `StPSO` (14x), `ONatRTF` (9x, French radio orchestra?), and the bare `Gilbert 73` credit (94x: a person, not an ensemble, so no table entry by design).

## Open items from earlier handovers

- Tier 2 exit review by an uninvolved agent (carried since 2026-11-24).
- M3 list otherwise stands: problems bulk export plus open-in-Explorer is next after this.
- The bare HANDOVER.md stays legacy and untouched (v2.0 rule 7).
