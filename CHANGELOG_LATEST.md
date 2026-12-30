# MagpieCraft v0.14.2

Your catalogue and settings stay as they are.

## Fixed

- **It starts on every Windows 11 PC.** 0.14.1 and older need a Microsoft runtime file (`VCRUNTIME140.dll`) that
  a fresh Windows does not have, and stop with an error. 0.14.2 needs nothing extra. If an older version did not
  start for you, install this one over it.
- **No black console window** opens beside the app any more.
- **Uninstalling is complete.** The ffmpeg you can download in the video viewer stayed in the program folder. It
  now goes into the data folder.
- **Older subtitles** in Windows encoding show their accents and umlauts.
- **A small view no longer stops the app from starting.** With the zoom saved at about 60 percent it crashed at every
  start.
- **Renaming comics** keeps a year such as `(2020)` in the name.

## New

- **Library problems** can be saved as a table, and each one has an **Open folder** button.
- **The line at the bottom shows messages again**, such as where an export went.
- **Statistics** count decades and languages and list series with missing volumes.
- **Languages:** Spanish, French, Japanese, Korean and Chinese can be chosen; some texts are still English.
- **First start:** the buttons for adding a library are at the top of the welcome card.
- **Plex server:** the command line and AI assistants can ask a running Plex server for its libraries (read only).
- The installer asks you to close MagpieCraft when it is still running.

## Install

Windows 11: run `magpiecraft-0.14.2-setup.exe`. It needs no admin rights and adds a Start menu entry and an
uninstaller. There is also a portable zip, and the plain `.exe` files. `SHA256SUMS.txt` lists the checksums of
the programs. The files are not signed: if Windows shows a warning, choose "More info", then "Run anyway".

The owner's manual is attached as PDF (print, A5) and EPUB (phone, tablet, e-reader).

Full history: [CHANGELOG.md](https://github.com/sandraschi/magpiecraft/blob/main/CHANGELOG.md)
