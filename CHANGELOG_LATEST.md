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
