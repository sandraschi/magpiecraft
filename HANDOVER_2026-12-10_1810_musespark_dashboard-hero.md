---
created: 2026-12-10T18:10:00+01:00
agent: musespark
status: done
tags: [magpiecraft, rust, dashboard, ui]
pinned_head: 6737a4d
pinned_dirty: 0
supersedes: HANDOVER_2026-12-10_1550_musespark_classical-cd-release.md
---

## What's happening right now

Dashboard hero is responsive and taller, and a KPI card defect found during
screenshot verification is fixed. Commit `6737a4d` on `main`, pushed.

## Last concrete action

- `theme::dashboard_header` rewritten: below 760 px of available width the
  action buttons move into a wrapping second row under the title (proven at
  620 px: two button rows; at panel widths above 760 they stay right-aligned).
  New `hero_stacks_buttons` threshold helper with a unit test.
- Hero is taller (16/14 frame margins, 44 px logo mark, title 22 px) and
  carries two explainer lines (EN + DE i18n strings): what the app collects
  and the read-only/confirm-first promise. Hint line kept.
- Found by screenshot: every accented card painted its stripe over the first
  glyphs (`LIBRARIES` lost its L). Stripe now lives in the left card margin.
- `scripts/capture-window.ps1` gained `-Width` so narrow windows are
  capturable; `docs/screenshots/hero-wide.png` + `hero-narrow.png` prove both
  layouts against the real 147k-item catalogue.
- Gates: fmt clean, clippy `-D warnings` clean, 38 app tests green.

## Next step

One thing: ship this in the next release (0.13.2 or bundled with whatever
comes next) so Sandra's window actually shows it. No release was cut: this
block is UI-only on top of the shipped v0.13.1.

## Blockers

None. Debug screenshot instances were stopped; no stray processes left.

## Open items from earlier handovers

- Tier 2 exit review by an uninvolved agent (carried since 2026-11-24).
- M3 list: problems bulk export plus open-in-Explorer is next after UI.
- The bare HANDOVER.md stays legacy and untouched (v2.0 rule 7).
