---
created: 2026-12-10T05:45:00+01:00
agent: musespark
status: done
tags: [magpiecraft, rust, classical-metadata]
pinned_head: 53599ce
pinned_dirty: 0
supersedes: HANDOVER_2026-12-10_0237_musespark_visualizer-picker.md
---

## What's happening right now

Classical filename analysis is done and pushed (commit `53599ce`, 9 files). Audio items now carry a structured classical breakdown parsed purely from the file name plus parent chain: composer, work, catalogue number (op/KV/BWV/D./Hob/WoO/RV/HWV/TWV/KK/Anh), movement number and tempo, performer, track number and four-digit year. No schema migration, no rescan: parsing happens at display time in `item_view`, so all 142k tracks get it instantly.

## Last concrete action

Commit `53599ce` (9 files, within the 10-file limit):
- New `crates/magpiecraft-core/src/classical.rs`: pure `parse_classical_filename(name, parent)` plus `ClassicalInfo::short_display()` (`op 55 - 1 Allegro con brio`), 14 golden tests built from Sandra's real file names (Eroica, KV 191, K540, BWV 772-786, D 795, op 119/120, op 48 lieder, Var 22, roman-numeral `I. Lento`, performer-credit edge cases, CD2-is-not-D.2 guard).
- `ItemView.classical` (serde default, audio only, `None` when nothing found: never invents).
- `Command::ParseClassical` (`parse.classical`): CLI `parse-classical <name> --parent ...` and MCP `media_search` operation `parse_classical`.
- UI: audio card subtitles show `op 67 - 2 Andante Con Moto` plus the work; inspector shows Composer / Work / Opus / Movement / Performer / Year rows.

Gates: `cargo fmt --check` clean, `clippy --workspace --all-targets --all-features -- -D warnings` clean (5 nits fixed in the new file), full `cargo test --workspace` 99+37+40+8 passed with 1 known flake (`onboard_inventory_lists_seven_apps_and_volumes` failed under parallel load, passed solo immediately after: the same transient documented in the 02:37 handover, still not chased).

Live proof on real data: `parse-classical` on the Eroica file returns composer/work/`op 55`/movement 1/performer; `item` on the Symphony #5 file carries the full `classical` block.

Also deleted a stray 133-byte file named `$` at the repo root: junk from my own earlier garbled `ASME` typo, never committed.

## Next step

One thing: rebuild the release app and screenshot a Classical composer folder plus one track inspector, so Sandra sees opus/movement in place. `parse-classical` can also sweep-verify a dozen names per catalogue system first.

## Blockers

- `mcp-central-docs` is still claimed by muse, so the session-log entry and handover mirror could not be written there. They are due whenever the claim clears.
- `.bak` safety copies: mine for this block were removed after commit. The Dec 6-7 `.bak` files from other sessions were left alone.

## Open items from earlier handovers

- Tier 2 exit review by an uninvolved agent (carried since 2026-11-24).
- M3 list otherwise stands: problems bulk export plus open-in-Explorer is next after this.
- The bare HANDOVER.md stays legacy and untouched (v2.0 rule 7).
- opus support in rodio: still honestly unsupported, zero such files in the catalogue.
