# Reading, Watching, and Listening

Double-clicking any card or pressing `Enter` opens the item in the built-in viewer for its media kind. Progress is saved automatically in `catalogue.db` and appears in the **Continue reading** row.

## Comics, Manga, and Magazines Reader

MagpieCraft reads CBZ/ZIP archives and numbered image folders directly, CBR/RAR/CB7/7Z through 7-Zip, and scanned PDFs through PdfCraft (`pdfcraft-cli`).

- **View modes**: single page, two-page spreads with the cover alone (`T`), and half-page mode with 12% overlap (`H`).
- **Reading direction**: toggle right-to-left (`R`) per item, series, or library (manga libraries default to right-to-left).
- **Fit modes and mouse wheel**:
  - **Fit: page** - wheel down advances to the next page (reversed in RTL); `Ctrl + wheel` zooms the window.
  - **Fit: width** - wheel pans vertically inside the page; `Ctrl + wheel` zooms the page (0.5x to 3x). Use arrows or Prev/Next to turn pages.
- **Printed page offset**: remember the difference between scan order and printed page numbers, and jump directly to any page.
- Press `F11` for fullscreen and `Esc` to return to the library.

![Built-in comic and manga reader](../screenshots/reader-page.png)

## Video Viewer

Films, episodes, and clips open in the in-app video viewer powered by subprocess `ffmpeg` (via `ffmpeg-sidecar`) with `rodio` audio. If `ffmpeg` is missing, the viewer offers a button to download it into MagpieCraft's data folder instead of downloading automatically at startup.

- **Transport**: `Space` plays or pauses, Left/Right arrows seek 6 seconds, and the timeline slider scrubs directly.
- **Audio and soft subtitles**: switch embedded audio tracks and load SRT, VTT, or ASS/SSA sidecars (as well as embedded tracks cached as SRT). ASS override tags are stripped to clean plain-text overlays. Older Western-European Windows-1252 `.srt` files are decoded automatically.
- Press `<` or `Esc` to return to the library and save your resume position.

![Video library cards with posters](../screenshots/library-video.png)

## Music Bar and WebGL Visualizer

- Clicking an audio track (MP3, FLAC, OGG, WAV, AIFF, M4A/AAC/ALAC, plus WMA via in-memory ffmpeg decode) plays it in the bottom **audio bar** with play/pause, stop, seek, and persisted volume.
- Click **Visualizer** in the audio bar to open the built-in loopback WebGL visualizer in your browser (eight GLSL scenes, selectable from Settings or keys `1`-`9`). Optional: point `butterchurn_web_url` at a local Butterchurn instance for MilkDrop presets.
- Optional **Last.fm scrobbling** can be configured in Settings with your session key and environment API credentials.

## Ebooks (EPUB and PDF) and Photos

- **EPUB and text-extractable PDF** open in the built-in text reader with chapter/page navigation. Scanned image PDFs use the comic reader path; formats such as MOBI open in your OS default reader.
- **Photos** open in the in-app photo viewer with wheel zoom, `F11` fullscreen, and folder **Slideshow** playback (respecting your active browse filter and sort order).

![In-app photo viewer](../screenshots/photo-viewer.png)
