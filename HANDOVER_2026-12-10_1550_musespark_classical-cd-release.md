---
created: 2026-12-10T15:50:00+01:00
agent: musespark
status: done
tags: [magpiecraft, rust, classical-metadata, musicbrainz, release]
pinned_head: 53f09c2
pinned_dirty: 0
supersedes: HANDOVER_2026-12-10_0615_musespark_orchestra-abbrevs.md
---

## What's happening right now

Classical block finished and documented; release is next. Three code commits plus a
docs commit are on `main` and pushed. The mcd side (PRD note, session log, this
mirror) is written and waiting on the muse claim to clear.

## Last concrete action

- `902c55f` (3 files): conductor + soloist extraction with documented rules
  (last-known-conductor else first-known else nobody; dual-role artists excluded;
  lieder duos and chamber groups join as soloists), SOBR/ONatRTF confirmed and mapped,
  StPSO mapped per Sandra's answer, tree leaf "-" bullet removed (it read as a
  leftover separator after prefix stripping).
- `33b48e2` (7 files): MusicBrainz `cd-identify` - per-track CD lookup, work-first
  query (conductor, composer fallback), max 1 req/s with fleet UA, one retry on the
  busy reply, artist-preferring pick, stored as `musicbrainz` enrichment, new MCP op,
  CLI verb, inspector label. Live proof: Kleiber Beethoven 5 returned 5 CD candidates
  (stored=1).
- `53f09c2` (docs): TOOLS, FEATURE_MATRIX, ATTRIBUTION updated; books/music naming
  moved Planned -> Partial (analysis is read-only, renames stay with the tagger).
- mcd PRD section B carries an "Implemented 2026-12-10" note (no bulk sweep yet).
- Gates every round: fmt clean, clippy `-D warnings` clean, workspace suite green
  (322+ passed, 0 failed, 25 classical + musicbrainz tests).

## Next step

One thing: the release. Build the release binaries, package per the Class C path,
write the BUILD_LOG entry, push the tag, publish the GitHub release. Then Sandra
restarts the app and the tree dash plus the new inspector rows appear.

## Blockers

- `mcp-central-docs` commit is claim-held by muse; PRD note, session log and this
  mirror sit uncommitted in its tree. Sandra explicitly ordered the mcd update, so
  the attempt is authorised whenever the claim clears.
- StPSO was confirmed as St. Paul Chamber Orchestra; no other open naming question.
- MusicBrainz search tier throttled twice during verification; handled as a
  retryable tool error.

## Open items from earlier handovers

- Tier 2 exit review by an uninvolved agent (carried since 2026-11-24).
- M3 list: problems bulk export plus open-in-Explorer is next after the release.
- The bare HANDOVER.md stays legacy and untouched (v2.0 rule 7).
