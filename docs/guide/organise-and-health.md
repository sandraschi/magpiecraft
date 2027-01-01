# Organising, Integrity, and Media Tools

Every file-mutating workflow in MagpieCraft is **non-destructive by default**: it builds a reviewable plan with a before-and-after diff, refuses to apply without explicit confirmation, records an undo journal, and moves removed files to quarantine instead of deleting them.

## Review Queue, Rename Plans, and Undo

Open the **Renames** page (`Organise`) to manage filenames safely:

1. **Review queue**: uncertain filenames that the scanner could not parse confidently are held here instead of being renamed blindly.
2. **Kind-aware rename presets**: comics and manga preserve series, volume, subtitle, and parenthesised `(YYYY)` years; films format as `Title (YYYY)`; TV episodes format as `Series - SxxExx`. Books and music are intentionally left to Calibre, BookCraft, or your tagger. Renames never move a file out of its folder and never overwrite collisions.
3. **Apply and undo**: inspect the diff, confirm apply (`apply-plan <id> --confirm`), and roll back anytime with `undo <journal-id> --confirm`. Reading progress follows every rename automatically.
4. **Quarantine**: `plan-quarantine <key>` moves a file into `quarantine/<timestamp>/<library>/` rather than deleting it; undo restores the file to its original path.

![Organise page showing plans, diffs, and undo journals](../screenshots/organise.png)

## Duplicates, Checksum Manifests, and Backups

- **Exact duplicates**: grouped by file size first, then verified with BLAKE3 hashes (`duplicates`).
- **Near duplicates**: images matched by 64-bit perceptual dHash; videos matched by title, year, episode marker, and Part/CD suffix (`near-dupes`).
- **Checksum manifests & schedule**: `manifest-write` writes tab-separated BLAKE3 manifests outside your libraries; `verify-status` tracks which libraries are due (default 30 days) and `verify-run` detects bitrot.
- **3-2-1 backup status & verified copy**: `backup-status` compares each library against configured backup roots; `backup-plan --to <root>` plans missing copies, verifies every copy with BLAKE3 on apply, and never overwrites existing files.
- **Drive health & collection stats**: Dashboard and Statistics track volume free space, growth warnings, `smartctl` SMART counters (when on PATH), library hygiene (**Export TSV** and **Open folder**), decades, languages, and numbered **Series gaps**.

## Subtitles and FFmpeg Presets

- **Subtitles**: `subs <key>` lists sidecars (UTF-8 and Windows-1252 `.srt`, `.vtt`, `.ass`) and embedded streams. `subs-shift` and `subs-convert` always write a new file and never overwrite originals. `subs-extract` pulls embedded tracks via `ffmpeg`; `subs-generate` runs local `whisperx` or `whisper` when installed.
- **FFmpeg presets**: `presets` lists four named recipes (`remux-mkv`, `mp4-compat`, `loudnorm`, `strip-metadata`). `plan-convert <key> --preset <id>` creates a journalled plan that encodes beside the source, probes the output to confirm validity, and deletes only the new output on undo.
