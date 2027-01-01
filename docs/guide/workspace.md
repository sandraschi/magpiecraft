# Workspace, Navigation, and Skins

MagpieCraft uses a single desktop window with a collapsible left library tree, a central workspace, a collapsible right rail (Chat and Metadata), and a bottom audio bar when music is playing.

## Dashboard

The **Dashboard** is the default landing page and summarizes your collection:

- **Media pillars** (Video, Audio, Pictures, Text): click any pillar to open a cross-library grid filtered to that media family. Use **Clear pillar** or **Back to browsing** to return.
- **Enrichment studio**: poster sweep coverage (`Sweep all`) on the left, read-only metadata harvest buttons (Plex, Jellyfin, Calibre, Immich) and latest `harvest_runs` summaries on the right.
- **Drive health & library hygiene**: free-space bars, growth warnings between checks, and missing/unopened item alerts with **Export TSV** and **Open folder** helpers.
- **Curation pipeline**: quick counts of items awaiting review, saved plans, and applied undo journals.

## Library Tree and Browse View

- Toggle the left library tree with `Ctrl+B` or **View > Library tree**. Libraries are grouped by drive letter; folders expand lazily with per-node paging, filtering, and A-Z/Z-A sorting.
- Above the browse grid you can switch between **Cards** and **List** views, sort by Title, Size, or Modified date, narrow the current folder with the **Filter** box, or press `/` to search the entire collection.
- In libraries with harvested enrichment metadata, an **Enrichment** filter bar lets you narrow by **Year**, **Series**, or **Tag / subject** (applied consistently to cards, list view, photo slideshows, and **Export list** TSV).

![Folders and volumes in the browse view](../screenshots/browse-volumes.png)

## Right Rail: Metadata Inspector and Chat

- **Metadata (`Ctrl+I`)**: single-click any folder or item to see its catalogue fields, description, and harvested enrichment rows. Each harvested source shows its timestamp, a `[STALE]` badge if older than 30 days, and a per-source **Re-harvest** button.
- **Chat (`Ctrl+J`)**: ask questions grounded in your local catalogue. Chat runs strictly read-only tools and never modifies files. Configure local (Ollama, LM Studio) or cloud providers in **Settings > LLM and chat**; a separate classification model slot can follow chat or be overridden independently.

![Settings and LLM classifier configuration](../screenshots/settings-classifier.png)

## Skins, Zoom, and Languages

- **Eleven skins**: Baroque Velvet (default trade dress), Magpie Ink, Paper Library, Neon Shelf, Forest Stacks, Sepia Desk, Midnight Archive, plus DevCraft palettes (Battle Console, Daylight Studio, Synthwave Outrun, Starship Console). Switch via **Settings**, **View > Skin**, or the command palette (`Ctrl+K`).
- **Appearance tuning**: adjust UI zoom (`Ctrl + wheel` or Settings slider), card edge styles, and backdrop pattern strength.
- **Seven interface languages**: choose `Auto (system)`, `English`, `Deutsch`, `Espanol`, `Francais`, `Japanese (ja)`, `Korean (ko)`, or `Chinese (zh)` from the **Language** menu or **Settings**.

![Skin picker in Settings](../screenshots/skins-settings.png)
