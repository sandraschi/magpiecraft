# Immich integration (read-only)

**Immich** is a first-class citizen in onboarding and `media_onboard`: the app probes your server and shows version and URL. The **Immich** harvest button copies photo metadata into MagpieCraft's own `item_enrichment` table. MagpieCraft never uploads, edits, tags, moves or deletes anything in Immich.

## Today

| Feature | Status |
|---|---|
| **Detection** | `detect_immich()`: ping / version via `MAGPIECRAFT_IMMICH_URL` |
| **Onboarding UI** | Listed with Plex, Jellyfin, Calibre |
| **Harvest (path / name+size match into metadata)** | Implemented: capture time, place, camera and lens, description, rating, favourite, people, albums |
| **Poster copy from Immich** | Not yet |

## How matching works

Immich reports each asset's `originalPath` as the server sees it, usually a container path such as `/mnt/photos/2023/IMG_0001.JPG`. MagpieCraft scanned the same file as `D:\Photos\2023\IMG_0001.JPG`. In order:

1. **Mapped path**: `MAGPIECRAFT_IMMICH_PATH_MAP` rewrites server prefixes to local prefixes. Longest prefix wins; a prefix only matches on a folder boundary (`/mnt/photos` does not match `/mnt/photos2`). Comparison is case-insensitive.
2. **Raw path**: for an Immich that runs natively on Windows and reports `D:\...` paths.
3. **File name + size**: when exactly one Immich asset has that file name and byte size. Two assets with the same name and size are never guessed between.

Photo and video items are matched. The inspector shows **Taken**, **Location**, **Camera**, **People**, **Albums**, and a **Match** line saying which rule applied.

## API calls (all read-only)

| Call | Purpose |
|---|---|
| `GET /api/server/ping` | Server is up and is Immich |
| `POST /api/search/metadata` (`withExif`, `withPeople`, 1000 per page) | Every asset with EXIF and people. A query: Immich has no GET listing that includes original paths |
| `GET /api/albums` | Album names |
| `POST /api/search/metadata` (`albumIds`) | Album membership; skipped silently if the key lacks `album.read` |

## Setup

1. In Immich: **Account Settings > API Keys > New API Key**. Deselect everything, then enable only **`asset.read`**, **`album.read`** and **`person.read`**. Immich itself then refuses any write from this key.
2. Set the environment and restart MagpieCraft:

| Variable | Default | Notes |
|---|---|---|
| `MAGPIECRAFT_IMMICH_URL` | `http://127.0.0.1:2283` | |
| `MAGPIECRAFT_IMMICH_API_KEY` | (required for harvest) | `IMMICH_API_KEY` also accepted |
| `MAGPIECRAFT_IMMICH_PATH_MAP` | (none) | `server=local` pairs separated by `;`, e.g. `/mnt/photos=D:\Photos;/usr/src/app/upload=E:\immich` |

3. Harvest from the dashboard **Immich** button, or:

```powershell
magpiecraft-mcp harvest immich
magpiecraft-mcp harvest-status
```

Missing key or an unreachable server returns `not_configured` with the reason, never a silent skip.

## Related

- [Plex](PLEX.md), [Jellyfin](JELLYFIN.md), [Calibre](CALIBRE.md)
- [docs/FEATURE_MATRIX.md](FEATURE_MATRIX.md)
