---
name: magpiecraft-ebooks
description: Ebooks and documents: catalogue entries, covers, external readers.
---

# Ebooks in MagpieCraft

Ebook items are catalogue entries with a cover, a page count when known, and
a launch into the reader the user already has. The app renders no document
pages itself.

## Catalogue

- `media_catalog` operation `browse` lists titles; `media_search` operation
  `item` returns the full record for one key.
- Covers for the grid: Calibre `cover.jpg` beside the book (tagged `calibre` in
  `poster.stats`), or `media_posters` import/sweep into `cache/covers`.
  Reflowable formats without sidecar art show a kind card, never a broken image.
- Metadata for the Inspector: `media_onboard` operation `harvest` with
  `source: calibre` reads `metadata.db` and merges `metadata.opf` into
  `item_enrichment`. Calibre folders are never modified.
- PDF documents with real pages belong to the comics-family reader path
  (`media_read` operation `volume`, pages through PdfCraft); reflowable
  ebooks launch externally.

## Launch

`media_read` operation `open` hands the file to the OS handler with the
reading position where supported. The catalogue records the position with
`progress_get` and `progress_set`.

## Safety

No DRM removal exists anywhere in this product. A protected file opens in
whatever reader the user authorised, or not at all.

Do not integrate or automate **Libation**, **OpenAudible**, or any tool whose
purpose is decrypting purchased audiobooks or ebooks. MagpieCraft may catalogue
files you already stored in plain formats; the Audible dashboard harvest stays
`not_configured` until a read-only, non-circumvention metadata path exists.
