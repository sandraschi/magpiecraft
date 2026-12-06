# Plex integration (read-only)

MagpieCraft does **not** replace Plex. It indexes **your folders** and optionally **reads** what Plex already stored on this machine: poster art and SQLite metadata. Nothing is written back into Plex.

## What MagpieCraft uses

| Layer | Source on disk | MagpieCraft use |
|---|---|---|
| **Posters** | `%LOCALAPPDATA%\Plex Media Server\Metadata\` bundles | `poster-sweep` copies the best still into `cache/covers` (read-only) |
| **Metadata harvest** | `com.plexapp.plugins.library.db` (read-only open) | Title, summary, year, genres, etc. into `item_enrichment` in `catalogue.db` |

Path matching is by **file path** (and normalised variants), the same idea as Jellyfin: if Plex indexed `L:\Movies\foo.mkv`, MagpieCraft matches that path to your library item.

## Setup

1. Install Plex Media Server and let it scan the same roots you add to MagpieCraft.
2. Point MagpieCraft at the server data (if not default):

   | Variable | Default |
   |---|---|
   | `MAGPIECRAFT_PLEX_HOME` | `%LOCALAPPDATA%\Plex Media Server` |

3. Run harvest from the app (**Harvest → Plex**), CLI, or MCP:

   ```powershell
   magpiecraft-mcp harvest --source plex
   magpiecraft-mcp poster-sweep --limit 0
   ```

4. Inspect merged fields on an item in the right-rail **Metadata** tab or `magpiecraft-mcp item <key>`.

## What we do not do

- No Plex account login, no cloud API, no watch-state sync (planned separately).
- No writes to `library.db`, no library edits, no transcoding on the Plex box.

## Related

- [Jellyfin](JELLYFIN.md) — HTTP API harvest when Plex DB is absent
- [Calibre](CALIBRE.md) — ebooks
- [INSTALL.md](../INSTALL.md) — env vars and troubleshooting
- [docs/TOOLS.md](TOOLS.md) — `harvest`, `poster-sweep`, `media_onboard`