# Audible integration (read-only sidecar contract)

MagpieCraft inventories already-owned, DRM-free audio files on disk. It **never** logs into Audible, never calls Audible account APIs, and never integrates, launches, or automates Libation, OpenAudible, or any DRM-removal tool.

## Status

| Feature | Status |
|---|---|
| **DRM removal / account login / Libation** | Prohibited by product hard rules (see `AGENTS.md` and `docs/PRD.md`) |
| **On-disk sidecar contract** | Documented below |
| **`harvest audible` reader** | Reserved (`not_configured` until the sidecar parser is enabled) |

## Supported input: user-exported JSON sidecar

If you export metadata for your own DRM-free audiobook files (`.m4b`, `.mp3`, `.flac`, `.ogg`, `.m4a`), place a read-only JSON sidecar beside the audio file or in its book folder:

1. Per-file sidecar: `<file-stem>.audible.json` (for example, `Dune.m4b` -> `Dune.audible.json`)
2. Folder-level sidecar: `audible-metadata.json` in the same folder as the audiobook files

MagpieCraft never modifies, renames, or deletes sidecar files; harvested fields are copied into MagpieCraft's own `item_enrichment` table under `catalogue.db`.

## Schema

All fields are optional; unknown fields are ignored.

```json
{
  "title": "Dune",
  "authors": ["Frank Herbert"],
  "narrators": ["Scott Brick", "Orlagh Cassidy"],
  "series": "Dune Chronicles",
  "series_index": "1",
  "publisher": "Macmillan Audio",
  "published": "2007-07-02",
  "language": "en",
  "summary": "Set on the desert planet Arrakis...",
  "asin": "B000R34YKC",
  "subjects": ["Science Fiction", "Classic"],
  "rating": 4.8
}
```

### Mapping into `EnrichmentPayload`

| Sidecar field | `EnrichmentPayload` field | Notes |
|---|---|---|
| `title` | `title` | String |
| `authors` | `authors` | Array of strings (`narrators` appended as `"Narrator: <name>"` or in summary if present) |
| `series` / `series_index` | `series` / `series_index` | Used by Browse series filter |
| `publisher` / `published` | `publisher` / `published` | Leading 4 digits of `published` populate `year` filter |
| `language` | `language` | BCP-47 or ISO-639 code |
| `summary` | `summary` | Shown in Inspector Description |
| `subjects` | `subjects` | Used by Browse tag filter |
| `rating` | `rating` | Numeric |
| `asin` | `match_note` | Recorded as `"audible sidecar (ASIN ...)"` |

## Related

- [Plex](PLEX.md), [Jellyfin](JELLYFIN.md), [Calibre](CALIBRE.md), [Immich](IMMICH.md)
- [docs/FEATURE_MATRIX.md](FEATURE_MATRIX.md)
