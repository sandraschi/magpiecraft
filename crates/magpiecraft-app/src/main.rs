// No console window beside the app when it is started from the Start menu.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! MagpieCraft desktop app (L3, egui).
//!
//! Calls the L1 engine in-process: no sidecar, no localhost port, no JSON-RPC
//! between the window and the catalogue. `--smoke` runs the same code headless so
//! CI can prove the app opens a catalogue and browses it without a GPU.

/// English-as-key lookup into the embedded catalogs (`magpiecraft-core`).
/// Missing rows show English, never an error; feature work adds English
/// only, translations arrive as TSV data.
macro_rules! tl {
    ($loc:expr, $s:expr) => {
        magpiecraft_core::i18n::t($loc, $s)
    };
}

/// Plural lookup with English one|other forms.
macro_rules! tln {
    ($loc:expr, $one:expr, $other:expr, $n:expr) => {
        magpiecraft_core::i18n::trn($loc, $one, $other, $n)
    };
}

/// `{name}` template fill into the embedded catalogs (bidi-safe). Values are
/// copied because the lookup table only borrows them for the call.
macro_rules! tlf {
    ($loc:expr, $template:expr) => {
        magpiecraft_core::i18n::t($loc, $template)
    };
    ($loc:expr, $template:expr, $($name:expr => $value:expr),+ $(,)?) => {{
        let template: String = magpiecraft_core::i18n::t($loc, $template);
        let pairs: Vec<(String, String)> =
            vec![$(($name.to_string(), $value.to_string())),*];
        let args: Vec<(&str, &str)> = pairs
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        magpiecraft_core::i18n::fmt(&template, &args)
    }};
}

mod app;
mod audio;
mod chat;
mod covers;
mod epub_view;
mod ffmpeg_setup;
mod library;
mod onboard;
mod photo;
mod posters;
mod reader;
mod scrobble;
mod skins;
mod theme;
mod tree;
mod video;
mod video_audio;
mod viz_stream;

use clap::Parser;
use magpiecraft_core::{Catalog, Paths};

#[derive(Parser, Debug)]
#[command(
    name = "magpiecraft",
    version,
    about = "MagpieCraft: read and curate a collection you own"
)]
struct Cli {
    /// Open a catalogue at this home instead of the default.
    #[arg(long)]
    home: Option<String>,
    /// Start at one library or folder key.
    #[arg(long)]
    key: Option<String>,
    /// Start on a page: dashboard, browse, organise, stats, settings, help, onboarding, photo or video.
    #[arg(long, default_value = "dashboard")]
    page: String,
    /// Headless check: open the catalogue, browse, read one page list, exit.
    #[arg(long)]
    smoke: bool,
    /// Expand every library in the left tree (documentation captures).
    #[arg(long)]
    expand_tree: bool,
}

fn main() -> std::process::ExitCode {
    let cli = Cli::parse();
    // Install the translation catalogs before anything draws.
    magpiecraft_core::i18n::init();
    let paths = match cli.home.as_deref() {
        Some(home) => Paths::at(home),
        None => Paths::discover(),
    };
    if cli.smoke {
        return match smoke(paths, cli.key.as_deref()) {
            Ok(report) => {
                println!("{report}");
                std::process::ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("[magpiecraft] smoke failed: {e}");
                std::process::ExitCode::FAILURE
            }
        };
    }
    match app::run(paths, cli.key, &cli.page, cli.expand_tree) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("[magpiecraft] {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// Headless proof that the engine wiring the window uses actually works.
fn smoke(paths: Paths, key: Option<&str>) -> Result<serde_json::Value, String> {
    let catalog = Catalog::open(paths).map_err(|e| e.to_string())?;
    let libraries = catalog.libraries().map_err(|e| e.to_string())?;
    let browse = catalog.browse(key).map_err(|e| e.to_string())?;
    let first_item = browse.items.first().map(|i| i.key.clone());
    let pages = match &first_item {
        Some(k) => catalog.pages(k).ok(),
        None => None,
    };
    Ok(serde_json::json!({
        "ok": true,
        "smoke": "app",
        "version": magpiecraft_core::version(),
        "libraries": libraries.len(),
        "library_names": libraries.iter().map(|l| l.name.clone()).collect::<Vec<_>>(),
        "folders_on_screen": browse.total_folders,
        "items_on_screen": browse.total_items,
        "first_item": first_item,
        "first_item_pages": pages.map(|p| p.count),
        "crates": "core, store, scan, meta, health, tools, sources, comics, adapters, mcp, app",
    }))
}
