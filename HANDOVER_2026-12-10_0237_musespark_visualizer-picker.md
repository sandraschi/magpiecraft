---
created: 2026-12-10T02:37:00+01:00
agent: musespark
status: done
tags: [magpiecraft, rust, visualizer-picker]
pinned_head: 314ff27
pinned_dirty: 0
supersedes: HANDOVER_2026-12-07_1800_agy_m2-enrichment-studio.md
---

## What's happening right now

M3 polish item 1 is done: Settings shows a visualizer scene gallery picker instead of the free-text scene id, listing the exact 8 shaders that ship. The hardcoded scene list in the help text is gone with it.

## Last concrete action

Commit `314ff27` (3 files): `viz_stream::builtin_scenes()` exposes the single `(id, display name, shader)` source of truth both the browser gallery and the picker read; Settings renders a horizontal-wrapped selectable gallery with tooltips and a live "Keys 1-N" hint derived from the list length; new test pins non-empty, unique ids, default present, identity normalization and whitespace trimming. Measured: `cargo fmt --check` clean, `cargo clippy --workspace --all-targets --all-features -- -D warnings` clean, 293 passed / 0 failed (was 292, +1), release build green, PrintWindow capture of the Settings page on the release binary.

## Next step

One thing: M3 item 2, library problems bulk export plus open-in-Explorer helpers.

## Blockers

None. Immich answers on :2283 (pong, v3.3.5), so the carried live-Immich check is unblocked whenever someone wants it.

## Open items from earlier handovers

- Tier 2 exit review by an uninvolved agent (carried since 2026-11-24). Still open, still not this thread.
- agy's M3 list stands otherwise unchanged: problems bulk export + open-in-Explorer, AVIF decode decision, optional in-window visualizer spike.
- The bare HANDOVER.md stays legacy and untouched (v2.0 rule 7).

## Context the next agent needs

- A pre-existing test flake was found and documented, not caused by this change: `onboard_inventory_lists_seven_apps_and_volumes` failed once across two full-workspace runs (`ok:true` but no `volumes` array), then passed solo and in every rerun. No code path constructs that shape; treated as a transient environment flake under parallel load. If it ever reproduces deterministically, suspect shared process state in the test binary, not the probe code.
- Only my own .bak safety copies were removed after commit. The Dec 6-7 .bak files from other sessions were left alone.
- Claim for this hiatus stint: operations/session-log/craft-claim-musespark-2026-12-10-magpiecraft.md (agy's claim file untouched).
