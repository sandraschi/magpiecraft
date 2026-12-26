# Development

## Environment

- Rust 1.82 or newer, `cargo` on `PATH` (`$env:USERPROFILE\.cargo\bin`).
- Windows 11 is the primary target; the workspace is platform-neutral (std paths, no Win32 calls in
  the engine, `CREATE_NO_WINDOW` behind `cfg(windows)`).
- Optional: `ffprobe`, `7z`, `pdfcraft-cli` for the features that need them. Tests never require them.

Useful variables:

| Variable | Effect |
|---|---|
| `MAGPIECRAFT_HOME` | Catalogue, settings and caches live here instead of the default |
| `MAGPIECRAFT_FFPROBE` / `MAGPIECRAFT_7Z` / `MAGPIECRAFT_PDFCRAFT` | Explicit tool paths |
| `CARGO_TARGET_DIR` | Shared build directory, recommended across fleet Rust repos |

## Gates

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo run -q -p magpiecraft-app -- --smoke
```

Run `cargo test --workspace` before release; expect all tests green. Clippy and fmt must be clean with
the deny gates. Measured details and smoke/MCP probes: [BUILD_LOG.md](../BUILD_LOG.md).

Release checklist also includes:

- `magpiecraft.exe --smoke` exit 0
- MCP stdio: `initialize` -> `tools/list` -> one `tools/call` (see probe below)
- Organise round trip on a copy of a real folder when touching curation (plan, apply, undo)
- No reachable `todo!()` from entry points; unbuilt paths return `not_implemented` with a reason

Probe the MCP surface after any change to tools or the command bus:

```powershell
$exe = ".\target\debug\magpiecraft-mcp.exe"
@(
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}',
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}',
  '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"media_catalog","arguments":{"operation":"status"}}}'
) | & $exe mcp
```

Three responses, no log text on stdout.

## Screenshots and the UI without a human

Two scripts make the window verifiable by an agent. To refresh every PNG in the README
Preview section in one pass:

```powershell
cargo build --release -p magpiecraft-app -p magpiecraft-mcp
pwsh -File scripts/capture-readme-screenshots.ps1
```

That builds `data/demo-media/` (comics, video, audio, photos), registers four libraries in one
home, and sets `right_open: false` and `left_open: true`: pictures show a closed chat/metadata rail and an
open library tree. It hides a real Plex library from the run. Titles are public domain and every byte is
generated on the machine, so nothing is scanned or downloaded.

Individual captures:

```powershell
pwsh -File scripts/make-demo-libraries.ps1
magpiecraft-mcp --home data/demo-home library-add "Demo Comics" data/demo-media/comics --kind comics
# ... video, audio, photo libraries; then scan
cargo build --release -p magpiecraft-app
pwsh -File scripts/capture-window.ps1 -DataHome data/demo-home -Page browse -Key "lib:1|" -Name library-grid
pwsh -File scripts/capture-window.ps1 -DataHome data/demo-home -HideRail -ExpandTree -Page browse -Name library-grid
pwsh -File scripts/capture-window.ps1 -DataHome data/demo-home -Key "lib:1|Steamboat Willie/Steamboat Willie (1928).cbz" -Name reader-page
pwsh -File scripts/capture-window.ps1 -DataHome data/demo-home -Page photo -Key "lib:4|Steamboat Willie (1928) still 01.png" -Name photo-viewer
```

Skins are captured the same way, after switching the skin in that home (themes are per
settings file, so the demo home keeps whatever was set last):

```powershell
magpiecraft-mcp --home data/demo-home set-settings --skin neon-shelf
pwsh -File scripts/capture-window.ps1 -DataHome data/demo-home -Page browse -Key "lib:1|" -Name skins-neon-grid
magpiecraft-mcp --home data/demo-home set-settings --skin paper-library
pwsh -File scripts/capture-window.ps1 -DataHome data/demo-home -Page browse -Key "lib:1|Moby-Dick" -Name skins-paper-volumes
pwsh -File scripts/capture-window.ps1 -DataHome data/demo-home -Page settings -Name skins-settings
```

`capture-window.ps1` marks itself DPI aware first. Without that, `GetWindowRect` returns virtualised
coordinates, the bitmap is smaller than the window, and the capture is clipped: the layout looks broken
when it is not. It finds the window by title, captures with `PrintWindow` (which works for this wgpu
window), and falls back to a screen copy if the frame comes back dark.

The demo library is generated, never copyrighted, and `data/` is gitignored.

## Adding a kind or a preset

1. An extension family goes in `magpiecraft-scan::family_of` with its table.
2. Its kind mapping goes in `core::classify_item`, with a test in `catalog_tests.rs` covering every
   library kind it could appear in.
3. A naming preset is a pure function from `NamingInput` to a file name, with a golden test in
   `organise.rs`; it must return `None` when the name is already right and must never add a path
   separator.
4. If the kind needs a reader or a player, that belongs in another app; here it returns
   `no_pages_reason` with the name of the app to use.

## Tests

- Unit tests sit next to the code they cover (`#[cfg(test)] mod tests`), integration tests in
  `crates/magpiecraft-core/tests/`.
- Test modules opt out of the panic lints with an explicit attribute:
  `#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]`. Production code never does.
- Fixtures are generated. PNG pages come from `image`, CBZ archives from `zip`, folders from `std::fs`.
  Never commit a real page or cover.
- Tests never touch a real library: they use `Paths::at(temp)` or `MAGPIECRAFT_HOME`.
- On Windows, drop the `Catalog` before deleting its temp directory, or SQLite keeps the file locked
  and `remove_dir_all` fails with error 32.
- The reader's behaviour is locked by tests in `magpiecraft-comics/src/reader.rs`; see
  `docs/READER_PARITY.md` for the mapping from prototype scenario to test.

## Adding a capability

1. Add a `Command` variant in `magpiecraft-core/src/command.rs` with a stable id.
2. Implement it on `Catalog` in `catalog.rs`, returning typed views from `model.rs`.
3. Add the arm to `run()` in `command.rs`.
4. Expose it in the CLI (`magpiecraft-mcp/src/main.rs`) and, if it is an agent-facing read, in
   `tool.rs` with an `operation` value and a schema.
5. Add the button or menu item in the app if it belongs there.
6. Test it in `catalog_tests.rs`, and update `docs/TOOLS.md` and [FEATURE_MATRIX.md](FEATURE_MATRIX.md).

Never add a second path into the engine: the CLI, MCP and app must share the command.

## Style

- No `unwrap`, `expect`, `panic`, `todo!`, `unimplemented!` in production code.
- Treat all input as hostile: `get()` instead of indexing, `checked_*`/`saturating_*` for arithmetic,
  no byte slicing of strings.
- Errors carry a stable `error_type`. Messages are for humans and may change.
- UI strings are ASCII plus `° × · …`; the glyph test enforces it.
- Files stay under roughly 600 lines; split by concern rather than by line count.
- Comments explain why, not what. British spelling in prose, US spelling in identifiers.

## Known debt

| Item | Impact |
|---|---|
| `catalog.rs` is large (about 1,100 lines) | Split into `scan`, `browse`, `health` modules before it grows |
| Scan is single-threaded | Fine for 55 files; measure before a pool at Tier 2 |
| `Reader::step` half-page edge at the last page stays on the bottom half | Intentional; documented in the test |
| No `egui_kittest` snapshots | Tier 4; the reader maths are unit-tested instead |
| Covers are JPEG, not WebP | No WebP encoder in the stack; the difference is invisible at card size |
