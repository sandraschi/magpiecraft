# MagpieCraft User Guide

MagpieCraft is a pure-Rust desktop catalogue, reader, and curation workbench for media you already own on your disks: comics, manga, magazines, films, TV series, music, audiobooks, ebooks, and photos. There is no cloud account, no telemetry, no downloader, and no DRM circumvention.

This guide walks through everyday tasks in reading order. Deep technical specifications live in `docs/` (`ARCHITECTURE.md`, `TOOLS.md`, `FEATURE_MATRIX.md`).

## Chapters

1. [Getting Started](getting-started.md) - install, add your first library, run incremental scans, and understand where MagpieCraft stores its data.
2. [Workspace, Navigation, and Skins](workspace.md) - dashboard, library tree, browse filters, right rail (Chat and Metadata), eleven skins, seven interface languages, and the command palette.
3. [Reading, Watching, and Listening](reading-and-viewers.md) - in-app comic/manga reader, video viewer with soft subtitles, audio bar and WebGL visualizer, EPUB/PDF text reader, and photo slideshow.
4. [Metadata Enrichment and Harvest](enrichment-and-harvest.md) - read-only harvest from Plex, Jellyfin, Calibre, and Immich, MusicBrainz classical CD lookup, and the Audible sidecar contract.
5. [Organising, Integrity, and Media Tools](organise-and-health.md) - review queue, kind-aware rename plans with diff and undo, quarantine, duplicates, BLAKE3 manifests, SMART drive health, backups, subtitles, and FFmpeg presets.
6. [Working Headless (CLI and MCP)](working-headless.md) - JSON automation with `magpiecraft-mcp`, stdio MCP server tools, and bundled skills.
7. [Troubleshooting and FAQ](troubleshooting-and-faq.md) - common symptoms, causes, and fixes.
8. [Keyboard Shortcuts Reference](reference/shortcuts.md) - complete shortcut tables for navigation, readers, video, and music.
