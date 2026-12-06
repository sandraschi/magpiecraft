---
created: 2026-12-06T22:47:00+01:00
agent: cursor
model: composer
status: done
tags: [magpiecraft, rust, playback, video, handover, claude]
pinned_head: dd0e81a
pinned_dirty: 2
supersedes: HANDOVER_2026-12-01_1022_musespark_relinquish-to-claude.md
---

## What's happening right now

Playback and viewer polish for MagpieCraft 0.12 on `main` is **committed and pushed** (`dd0e81a`). This handover is for **Claude** picking up the repo next: in-app video/audio/EPUB/PDF routing is in place; docs and skills match the code. Nothing is mid-flight in this thread.

## Last concrete action

Two commits on `origin/main` after `ba6fe4e` (in-app video + EPUB/PDF reader + routing):

| Commit | Summary |
|--------|---------|
| `122ba3b` | ASS/SSA dialogue parsed; `plain_subtitle_text` strips `{\fn…}` and draw codes; video transport: `<` back (library), timeline slider, scrub state; reader + epub scroll wheel direction (Windows/egui); `.gitignore` adds `*.bak-*` |
| `dd0e81a` | `HELP.md`, `README.md`, `docs/ARCHITECTURE.md`, `FEATURE_MATRIX.md`, `READER_PARITY.md`, `skills/magpiecraft-video`, `skills/magpiecraft-ebooks`; in-app Help strings in `app.rs` |

Earlier in the same arc (already on main): `ba6fe4e` — video viewer with ffmpeg-sidecar + rodio audio; EPUB/PDF text reader; catalogue `open` rejects video/audio/photo for external player; ffprobe/ffmpeg path augmentation.

Tests run before push: `cargo test -p magpiecraft-app` (incl. `every_ui_source_file_is_ascii_safe`), `cargo test -p magpiecraft-core subs::tests`.

## Next step

**Manual smoke (Sandra or you):** open a film with `.ass` or embedded subs and confirm on-screen text has **no** `{\fn…}` tags; drag the **timeline** and use **`<`** back to library; open a comic and EPUB and confirm **wheel down** advances scroll/page as expected.

## Blockers

None.

## Open items from earlier handovers

- `HANDOVER_2026-12-01_1022_musespark_relinquish-to-claude.md`: release scoping (egui + MCP exes, not Tauri `.mcpb` template); Tier 2 exit review from `HANDOVER_2026-11-24_1440_opencode_in-progress.md` still open.
- Milestones in legacy root `HANDOVER.md` (if present): Immich harvest, local Whisper subs, OPDS, v0.12.0 tag — not advanced in this pass.
- **Not committed (intentional):** `vlc-help.txt`, all `*.bak-*` (gitignored). Untracked root `HANDOVER.md` is **legacy v1 snapshot** — per `HANDOVER_STANDARD.md` v2, do **not** overwrite; use dated `HANDOVER_*.md` files only.

## Context the next agent needs

- **Video viewer** (`crates/magpiecraft-app/src/video.rs`): soft subs only (plain text overlay). ASS sidecars and embedded (cached SRT) parse through `magpiecraft-core::subs`. No styled positioning or burn-in.
- **UI text:** egui font is ASCII-only in scanned files (`theme::tests::every_ui_source_file_is_ascii_safe`); use `<` not Unicode arrows in `app.rs` / `reader.rs` / `theme.rs` / etc.
- **Fleet gates:** max 10 files per commit; `*.bak-*` must never be committed; prove changes with tests. `uv run ruff` may be missing locally — `cargo test` still required before push.
- **CLI `open`:** video still documented as VLC/mpv path for automation; desktop app uses in-app viewer only.
- **PDF ebooks:** text layer via `pdf-extract` in `epub_view.rs`; scanned PDFs need comics/PdfCraft path.