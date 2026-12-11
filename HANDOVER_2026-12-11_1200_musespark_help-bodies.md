# HANDOVER 2026-12-11: MagpieCraft Help-body i18n done, tool extracted to fleet

## Done this block

- Help Center bodies (78 lines) plus About/Docs/Licence labels now go
  through `t()` via `help_card(loc, ...)` and `tl!` wraps. English
  literals stay readable in code and act as catalog keys.
- `en.tsv`: deduped 5 rows, added 100 identity rows. `de.tsv`: added
  100 ASCII-transliterated rows (ae/oe/ue/ss, commands/paths/URLs
  verbatim, `{n}` preserved).
- Gates: `cargo fmt --check` clean, `cargo clippy --workspace
  --all-targets --all-features -- -D warnings` clean,
  `cargo test --workspace` 331 passed, 0 failed.
- Fleet audit (`mcd/scripts/i18n_extract.py audit`): 449 code keys,
  474 en rows, 0 missing, 0 problems. Coverage: de 461/475, other
  locales 340/475 on English fallback.
- Built the fleet tool from this work: `mcd/scripts/i18n_extract.py`
  plus SPEC, `standards/CRAFT_I18N_STANDARD.md`, README entry,
  committed in mcd as `ed54b832`.

## Commit plan (mine only, explicit paths)

1. `app.rs`, `en.tsv`, `de.tsv` (Help bodies; verified this block).
2. `chat.rs`, `epub_view.rs`, `library.rs`, `onboard.rs`, `photo.rs`,
   `reader.rs`, `video.rs`, `i18n.rs` (earlier chrome remainder;
   workspace gates cover it, audit proves key coverage).

## Do NOT touch

- `es.tsv`, `fr.tsv`, `ja.tsv`, `ko.tsv`, `zh.tsv` and any `.bak`
  files: opencode swarm scope. Their claim is released; their commit
  is deferred on their side.

## Next

- Rebuild debug app, capture EN+DE dashboard screenshots, push both
  repos, then Tier-2 exit review and M3 bulk export.
