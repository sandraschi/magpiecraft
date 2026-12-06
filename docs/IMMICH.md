# Immich integration (read-only, in progress)

**Immich** is a first-class citizen in onboarding and `media_onboard`: the app probes your server, shows version and URL, and reserves a harvest button. **Metadata harvest into `item_enrichment` is not implemented yet** (`not_configured` / explicit message in code).

## Today

| Feature | Status |
|---|---|
| **Detection** | `detect_immich()` — ping / version via `MAGPIECRAFT_IMMICH_URL` |
| **Onboarding UI** | Listed with Plex, Jellyfin, Calibre |
| **Poster copy from Immich** | Not yet |
| **Harvest (album/path → metadata)** | Designed; see [HANDOVER.md](../HANDOVER.md) |

## Planned behaviour

Same contract as Jellyfin:

- Read-only HTTP API (API key in env).
- Match MagpieCraft **photo** items by path or Immich asset id stored in sidecar.
- Write only to MagpieCraft `catalogue.db`, never to Immich.

## Setup (detection only)

| Variable | Default |
|---|---|
| `MAGPIECRAFT_IMMICH_URL` | `http://127.0.0.1:2283` |

```powershell
magpiecraft-mcp media_onboard apps
```

When harvest lands, the command will be `magpiecraft-mcp harvest --source immich` (same pattern as Plex/Jellyfin/Calibre).

## Related

- [Plex](PLEX.md), [Jellyfin](JELLYFIN.md), [Calibre](CALIBRE.md)
- [docs/FEATURE_MATRIX.md](FEATURE_MATRIX.md)