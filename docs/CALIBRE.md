# Calibre integration (read-only)

MagpieCraft treats Calibre as the **ebook metadata authority** on disk: `cover.jpg`, `metadata.opf`, and `metadata.db` are read only. Your Calibre library folders can also be registered as MagpieCraft **ebook** libraries.

## What MagpieCraft uses

| Layer | Source | MagpieCraft use |
|---|---|---|
| **Posters / covers** | `cover.jpg` next to each book folder | Poster sweep and grid cards |
| **Metadata harvest** | `metadata.db` + per-book `metadata.opf` | `item_enrichment` with title, authors, tags, series, comments |
| **Library roots** | Calibre library folders on disk | `MAGPIECRAFT_CALIBRE_LIBRARY` or auto-discovery via `apps` |

Comics and manga are **not** Calibre’s job in MagpieCraft; use comic libraries and ComicInfo instead.

## Setup

1. Keep using Calibre to manage ebooks; add the same library root to MagpieCraft:

   ```powershell
   magpiecraft-mcp library-add Books "L:\Books\Calibre Library" --kind ebook
   magpiecraft-mcp scan Books
   ```

2. Optional explicit Calibre home:

   | Variable | Purpose |
   |---|---|
   | `MAGPIECRAFT_CALIBRE_LIBRARY` | Primary library path for discovery |

3. Harvest and posters:

   ```powershell
   magpiecraft-mcp harvest --source calibre
   magpiecraft-mcp poster-sweep --limit 0
   ```

## Onboarding

**Getting started** in the app lists Calibre when `metadata.db` is visible and shows harvest readiness next to Plex and Jellyfin.

## What we do not do

- No `calibredb` writes, no send-to-device, no format conversion inside Calibre’s store.
- No OPDS server (that would be a separate Tier 2 decision).

## Related

- [Plex](PLEX.md) / [Jellyfin](JELLYFIN.md) — video and audio enrichment
- [docs/IMMICH.md](IMMICH.md) — photos (harvest planned)
- Agent skill: `skills/magpiecraft-ebooks/SKILL.md`