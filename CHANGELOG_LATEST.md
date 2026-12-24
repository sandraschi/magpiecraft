# MagpieCraft v0.14.0

Changes since v0.13.1:

- test(core): integration fixtures use the long temp path too
- test(core): give the Plex fixture the long path the catalogue stores
- i18n: fill every locale catalog to match the English source
- Pin craft-biz to tag v0.3.0 instead of a ../craft-biz path
- docs(help): HELP.md gets the seven Help Center sections
- feat(fonts): install system and CJK faces; glyphs must be drawable
- i18n(de): real umlauts, the bundled font draws them
- refactor(i18n): move onto craft-i18n for CLDR plurals and formatting
- refactor(i18n): use the shared craft-i18n-tsv engine
- i18n: remaining chrome migration, locale picker and plural tree counts
- i18n: Help bodies and dialogs through t(), 100 en rows plus ASCII German
- i18n: migrate chrome to English-as-key tl!, auto locale picker, plural tree counts, BOM-tolerant parse
- i18n: menu, tree, dialog, inspector, onboard catalog rows
- i18n: English-as-key UI migration, auto locale picker, plural tree counts
- i18n: sys-locale lockfile, locale setting accepts auto
- i18n: StudioCraft TSV catalogs, 7 locales, fallback, plurals, fmt, system locale
- dashboard hero wraps buttons when squeezed, taller with explainer lines, KPI stripe no longer covers text

## Install

Download the per-user `magpiecraft-0.14.0-setup.exe` (no admin rights, adds a
Start Menu entry and an uninstaller) or the plain `.exe` files below.
`SHA256SUMS.txt` lists the checksums. The owner's manual is attached as PDF
(print, A5) and EPUB (phone, tablet, e-reader). The exes are unsigned:
Windows SmartScreen may ask, choose "More info" then "Run anyway".

---

_Previous release notes, kept for reference (full history in CHANGELOG.md):_

# MagpieCraft v0.13.1

Changes since v0.13.0:

- feat(classical): filename analysis - opus/catalogue numbers (op, KV, BWV, D. and friends), movements, conductor, soloist and orchestra abbreviations; shown in track subtitles and the inspector; new `parse-classical` command and MCP op
- feat(musicbrainz): per-track CD lookup (`cd-identify`) through the read-only MusicBrainz API (one request per second); releases come back as CD candidates, the pick is stored as `musicbrainz` enrichment
- fix(tree): leaf "-" bullet removed (it read as a leftover separator after prefix stripping); long leaf and folder labels truncate with an ellipsis instead of spilling into the browser area
- docs: TOOLS, FEATURE_MATRIX, ATTRIBUTION and the PRD note for all of the above

## Install

Download the per-user `magpiecraft-0.13.1-setup.exe` (no admin rights, adds a
Start Menu entry and an uninstaller) or the plain `.exe` files below.
`SHA256SUMS.txt` lists the checksums. The owner's manual is attached as PDF
(print, A5) and EPUB (phone, tablet, e-reader). The exes are unsigned:
Windows SmartScreen may ask, choose "More info" then "Run anyway".
