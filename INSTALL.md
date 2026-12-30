# Install MagpieCraft

Two binaries, no required runtime dependencies. Only Windows is built and tested automatically; Linux and
macOS are untested, although nothing in the workspace is meant to be Windows only. The
desktop app renders through `wgpu`, so it needs a working GPU driver like any other native app.

## 0. Download (Windows)

Pre-built executables for each release:
[github.com/sandraschi/magpiecraft/releases](https://github.com/sandraschi/magpiecraft/releases)

- `magpiecraft-{version}-setup.exe` - installer for the app (no admin rights, Start menu entry, uninstaller)
- `magpiecraft-{version}-windows-x64-portable.zip` - the same without installing
- `magpiecraft.exe` - desktop app (library grid and reader)
- `magpiecraft-mcp.exe` - CLI and MCP stdio server

The files are **not code-signed**. Windows SmartScreen may block the first run; choose **More info**,
then **Run anyway**. Place both exes on your PATH or use full paths in shortcuts and MCP config.

## 1. Build from source

```powershell
rustup update stable          # 1.82 or newer
git clone https://github.com/sandraschi/magpiecraft
cd magpiecraft
cargo build --release --workspace
```

Outputs:

| Binary | What it is |
|---|---|
| `target\release\magpiecraft.exe` | Desktop app (library grid and reader) |
| `target\release\magpiecraft-mcp.exe` | CLI with `--json`, plus the MCP stdio server |

`just ci` runs the three gates (`fmt-check`, `check`, `test`) if you have `just` installed.

## 2. Add your libraries

A library is a folder. Scanning only reads it. Files in it change only through a plan you apply; a subtitle
or a converted copy you ask for is saved beside its film unless you name another place.

```powershell
# name, root, kind (comics, manga, magazines, video, audio, ebook, photo, other)
.\target\release\magpiecraft-mcp.exe library-add Comics "L:\Multimedia Files\Comics" --kind comics
.\target\release\magpiecraft-mcp.exe library-add Manga  "L:\Multimedia Files\Manga"  --kind manga

# mature libraries are hidden everywhere until you allow them
.\target\release\magpiecraft-mcp.exe library-add "Comics - Adult" "L:\Multimedia Files\Comics - Adult" --kind comics --mature
```

Then index:

```powershell
.\target\release\magpiecraft-mcp.exe scan            # all libraries, incremental
.\target\release\magpiecraft-mcp.exe scan Comics     # one library
.\target\release\magpiecraft-mcp.exe scan --full     # re-read every item
.\target\release\magpiecraft-mcp.exe stats
```

A scan reads folder names, file sizes and modification times. Archives it has not seen before are
opened once for their page count and ComicInfo.xml. A second scan of an unchanged collection only
walks the tree.

## 3. Use the app

```powershell
.\target\release\magpiecraft.exe
```

First run shows an empty grid: `File > Add library...`, then `File > Scan all libraries`.

Keys: arrows and space page, `H` half page, `T` two pages, `R` right to left, `Home`/`End` first and
last page, `Escape` back, `/` search, `F11` reader fullscreen. Mouse wheel over the reader canvas:
**Fit: page** - wheel turns pages, `Ctrl` + wheel zooms the window; **Fit: width** (toolbar) - wheel
pans vertically, `Ctrl` + wheel zooms the page.

## 4. Register the MCP server

Claude Desktop (`%APPDATA%\Claude\claude_desktop_config.json`) or any stdio MCP client:

```json
{
  "mcpServers": {
    "magpiecraft": {
      "command": "C:/Users/YOU/AppData/Local/Programs/MagpieCraft/magpiecraft-mcp.exe",
      "args": ["mcp"]
    }
  }
}
```

No arguments beyond `mcp`, no ports, no tokens. Restart the host. The server logs to stderr only.

## 5. Optional external tools

MagpieCraft works without any of them; the features that need one say `not_configured`. The app downloads
nothing by itself: if ffmpeg is missing, the video viewer offers a download button, and the copy goes into `tools` in the [data directory](#data-directory). (Up to version
0.14.0 it fetched ffmpeg at the start without asking.)

| Tool | Used for | Discovery |
|---|---|---|
| `ffprobe` | Codec, resolution and stream details | `MAGPIECRAFT_FFPROBE`, then `PATH` |
| `7z` | CBR, RAR, CB7 and 7Z pages | `MAGPIECRAFT_7Z`, then `PATH`, then `C:\Program Files\7-Zip\7z.exe` |
| `pdfcraft-cli` | PDF page count and rendering | `MAGPIECRAFT_PDFCRAFT`, then `PATH`, then `C:\Program Files\PdfCraft\pdfcraft-cli.exe` |
| `ffmpeg` | Poster frame grab when Plex and sidecars have no art | `MAGPIECRAFT_FFMPEG`, then `PATH` |
| `curl` | Jellyfin metadata harvest (HTTP GET only) | `PATH` |

Check with `magpiecraft-mcp tools`.

### Media apps (read-only harvest)

Optional installs. Missing pieces return `not_configured`; MagpieCraft never writes into their libraries.

| App | Posters (`poster.sweep`) | Metadata (`harvest`) | Doc |
|---|---|---|---|
| Plex | Bundle art under `%LOCALAPPDATA%\Plex Media Server\Metadata` | `com.plexapp.plugins.library.db` read-only | [docs/PLEX.md](docs/PLEX.md) |
| Jellyfin | API posters planned | Running server, Items API by `Path` | [docs/JELLYFIN.md](docs/JELLYFIN.md) |
| Calibre | `cover.jpg` beside each book | `metadata.db` + `metadata.opf` | [docs/CALIBRE.md](docs/CALIBRE.md) |
| Immich | Implemented | Read-only harvest; needs `MAGPIECRAFT_IMMICH_API_KEY` (scoped `asset.read`, `album.read`, `person.read`) and usually `MAGPIECRAFT_IMMICH_PATH_MAP` | [docs/IMMICH.md](docs/IMMICH.md) |

Env vars: `MAGPIECRAFT_PLEX_HOME`, `MAGPIECRAFT_JELLYFIN_URL` (default `http://127.0.0.1:8096`),
`MAGPIECRAFT_JELLYFIN_API_KEY`, `MAGPIECRAFT_CALIBRE_LIBRARY`, `MAGPIECRAFT_IMMICH_URL` (default
`http://127.0.0.1:2283`), `MAGPIECRAFT_IMMICH_API_KEY`, `MAGPIECRAFT_IMMICH_PATH_MAP`.

Poster sweep and metadata harvest are separate: sweep fills `cache/covers`; harvest fills `item_enrichment`
in `catalogue.db` for the Inspector.

## Data directory

Default `%LOCALAPPDATA%\magpiecraft` on Windows, `$XDG_DATA_HOME/magpiecraft` or
`~/.local/share/magpiecraft` elsewhere.

| Variable | Effect |
|---|---|
| `MAGPIECRAFT_HOME` | Use this directory instead (tests and `--smoke` use it) |
| `MAGPIECRAFT_CONFIG` | Not used: settings live in `settings.json` under the home |
| `MAGPIECRAFT_FFPROBE`, `MAGPIECRAFT_7Z`, `MAGPIECRAFT_PDFCRAFT`, `MAGPIECRAFT_FFMPEG` | Explicit tool paths |
| `MAGPIECRAFT_PLEX_HOME`, `MAGPIECRAFT_JELLYFIN_URL`, `MAGPIECRAFT_JELLYFIN_API_KEY` | Override Plex/Jellyfin discovery for harvest |
| `MAGPIECRAFT_PLEX_URL`, `MAGPIECRAFT_PLEX_TOKEN` | Address (default `http://127.0.0.1:32400`) and token of a Plex server for `plex-source` |

Contents: `catalogue.db` (includes `item_enrichment` and `harvest_runs` from schema 7), `settings.json`,
`cache/covers`, `manifests`. Delete the cache folder at any
time; delete `catalogue.db` to start over (you lose reading progress and overrides, never files).

## Uninstall

Installed with the setup program: use its uninstaller, then delete the data directory. Portable: delete the two
binaries and the data directory. Library folders keep whatever plans you applied; undo those first if you
want the old names back.

## Troubleshooting

| Symptom | Cause and fix |
|---|---|
| `no libraries yet` | Add a library first; `library-add` with a root that does not exist is rejected |
| Covers show "no cover" | The first page cannot be decoded (CBR/RAR, PDF, AVIF, or a corrupt page); the item is still listed |
| A CBR or RAR is listed but does not open | 7-Zip was not found; install it or set `MAGPIECRAFT_7Z` |
| Scan skips a library | Its root is unreachable (unplugged drive). The index and reading progress are kept |
| `status` says a tool is missing | Install it, or set the `MAGPIECRAFT_*` variable |
| MCP client shows no tools | The client must start `magpiecraft-mcp.exe mcp` (with the `mcp` argument), stdout must be clean |

More in [HELP.md](HELP.md) and `docs/DEVELOPMENT.md`.
