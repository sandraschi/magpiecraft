---
name: magpiecraft-ebooks
description: Ebooks and documents: catalogue entries, covers, in-app and external readers.
---

# Ebooks in MagpieCraft

Ebook items are catalogue entries with a cover, a page or chapter count when
known, and a reader chosen by format.

## In-app text reader (desktop)

- **EPUB**: spine chapters via rbook; scroll to read.
- **PDF**: per-page text via `pdf-extract` when the file has a text layer.
  Scanned PDFs have no extractable text in this view; open the same file from a
  comics library with PdfCraft for page images.

**MOBI**, **AZW**, and other formats still launch through the OS handler.
Resume chapter/page is stored in `catalogue.db`.

## Catalogue

- `media_catalog` operation `browse` lists titles; `media_search` operation
  `item` returns the full record for one key.
- Covers for the grid: Calibre `cover.jpg` beside the book (tagged `calibre` in
  `poster.stats`), or `media_posters` import/sweep into `cache/covers`.
  Reflowable formats without sidecar art show a kind card, never a broken image.
- Metadata for the Inspector: `media_onboard` operation `harvest` with
  `source: calibre` reads `metadata.db` and merges `metadata.opf` into
  `item_enrichment`. Calibre folders are never modified.
- PDF documents meant as page-by-page comics belong to the comics-family reader
  path (`media_read` operation `volume`, pages through PdfCraft).

## Launch

`media_read` operation `open` uses the OS handler for formats the app does not
render. The catalogue records position with `progress_get` and `progress_set`.

## Safety

No DRM removal exists anywhere in this product. A protected file opens in
whatever reader the user authorised, or not at all.

Do not integrate or automate **Libation**, **OpenAudible**, or any tool whose
purpose is decrypting purchased audiobooks or ebooks. MagpieCraft may catalogue
files you already stored in plain formats; the Audible dashboard harvest stays
`not_configured` until a read-only, non-circumvention metadata path exists.