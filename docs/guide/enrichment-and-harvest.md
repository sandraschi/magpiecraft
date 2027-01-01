# Metadata Enrichment and Harvest

MagpieCraft can copy rich metadata and cover posters from media servers you already run on your own machine or LAN. Every harvest is **strictly read-only**: MagpieCraft never writes into Plex, Jellyfin, Calibre, or Immich. Harvested facts are stored in MagpieCraft's own `item_enrichment` table.

## Poster Sweep

Click **Sweep all** in the Dashboard **Enrichment studio** (or run `magpiecraft-mcp poster-sweep`) to import missing cover thumbnails into `cache/covers/` from:

1. Plex bundle artwork (matched by file path, with series fallback for episodes)
2. Calibre `cover.jpg` beside ebooks
3. Sidecar images (`poster.jpg`, `folder.jpg`, `cover.jpg`)
4. Photo thumbnails and audio artist/album art
5. FFmpeg frames for videos without existing artwork

## Harvesting Metadata

Trigger a harvest from the Dashboard **Enrichment studio** buttons, from the Inspector's per-source **Re-harvest** buttons, or via CLI (`magpiecraft-mcp harvest <source>`):

| Source | How it reads | Configuration | Deep doc |
|---|---|---|---|
| **Plex** | Read-only SQLite + bundle art; also live read-only HTTP server source (`plex-source`) | `MAGPIECRAFT_PLEX_HOME`, `MAGPIECRAFT_PLEX_URL`, `MAGPIECRAFT_PLEX_TOKEN` | `docs/PLEX.md` |
| **Jellyfin** | Read-only HTTP GET against Items API | `MAGPIECRAFT_JELLYFIN_URL`, `MAGPIECRAFT_JELLYFIN_API_KEY` | `docs/JELLYFIN.md` |
| **Calibre** | Read-only `metadata.db` + `metadata.opf` merge | Auto-detected or configured Calibre library path | `docs/CALIBRE.md` |
| **Immich** | Read-only scoped API key (`asset.read`, `album.read`, `person.read`) | `MAGPIECRAFT_IMMICH_URL`, `MAGPIECRAFT_IMMICH_API_KEY`, `MAGPIECRAFT_IMMICH_PATH_MAP` | `docs/IMMICH.md` |

The Dashboard shows each source's stored row count and latest `harvest_runs` result (timestamp, matched/stored/failed counts, duration, and any error detail). In the Inspector, harvested sources older than 30 days display a `[STALE]` badge beside their **Re-harvest** button.

## Classical Music & MusicBrainz CD Lookup

MagpieCraft parses classical audio filenames read-only (opus, KV, BWV, D., Hob., WoO, RV, HWV, movements, conductor, soloist, and ensemble abbreviations). Run `magpiecraft-mcp cd-identify <key>` to query MusicBrainz (rate-limited to 1 request/second with a real User-Agent) and store the matched CD release as `musicbrainz` enrichment.

## Audible Sidecar Contract (No DRM Tools)

MagpieCraft inventories already-owned, DRM-free audio files on disk. It never integrates, launches, or automates Libation, OpenAudible, or any DRM-removal tool, and never logs into Audible accounts. The read-only user-exported JSON sidecar schema (`<stem>.audible.json` or `audible-metadata.json`) is documented in `docs/AUDIBLE.md`.
