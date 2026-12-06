# Jellyfin integration (read-only)

Use Jellyfin when your metadata lives on a **running server** instead of (or as well as) a local Plex SQLite file. MagpieCraft calls the official HTTP API with **GET only** and stores a JSON snapshot per matched file in `catalogue.db`.

## What MagpieCraft uses

| Capability | API | Stored as |
|---|---|---|
| **Metadata harvest** | Items by library path (`Path` query) | `item_enrichment` row `source = jellyfin` |
| **Posters from API** | Planned; today prefer Plex bundles or local sidecars | `cache/covers` |

Matching is **path-based**: the item’s absolute path in MagpieCraft must be the path Jellyfin knows for that file.

## Setup

1. Jellyfin running and libraries pointing at the **same folders** as MagpieCraft libraries.
2. Create an API key in Jellyfin (Dashboard → API Keys).
3. Configure:

   | Variable | Default |
   |---|---|
   | `MAGPIECRAFT_JELLYFIN_URL` | `http://127.0.0.1:8096` |
   | `MAGPIECRAFT_JELLYFIN_API_KEY` | (required for harvest) |

4. Requires **`curl`** on PATH (subprocess, not linked).
5. Harvest:

   ```powershell
   magpiecraft-mcp harvest --source jellyfin
   magpiecraft-mcp media_onboard apps   # shows Jellyfin version and readiness
   ```

## Discovery

The desktop **Getting started** flow and `media_onboard` `apps` list Jellyfin with version and whether harvest can run. Missing API key → `not_configured`, not a silent skip.

## What we do not do

- No playback through Jellyfin, no remote streaming, no server-side transcode triggers.
- No writes to Jellyfin libraries or metadata.

## Related

- [Plex](PLEX.md) — local DB + poster bundles on Windows
- [INSTALL.md](../INSTALL.md)
- [docs/TOOLS.md](TOOLS.md)