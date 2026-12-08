# MagpieCraft v0.13.0

Changes since v0.12.1:

- test(core): serialize the tests that touch MAGPIECRAFT_PLEX_HOME
- fix(text): repair PowerShell escape and mojibake damage
- feat(enrichment): finish M2 studio (dashboard runs, inspector stale/re-harvest, browse filters, Audible sidecar contract)
- docs(booklet): add DesignCraft A5 PDF + EPUB 3 Owner's Manual and vendored builder
- Drop unused dependencies (core: magpiecraft-meta, meta: thiserror, store: serde_json).
- Clear clippy -D warnings in magpiecraft-app.
- Fix tree label panic on multibyte names and O(n) per-sample audio drain.
- Docs: Immich harvest setup, scoped key, path map; harvest takes a positional source.
- Read-only Immich harvest into item_enrichment.
- Clear clippy -D warnings in tools, store and core.
- Drain subprocess pipes while tools run.

## Install

Download the per-user `magpiecraft-0.13.0-setup.exe` (no admin rights, adds a
Start Menu entry and an uninstaller) or the plain `.exe` files below.
`SHA256SUMS.txt` lists the checksums. The owner's manual is attached as PDF
(print, A5) and EPUB (phone, tablet, e-reader). The exes are unsigned:
Windows SmartScreen may ask, choose "More info" then "Run anyway".
