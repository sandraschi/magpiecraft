//! MagpieCraft core (L1).
//!
//! Holds the domain model, the catalogue engine over SQLite, cover rendering and
//! the command bus shared by the CLI, the MCP server and the desktop app. No UI,
//! no CLI parser, no MCP framing: those live in the L2 and L3 crates.

pub mod backup;
pub mod catalog;
pub mod classical;
pub mod command;
pub mod config;
pub mod cover;
pub mod drives;
pub mod enrichment;
pub mod error;
pub mod i18n;
pub mod images;
pub mod lifeboat;
pub mod llm;
pub mod model;
pub mod neardupe;
pub mod organise;
pub mod paths;
pub mod plex_source;
pub mod presets;
pub mod skills;
pub mod subs;
pub mod verify;

pub use catalog::{Catalog, SearchMode};
pub use classical::{parse_classical_filename, ClassicalInfo};
pub use command::{dispatch, Command};
pub use config::{load_settings, save_settings, Paths, Settings, SkinId};
pub use enrichment::{is_enrichment_stale, ItemEnrichmentSummary, DEFAULT_ENRICHMENT_STALE_DAYS};
pub use error::{MagpieError, MagpieResult};
pub use i18n::{fmt as ifmt, system_lang, t, trn, Lang};
pub use model::{
    BrowseView, Crumb, DriveView, DupGroupView, DuplicatesView, FolderView, HarvestReportView,
    HarvestRunView, HarvestStatusView, ItemKey, ItemView, Library, LibraryProblem,
    LibraryProblemsView, LibraryStatsView, MediaKind, MediaPillar, PageSetInfo, PosterStatsView,
    ProgressView, ScanItemReport, ScanReportView, SearchHit, SearchView, StatsView,
};

/// Re-exports so L2 and L3 do not need to depend on every leaf crate.
pub use magpiecraft_comics::{
    ContainerKind, Crop, FitMode, Helpers, PageSet, Reader, ReaderSettings, Slot, Step,
};
pub use magpiecraft_tools::{format_secs, Player, PlayerKind, Toolchain};

/// Version string used in status output and user agents.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
