//! Desktop shell: menu bar, search box, page routing, status bar, settings,
//! statistics, help and the add-library dialog.
//!
//! Pattern 2 of the fleet UI standard (viewport-centric craft workstation): the
//! top menu bar is File, Edit, View, Reading, Go, Window, Help; the middle is the
//! page; the bottom is a status bar. Every menu item calls the same engine the CLI
//! and MCP use, in process.

use crate::audio::{fmt_time, AudioPlayer};
use crate::chat::{ChatDock, ChatLine};
use crate::covers::CoverCache;
use crate::epub_view::EbookView;
use crate::library::{self, BrowseState, Nav, Selection};
use crate::onboard::OnboardState;
use crate::photo::PhotoView;
use crate::posters::PosterCache;
use crate::reader::{Action, ReaderView};
use crate::scrobble::{self, ActiveScrobble};
use crate::skins::{BackdropStyle, CardDecorStyle, SkinId, SkinPalette};
use crate::theme::{self, DashKpi, DashMediaPillar};
use crate::video::VideoView;
use magpiecraft_core::i18n::Lang;
use magpiecraft_core::llm::{DiscoveredModel, LlmConfig, LlmProvider};
use magpiecraft_core::{
    Catalog, HarvestStatusView, LibraryProblemsView, MediaKind, MediaPillar, Paths,
    PosterStatsView, Settings, StatsView,
};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, Receiver},
    Arc,
};
use std::time::{Duration, Instant};

const DRIVE_REPORT_STALE: Duration = Duration::from_secs(30 * 60);

/// Messages from the scan worker: progress about every 25 files, then done.
enum ScanMsg {
    Progress {
        library: String,
        done: usize,
        total: usize,
        current: String,
    },
    Done(String),
}

struct ScanProgressState {
    library: String,
    done: usize,
    total: usize,
    current: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Dashboard,
    Browse,
    Reader,
    Photo,
    Video,
    Ebook,
    Organise,
    Stats,
    Settings,
    Help,
    Onboarding,
}

/// Right-rail tab: chat or metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RightTab {
    Chat,
    Metadata,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dialog {
    None,
    AddLibrary,
    About,
    Shortcuts,
    Docs,
    Licences,
    Palette,
}

/// Help Center tabs. The Help menu opens each one directly; the order matches
/// the menu and the fleet Help content standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HelpTab {
    GettingStarted,
    Functions,
    Usage,
    Tips,
    Pitfalls,
    Planned,
    Skills,
    Docs,
}

impl HelpTab {
    const ALL: [Self; 8] = [
        Self::GettingStarted,
        Self::Functions,
        Self::Usage,
        Self::Tips,
        Self::Pitfalls,
        Self::Planned,
        Self::Skills,
        Self::Docs,
    ];

    fn label(self, loc: magpiecraft_core::i18n::Lang) -> String {
        match self {
            HelpTab::GettingStarted => magpiecraft_core::i18n::t(loc, "Get started"),
            HelpTab::Functions => magpiecraft_core::i18n::t(loc, "Functions"),
            HelpTab::Usage => magpiecraft_core::i18n::t(loc, "Usage"),
            HelpTab::Tips => magpiecraft_core::i18n::t(loc, "Tips and tricks"),
            HelpTab::Pitfalls => magpiecraft_core::i18n::t(loc, "Pitfalls and safety"),
            HelpTab::Planned => magpiecraft_core::i18n::t(loc, "Planned"),
            HelpTab::Skills => magpiecraft_core::i18n::t(loc, "Skills"),
            HelpTab::Docs => magpiecraft_core::i18n::t(loc, "Project files"),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Act {
    None,
    AddLibrary,
    ScanAll,
    ScanThis,
    ScanFull,
    Skin(SkinId),
    ZoomIn,
    ZoomOut,
    ZoomReset,
    TwoPages(bool),
    HalfPage(bool),
    Rtl,
    Offset(i32),
    SaveSettings,
    GoLibraries,
    BrowsePillar(MediaPillar),
    GoDashboard,
    GoBack,
    GoStats,
    GoSettings,
    GoHelp,
    GoOnboarding,
    OnboardRefresh,
    GoOrganise,
    ScanLibrary(String),
    BrowseLibrary(i64),
    GoSettingsLibraries,
    ShowLibraryProblems(String),
    ExportLibraryTsv(i64),
    ArmRemoveLibrary(String),
    ClearProblemsFilter,
    ExportProblemsTsv,
    RevealItem(String),
    CancelScan,
    RemoveLibrary(String),
    HelpTab(HelpTab),
    LlmDiscover,
    LlmProvider(LlmProvider),
    LlmUseModel(String),
    LlmSaveKey,
    LlmForgetKey,
    LlmTest,
    LlmSave,
    LlmClassifierProvider(LlmProvider),
    LlmClassifierClear,
    ToggleChat,
    ShowChat,
    ToggleMetadata,
    HideRail,
    OpenSelection,
    ChatSend,
    ChatClear,
    ChatPrompt,
    /// Open chat and send a one-shot user message (dashboard agent shortcuts).
    ChatAsk(String),
    CheckDrives,
    FocusProblem {
        key: String,
        title: String,
        subtitle: String,
    },
    ScanDrives,
    PosterSweep,
    Harvest(String),
    ProposeAdd {
        name: String,
        root: String,
        kind: String,
    },
    ProposeAddAll,
    ClassifyUnknowns,
    CancelClassify,
    PlanRename,
    ApplyPlan(String),
    UndoJournal(String),
    Dialog(Dialog),
    Refresh,
    Quit,
    ToggleFullscreen,
}

pub struct MagpieApp {
    catalog: Catalog,
    settings: Settings,
    page: Page,
    browse: BrowseState,
    browse_key: Option<String>,
    /// Single-click selection shown in metadata. Never opened
    /// implicitly: only double-click, Enter or an Open button follows it.
    selection: Option<Selection>,
    /// Hideable library tree on the left, with its filter/page/sort state.
    left_open: bool,
    left_width: f32,
    tree_ui: crate::tree::TreeUi,
    tree_browse_tx:
        Option<std::sync::mpsc::Sender<(String, Result<magpiecraft_core::BrowseView, String>)>>,
    tree_browse_rx: Option<Receiver<(String, Result<magpiecraft_core::BrowseView, String>)>>,
    /// Libraries list for the tree, refreshed with everything else.
    libraries: Vec<magpiecraft_core::Library>,
    /// Right rail visibility and tab. The rail shows chat or metadata.
    right_open: bool,
    right_tab: RightTab,
    right_width: f32,
    /// Metadata panel cache, rebuilt when the selection changes.
    inspect_key: Option<String>,
    inspect_title: String,
    inspect_sub: String,
    inspect_kind: String,
    inspect_description: String,
    inspect_rows: Vec<(String, String)>,
    inspect_sources: Vec<(String, String)>,
    covers: CoverCache,
    posters: PosterCache,
    /// In-app music player (rodio).
    audio: AudioPlayer,
    /// Loopback stream for Butterchurn URL sync while a track is playing.
    viz_stream: Option<crate::viz_stream::VizStream>,
    /// Slider drag position while scrubbing; None means follow the player.
    scrub_pos: Option<f32>,
    scrobble: Option<ActiveScrobble>,
    reader: Option<ReaderView>,
    photo: Option<PhotoView>,
    video: Option<VideoView>,
    ebook: Option<EbookView>,
    stats: Option<StatsView>,
    status: String,
    skin: SkinId,
    zoom: f32,
    /// The saved zoom is applied once the window has a size. Set earlier, egui scales
    /// its 10000 point placeholder and the first frame is too big for the GPU.
    zoom_pending: bool,
    /// Reader chromeless mode (F11): hides menu, search, status and side rails.
    reader_fullscreen: bool,
    dialog: Dialog,
    palette_filter: String,
    new_name: String,
    new_root: String,
    new_kind: String,
    new_mature: bool,
    search_query: String,
    scan_rx: Option<Receiver<ScanMsg>>,
    scan_cancel: Option<Arc<AtomicBool>>,
    scan_progress: Option<ScanProgressState>,
    focus_search_next: bool,
    organise: Option<OrganiseView>,
    /// Library name armed for removal. The row shows Confirm/Keep instead of
    /// removing on the first click.
    remove_armed: Option<String>,
    /// Last drive proposal scan (JSON value, never cached in the catalogue).
    drive_proposals: Option<Value>,
    drive_propose_busy: bool,
    drive_propose_rx: Option<Receiver<Value>>,
    /// Editable drive roots buffer (one per line). Saved explicitly.
    drive_roots_text: String,
    /// Per-row kind overrides when confirming proposals, by folder path.
    propose_kinds: std::collections::HashMap<String, String>,
    /// AI classification run over unknown proposals.
    classify_busy: bool,
    classify_rx: Option<Receiver<Vec<ClassifyHit>>>,
    classify_cancel: Option<magpiecraft_core::llm::Cancel>,
    /// Selected Help Center tab.
    help_tab: HelpTab,
    /// LLM provider state. The file is shared across craft apps; this is the
    /// in-memory copy, saved on every change.
    llm: LlmConfig,
    /// Last discovery result for the model picker.
    llm_models: Vec<DiscoveredModel>,
    llm_scan_error: Option<String>,
    llm_scanning: bool,
    llm_scan_rx: Option<Receiver<(Vec<DiscoveredModel>, Option<String>)>>,
    llm_testing: bool,
    llm_test_rx: Option<Receiver<Result<Value, String>>>,
    llm_test_out: Option<String>,
    /// BYOK field. Starts empty every launch; only non-empty entries are stored.
    llm_key_input: String,
    /// Chat dock state. The worker owns its catalogue handle.
    chat: ChatDock,
    /// Last drive health report (live probe, never cached in the catalogue).
    drive_report: Option<Value>,
    drive_report_at: Option<Instant>,
    drive_growth_notes: Vec<String>,
    drive_busy: bool,
    drive_rx: Option<Receiver<Value>>,
    /// Cached missing/unopened rows for the dashboard hygiene card.
    library_problems: LibraryProblemsView,
    /// When set, Organise and hygiene lists show only this library's missing rows.
    problems_library_filter: Option<String>,
    poster_stats: PosterStatsView,
    browse_toast: Option<String>,
    poster_sweep_busy: bool,
    poster_sweep_rx: Option<Receiver<Result<Value, String>>>,
    harvest_status: HarvestStatusView,
    harvest_busy: Option<String>,
    harvest_rx: Option<Receiver<Result<magpiecraft_core::HarvestReportView, String>>>,
    /// First-run onboarding probe (disks plus media apps).
    onboard: OnboardState,
}

/// The Organise page: what is uncertain, what is planned, what was applied.
#[derive(Default, Clone)]
struct OrganiseView {
    review: Vec<serde_json::Value>,
    plans: Vec<serde_json::Value>,
    journals: Vec<serde_json::Value>,
    message: String,
}

/// One AI-classified proposal, sent back from the worker thread.
struct ClassifyHit {
    path: String,
    kind: String,
    confidence: f32,
    reason: String,
}

pub fn run(
    paths: Paths,
    start_key: Option<String>,
    start_page: &str,
    expand_tree: bool,
) -> Result<(), String> {
    magpiecraft_tools::augment_path_for_media_tools();
    let catalog = Catalog::open(paths).map_err(|e| e.to_string())?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 860.0])
            .with_min_inner_size([900.0, 600.0])
            .with_title("MagpieCraft"),
        ..Default::default()
    };
    eframe::run_native(
        "MagpieCraft",
        options,
        Box::new(move |cc| {
            Ok(Box::new(MagpieApp::new(
                cc,
                catalog,
                start_key,
                start_page.to_string(),
                expand_tree,
            )))
        }),
    )
    .map_err(|e| e.to_string())
}

impl MagpieApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        catalog: Catalog,
        start_key: Option<String>,
        start_page: String,
        expand_tree: bool,
    ) -> Self {
        theme::apply_text_styles(&cc.egui_ctx);
        // Fonts before the first frame: without them a CJK or Cyrillic name
        // draws as boxes.
        craft_fonts::install(&cc.egui_ctx);
        let settings = catalog.settings().clone();
        let skin = SkinId::parse(&settings.skin).unwrap_or_default();
        let zoom = settings.zoom.clamp(0.6, 2.5);
        let volume = settings.volume;
        let left_open = settings.left_open;
        let left_width = settings.left_width.clamp(160.0, 520.0);
        let right_width = settings.right_width.clamp(220.0, 520.0);
        let right_open = settings.right_open;
        let rt = settings.right_tab.trim().to_ascii_lowercase();
        let right_tab = if rt == "metadata" || rt == "inspector" {
            RightTab::Metadata
        } else {
            RightTab::Chat
        };
        theme::apply_visuals(&cc.egui_ctx, &skin.palette());
        let mut app = MagpieApp {
            settings,
            page: Page::Dashboard,
            browse: BrowseState {
                browse: empty_browse(),
                filter: String::new(),
                year_filter: String::new(),
                series_filter: String::new(),
                tag_filter: String::new(),
                enrichment: std::collections::HashMap::new(),
                search: None,
                pillar_filter: None,
                continue_row: Vec::new(),
                load_error: None,
            },
            browse_key: start_key.clone(),
            selection: None,
            left_open,
            left_width,
            tree_ui: crate::tree::TreeUi::default(),
            tree_browse_tx: None,
            tree_browse_rx: None,
            libraries: Vec::new(),
            right_open,
            right_tab,
            right_width,
            inspect_key: None,
            inspect_title: String::new(),
            inspect_sub: String::new(),
            inspect_kind: String::new(),
            inspect_description: String::new(),
            inspect_rows: Vec::new(),
            inspect_sources: Vec::new(),
            covers: CoverCache::new(),
            posters: PosterCache::new(catalog.paths().clone()),
            audio: AudioPlayer::new(volume),
            viz_stream: None,
            scrub_pos: None,
            scrobble: None,
            reader: None,
            photo: None,
            video: None,
            ebook: None,
            stats: None,
            status: String::new(),
            skin,
            zoom,
            zoom_pending: true,
            reader_fullscreen: false,
            dialog: Dialog::None,
            palette_filter: String::new(),
            new_name: String::new(),
            new_root: String::new(),
            new_kind: "comics".to_string(),
            new_mature: false,
            search_query: String::new(),
            scan_rx: None,
            scan_cancel: None,
            scan_progress: None,
            focus_search_next: false,
            organise: None,
            remove_armed: None,
            drive_proposals: None,
            drive_propose_busy: false,
            drive_propose_rx: None,
            propose_kinds: std::collections::HashMap::new(),
            classify_busy: false,
            classify_rx: None,
            classify_cancel: None,
            drive_roots_text: String::new(),
            help_tab: HelpTab::GettingStarted,
            llm: magpiecraft_core::llm::load_config(),
            llm_models: Vec::new(),
            llm_scan_error: None,
            llm_scanning: false,
            llm_scan_rx: None,
            llm_testing: false,
            llm_test_rx: None,
            llm_test_out: None,
            llm_key_input: String::new(),
            chat: ChatDock::new(),
            drive_report: None,
            drive_report_at: None,
            drive_growth_notes: Vec::new(),
            drive_busy: false,
            drive_rx: None,
            library_problems: LibraryProblemsView::default(),
            problems_library_filter: None,
            poster_stats: PosterStatsView::default(),
            browse_toast: None,
            poster_sweep_busy: false,
            poster_sweep_rx: None,
            harvest_status: HarvestStatusView::default(),
            harvest_busy: None,
            harvest_rx: None,
            onboard: OnboardState::new(),
            catalog,
        };
        app.refresh();
        app.refresh_organise();
        app.drive_roots_text = app.settings.drive_roots.join("\n");
        match start_page.as_str() {
            "organise" => {
                app.refresh_organise();
                app.page = Page::Organise;
            }
            "browse" => {
                app.browse_key = None;
                app.page = Page::Browse;
            }
            "dashboard" => {}
            "stats" => {
                app.stats = app.catalog.stats().ok();
                app.page = Page::Stats;
            }
            "settings" => app.page = Page::Settings,
            "help" => app.page = Page::Help,
            "onboarding" => {
                app.page = Page::Onboarding;
                app.onboard.start(app.catalog.paths().clone());
            }
            _ => {}
        }
        if app.page == Page::Dashboard && app.libraries.is_empty() {
            app.page = Page::Onboarding;
            app.onboard.start(app.catalog.paths().clone());
        }
        if expand_tree {
            crate::tree::expand_all_libraries(&mut app.tree_ui, &app.libraries);
        }
        if let Some(key) = start_key {
            if start_page == "photo" {
                app.browse_key = Some(parent_browse_key_for_item(&key));
                let (loaded, _) = BrowseState::load(&mut app.catalog, app.browse_key.clone());
                app.browse = loaded;
                app.open_photo(&key, false);
            } else if start_page == "video" {
                app.browse_key = Some(parent_browse_key_for_item(&key));
                let (loaded, _) = BrowseState::load(&mut app.catalog, app.browse_key.clone());
                app.browse = loaded;
                app.open_video(&key);
            } else if key.starts_with("lib:") {
                app.reader = Some(ReaderView::open(&mut app.catalog, &key));
                if app.reader.as_ref().map(|r| r.count()).unwrap_or(0) > 0 {
                    app.page = Page::Reader;
                }
            }
        }
        app
    }

    fn palette(&self) -> SkinPalette {
        let mut p = self.skin.palette();
        if let Some(d) = CardDecorStyle::parse(&self.settings.card_decor) {
            p.decor = d;
        }
        if let Some(b) = BackdropStyle::parse(&self.settings.backdrop) {
            p.backdrop = b;
        }
        p
    }

    fn locale(&self) -> Lang {
        // `auto` follows the OS preferred language; anything unready falls
        // back to English, never to a guess.
        match self.settings.locale.trim().to_ascii_lowercase().as_str() {
            "auto" | "" => magpiecraft_core::i18n::system_lang(),
            other => Lang::from_code(other),
        }
    }

    fn toggle_reader_fullscreen(&mut self, ctx: &egui::Context) {
        self.reader_fullscreen = !self.reader_fullscreen;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.reader_fullscreen));
    }

    /// User-tuned decor on top of the skin, from Settings.
    fn decor(&self) -> theme::DecorOpts {
        theme::DecorOpts {
            border_width: self.settings.border_width,
            backdrop_amount: self.settings.backdrop_amount,
        }
    }

    fn set_skin(&mut self, skin: SkinId) {
        self.skin = skin;
        self.settings.skin = skin.id().to_string();
        self.settings.card_decor = skin.recommended_decor().id().to_string();
        self.settings.backdrop = skin.recommended_backdrop().id().to_string();
        self.settings.theme = if skin.palette().is_light {
            "light"
        } else {
            "dark"
        }
        .to_string();
        self.save_settings();
    }

    fn reload_browse_grid(&mut self) {
        let (loaded, error) = BrowseState::load(&mut self.catalog, self.browse_key.clone());
        self.browse.browse = loaded.browse;
        self.browse.continue_row = loaded.continue_row;
        self.browse.load_error = loaded.load_error;
        if let Some(e) = error {
            self.status = e;
        }
    }

    fn open_library_browse(&mut self, library_id: i64) {
        let Some(lib) = self.libraries.iter().find(|l| l.id == library_id) else {
            self.status = format!("library id {library_id} not found");
            return;
        };
        self.open_browse_at(
            Some(lib.key.clone()),
            Selection {
                open: library::SelOpen::Folder,
                key: lib.key.clone(),
                title: lib.name.clone(),
                subtitle: lib.kind.as_str().to_string(),
                library: Some(lib.name.clone()),
            },
        );
    }

    /// Navigate from the tree or breadcrumbs: always leave the dashboard and show the grid.
    fn open_browse_at(&mut self, key: Option<String>, select: Selection) {
        self.browse_key = key;
        self.browse.search = None;
        self.browse.pillar_filter = None;
        self.browse.filter.clear();
        self.selection = Some(select);
        self.page = Page::Browse;
        self.right_open = true;
        self.right_tab = RightTab::Metadata;
        self.reload_browse_grid();
    }

    fn refresh(&mut self) {
        let search = self.browse.search.clone();
        let pillar = self.browse.pillar_filter;
        let filter = self.browse.filter.clone();
        self.reload_browse_grid();
        self.browse.search = search;
        self.browse.pillar_filter = pillar;
        self.browse.filter = filter;
        self.stats = self.catalog.stats().ok();
        self.library_problems = self.catalog.library_problems(200).unwrap_or_default();
        self.poster_stats = self.catalog.poster_stats().unwrap_or_default();
        self.harvest_status = self.catalog.harvest_status().unwrap_or_default();
        self.libraries = self.catalog.libraries().unwrap_or_default();
        self.tree_ui.kids.clear();
        self.tree_ui.errors.clear();
        self.tree_ui.browse_pending.clear();
    }

    fn open_reader(&mut self, key: String) {
        self.reader = Some(ReaderView::open(&mut self.catalog, &key));
        self.photo = None;
        self.video = None;
        self.ebook = None;
        self.page = Page::Reader;
    }

    fn open_ebook(&mut self, key: &str) {
        self.ebook = Some(EbookView::open(&self.catalog, key));
        self.reader = None;
        self.photo = None;
        self.video = None;
        self.audio.stop();
        self.page = Page::Ebook;
        self.status = "Book: Left/Right chapter, Esc back, F11 fullscreen".to_string();
    }

    fn open_video(&mut self, key: &str) {
        let start = match self.catalog.item(key) {
            Ok(item) => item
                .progress
                .as_ref()
                .and_then(|p| p.position_secs)
                .map(|s| u64::try_from(s.max(0)).unwrap_or(0))
                .unwrap_or(0),
            Err(_) => 0,
        };
        self.audio.stop();
        let loc = self.locale();
        self.video = Some(VideoView::open(
            &self.catalog,
            key,
            start,
            self.settings.volume,
            loc,
        ));
        self.reader = None;
        self.photo = None;
        self.ebook = None;
        self.page = Page::Video;
        self.status =
            "Video: Space play/pause, timeline slider, Left/Right 6 s seek, < back or Esc, F11 fullscreen"
                .to_string();
    }

    fn persist_video_position(&mut self) {
        let Some(view) = self.video.as_ref() else {
            return;
        };
        let secs = view.position_secs();
        let pos = u64::try_from(secs.max(0.0) as i64).unwrap_or(0);
        if let Err(e) = self.catalog.set_position(view.key(), pos) {
            self.status = format!("could not save position: {e}");
        }
    }

    fn open_photo(&mut self, key: &str, autoplay: bool) {
        let keys =
            library::photo_slideshow_keys(&self.browse, &self.catalog, &self.settings.browse_sort);
        self.photo = Some(PhotoView::open_slideshow(
            &self.catalog,
            key,
            keys,
            autoplay,
        ));
        self.reader = None;
        self.video = None;
        self.ebook = None;
        self.page = Page::Photo;
        self.status = if autoplay {
            "Slideshow: Space pause, arrows or side-click for prev/next, Esc back".to_string()
        } else {
            "Photo viewer: wheel zoom, arrows prev/next, F11 fullscreen, Esc back".to_string()
        };
    }

    /// Play a music track in the app instead of handing it to a player.
    /// Unsupported containers and a missing audio device report a reason in
    /// the status bar and never open anything.
    fn play_audio(&mut self, key: &str) {
        let item = match self.catalog.item(key) {
            Ok(item) => item,
            Err(e) => {
                self.status = format!("cannot play: {e}");
                return;
            }
        };
        if !AudioPlayer::is_supported_name(&item.title)
            && !AudioPlayer::is_supported_name(&item.key)
        {
            self.status = format!(
                "cannot play: {} needs an mp3, flac, ogg or wav file",
                item.title
            );
            return;
        }
        let path = match self.catalog.item_file(key) {
            Ok(path) => path,
            Err(e) => {
                self.status = format!("cannot play: {e}");
                return;
            }
        };
        let start = item
            .progress
            .as_ref()
            .and_then(|p| p.position_secs)
            .map(|s| u64::try_from(s.max(0)).unwrap_or(0))
            .unwrap_or(0);
        let title = if item.library.is_empty() {
            item.title.clone()
        } else {
            format!("{}  ({})", item.title, item.library)
        };
        self.audio.play(
            self.catalog.tools(),
            &self.catalog.paths().covers_dir().to_path_buf(),
            &path,
            &title,
            Duration::from_secs(start),
        );
        if let Some(message) = self.audio.take_error() {
            self.status = format!("cannot play: {message}");
        } else {
            self.status = format!("playing {title}");
            self.scrub_pos = None;
            self.begin_scrobble(&item);
        }
    }

    fn scrobble_ready(&self) -> bool {
        self.settings.scrobble_enabled
            && !self.settings.lastfm_session_key.is_empty()
            && !self.settings.lastfm_username.is_empty()
            && scrobble::api_credentials().is_some()
    }

    fn begin_scrobble(&mut self, item: &magpiecraft_core::ItemView) {
        if !self.scrobble_ready() {
            self.scrobble = None;
            return;
        }
        let meta = scrobble::meta_from_item(item, &self.catalog);
        scrobble::spawn_now_playing(
            &self.settings.lastfm_username,
            &self.settings.lastfm_session_key,
            &meta,
        );
        let mut active = ActiveScrobble::new(meta);
        active.now_playing_sent = true;
        self.scrobble = Some(active);
    }

    fn try_scrobble(&mut self, elapsed: std::time::Duration, total: Option<std::time::Duration>) {
        if !self.scrobble_ready() {
            return;
        }
        let Some(active) = self.scrobble.as_mut() else {
            return;
        };
        if active.scrobbled || !scrobble::should_scrobble(elapsed, total) {
            return;
        }
        let user = self.settings.lastfm_username.clone();
        let sk = self.settings.lastfm_session_key.clone();
        let meta = active.meta.clone();
        let ts = active.started_unix;
        active.scrobbled = true;
        scrobble::spawn_scrobble(&user, &sk, &meta, ts);
    }

    fn end_scrobble(&mut self, elapsed: std::time::Duration, total: Option<std::time::Duration>) {
        self.try_scrobble(elapsed, total);
        self.scrobble = None;
    }

    fn viz_stream_port(&mut self, track: std::path::PathBuf) -> Result<u16, String> {
        if let Some(s) = &mut self.viz_stream {
            s.set_path(track);
            return Ok(s.port());
        }
        let s = crate::viz_stream::VizStream::serve(track)?;
        let port = s.port();
        self.viz_stream = Some(s);
        Ok(port)
    }

    fn http_base_reachable(base: &str) -> bool {
        let trimmed = base.trim().trim_end_matches('/');
        if trimmed.is_empty() {
            return false;
        }
        let hostport = trimmed
            .strip_prefix("http://")
            .or_else(|| trimmed.strip_prefix("https://"))
            .unwrap_or(trimmed);
        let (host, port) = match hostport.rsplit_once(':') {
            Some((h, p)) => (h, p.parse::<u16>().unwrap_or(80)),
            None => (hostport, 80u16),
        };
        let addr = format!("{host}:{port}");
        let Ok(sock) = addr.parse::<std::net::SocketAddr>() else {
            return false;
        };
        std::net::TcpStream::connect_timeout(&sock, Duration::from_millis(400)).is_ok()
    }

    /// Built-in WebGL visualizer on loopback; optional butterchurn-mcp when installed and reachable.
    fn open_audio_visualizer(&mut self) {
        let Some(path) = self.audio.current_path().map(std::path::Path::to_path_buf) else {
            return;
        };
        let pos_secs = self.audio.position().as_secs();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let desktop = ext == "wma";
        let port = match self.viz_stream_port(path) {
            Ok(p) => p,
            Err(e) => {
                self.status = format!("visualizer: {e}");
                return;
            }
        };
        let scene_norm =
            crate::viz_stream::normalize_builtin_scene(self.settings.visualizer_scene.trim());
        let builtin =
            crate::viz_stream::builtin_visualizer_url(port, pos_secs, desktop, scene_norm);

        let external = magpiecraft_core::config::butterchurn_visualizer_web_base(
            &self.settings.butterchurn_web_url,
        );
        let engine = self.settings.visualizer_engine.trim();
        let scene = self.settings.visualizer_scene.trim();
        let external_up = !external.is_empty() && Self::http_base_reachable(&external);
        let engine_q = if engine == "butterchurn" {
            "engine=butterchurn".to_string()
        } else {
            let scene_id = if scene.is_empty() {
                crate::viz_stream::BUILTIN_SCENE_DEFAULT
            } else {
                scene
            };
            let scene_enc = crate::viz_stream::pct_encode_query(scene_id);
            format!("engine=shader&scene={scene_enc}")
        };

        let used_builtin = !external_up;
        let url = if external_up {
            if desktop {
                format!("{external}/visualizer?{engine_q}&audio=desktop")
            } else {
                let stream = format!("http://127.0.0.1:{port}/now-playing");
                let enc = crate::viz_stream::pct_encode_query(&stream);
                format!("{external}/visualizer?{engine_q}&audio=url&audioUrl={enc}&t={pos_secs}")
            }
        } else {
            builtin
        };

        self.audio.pause();
        match magpiecraft_tools::open_url(&url) {
            Ok(()) => {
                self.status = if used_builtin {
                    if desktop {
                        "Built-in visualizer: share desktop audio in the browser".to_string()
                    } else if engine == "butterchurn" && !external.is_empty() {
                        "Built-in visualizer (butterchurn-mcp not reachable on that URL)"
                            .to_string()
                    } else {
                        "Built-in visualizer in browser (paused here; browser plays the track)"
                            .to_string()
                    }
                } else if desktop {
                    "Visualizer: share desktop audio in the browser to match this track".to_string()
                } else {
                    "Visualizer in browser (paused here; browser plays the same file)".to_string()
                };
            }
            Err(e) => self.status = format!("visualizer: {e}"),
        }
    }

    /// Follow one navigation action from the grid, the tree, the search
    /// results or the Enter key. Selection never opens on its own; only this
    /// path and double-click do.
    fn follow_nav(&mut self, nav: Nav) {
        let loc = self.locale();
        match nav {
            Nav::Open(key) => {
                self.browse.search = None;
                self.browse.pillar_filter = None;
                self.browse.filter.clear();
                self.browse_key = key;
                self.page = Page::Browse;
                self.reload_browse_grid();
            }
            Nav::Read(key) => self.open_reader(key),
            Nav::Launch(key) => {
                let kind = self
                    .catalog
                    .item(&key)
                    .map(|i| i.kind)
                    .unwrap_or(MediaKind::Other);
                if kind.is_comicish() {
                    self.open_reader(key);
                } else if kind == MediaKind::Photo {
                    self.open_photo(&key, false);
                } else if kind == MediaKind::Video {
                    self.open_video(&key);
                } else if kind == MediaKind::Ebook {
                    match self.catalog.item(&key) {
                        Ok(item) => {
                            if magpiecraft_core::catalog::ebook_opens_in_app_viewer(&item) {
                                self.open_ebook(&key);
                            } else {
                                match self.catalog.open_item(&key) {
                                    Ok(report) => {
                                        let player = report["player"].as_str().unwrap_or("handler");
                                        self.status =
                                            tlf!(loc, "opened in {player}", "player" => player);
                                        self.refresh();
                                    }
                                    Err(e) => {
                                        self.status = tlf!(loc, "cannot open: {err}", "err" => e.to_string().as_str())
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            self.status =
                                tlf!(loc, "cannot open: {err}", "err" => e.to_string().as_str())
                        }
                    }
                } else if kind == MediaKind::Audio {
                    self.play_audio(&key);
                } else {
                    match self.catalog.open_item(&key) {
                        Ok(report) => {
                            let player = report["player"].as_str().unwrap_or("player");
                            let start = report["start_secs"].as_i64().unwrap_or(0);
                            let position =
                                magpiecraft_core::format_secs(u64::try_from(start).unwrap_or(0));
                            self.status = if start > 0 {
                                tlf!(loc, "opened in {player} at {position}", "player" => player, "position" => position.as_str())
                            } else {
                                tlf!(loc, "opened in {player}", "player" => player)
                            };
                            self.refresh();
                        }
                        Err(e) => {
                            self.status =
                                tlf!(loc, "cannot open: {err}", "err" => e.to_string().as_str())
                        }
                    }
                }
            }
            Nav::PhotoSlideshow { key, autoplay } => {
                self.open_photo(&key, autoplay);
            }
            Nav::Select(sel) => {
                self.selection = Some(sel);
                // Single click shows the metadata in the right sidebar, so
                // make sure the rail is visible on the metadata tab. This
                // stays session-local; the persisted choice is only changed
                // by an explicit toggle.
                self.right_open = true;
                self.right_tab = RightTab::Metadata;
            }
            Nav::None => {}
        }
    }

    /// Watch the music player: surface errors, notice the natural end of a
    /// track, and repaint while sound is playing so the position stays live.
    fn poll_audio(&mut self, ctx: &egui::Context) {
        if let Some(message) = self.audio.take_error() {
            self.status = format!("cannot play: {message}");
        }
        if self.audio.finished() {
            let title = self
                .audio
                .current()
                .map(|t| t.title.clone())
                .unwrap_or_default();
            let pos = self.audio.position();
            let total = self.audio.duration();
            self.end_scrobble(pos, total);
            self.audio.stop();
            self.scrub_pos = None;
            if !title.is_empty() {
                self.status = format!("finished {title}");
            }
        } else if self.audio.current().is_some() {
            let pos = self.audio.position();
            let total = self.audio.duration();
            self.try_scrobble(pos, total);
            ctx.request_repaint();
        }
    }

    /// Open whatever is currently selected (Enter key).
    fn open_selected(&mut self) {
        let nav = match self.selection.clone() {
            Some(sel) => match sel.open {
                library::SelOpen::Folder => Nav::Open(Some(sel.key)),
                library::SelOpen::Read => Nav::Read(sel.key),
                library::SelOpen::Launch => Nav::Launch(sel.key),
            },
            None => Nav::None,
        };
        self.follow_nav(nav);
    }

    /// Poll the LLM worker threads. Blocking provider calls run on spawned
    /// threads; this drains their channels every frame and repaints while busy.
    fn poll_llm(&mut self, ctx: &egui::Context) {
        let mut busy = false;
        if let Some(rx) = &self.llm_scan_rx {
            match rx.try_recv() {
                Ok((models, error)) => {
                    self.llm_models = models;
                    self.llm_scan_error = error;
                    self.llm_scanning = false;
                    self.llm_scan_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => busy = true,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.llm_scan_error = Some("discovery thread stopped".to_string());
                    self.llm_scanning = false;
                    self.llm_scan_rx = None;
                }
            }
        }
        if let Some(rx) = &self.llm_test_rx {
            match rx.try_recv() {
                Ok(result) => {
                    self.llm_test_out = Some(match result {
                        Ok(value) => format!(
                            "ok in {} ms: {}",
                            value.get("ms").and_then(Value::as_u64).unwrap_or(0),
                            value.get("reply").and_then(Value::as_str).unwrap_or("")
                        ),
                        Err(e) => format!("test failed: {e}"),
                    });
                    self.llm_testing = false;
                    self.llm_test_rx = None;
                    self.refresh_llm();
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => busy = true,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.llm_test_out = Some("test thread stopped".to_string());
                    self.llm_testing = false;
                    self.llm_test_rx = None;
                }
            }
        }
        if busy {
            ctx.request_repaint();
        }
    }

    /// Re-read the shared LLM config (CLI/MCP edits show up live).
    fn refresh_llm(&mut self) {
        self.llm = magpiecraft_core::llm::load_config();
    }

    fn persist_llm(&mut self, message: &str) {
        match magpiecraft_core::llm::save_config(&self.llm) {
            Ok(()) => self.status = message.to_string(),
            Err(e) => self.status = format!("LLM settings not saved: {e}"),
        }
    }

    /// Probe the configured provider on a worker thread. Never blocks the UI.
    fn start_discover(&mut self) {
        if self.llm_scanning {
            return;
        }
        let config = self.llm.clone();
        let (tx, rx) = channel::<(Vec<DiscoveredModel>, Option<String>)>();
        self.llm_scan_rx = Some(rx);
        self.llm_scanning = true;
        self.llm_scan_error = None;
        std::thread::Builder::new()
            .name("magpie-llm-scan".to_string())
            .spawn(move || {
                let out = magpiecraft_core::llm::discover_models(&config);
                let _ = tx.send(out);
            })
            .ok();
    }

    /// A provider switch starts with an empty model: no blind defaults.
    fn set_llm_provider(&mut self, provider: LlmProvider) {
        self.llm.provider = provider.id().to_string();
        self.llm.model.clear();
        self.llm_models.clear();
        self.llm_key_input.clear();
        self.llm_test_out = None;
        self.persist_llm("provider switched: pick an installed model");
    }

    /// A classifier override starts with an empty model: no blind defaults.
    /// Clearing both fields returns to following the chat pair.
    fn set_llm_classifier_provider(&mut self, provider: LlmProvider) {
        self.llm.classify_provider = provider.id().to_string();
        self.llm.classify_model.clear();
        self.persist_llm("classifier override set: pick a model for it");
    }

    /// Persist the pick through the bus (Ollama also switches VRAM) and
    /// re-read the shared file.
    fn use_llm_model(&mut self, model: String) {
        use magpiecraft_core::command::{dispatch, Command};
        let out = dispatch(
            &mut self.catalog,
            Command::LlmSelect {
                provider: self.llm.provider.clone(),
                model,
                slot: None,
            },
        );
        if out.get("ok").and_then(Value::as_bool) == Some(true) {
            self.status = format!(
                "LLM is now {} {}",
                out.get("provider").and_then(Value::as_str).unwrap_or(""),
                out.get("model").and_then(Value::as_str).unwrap_or("")
            );
        } else {
            self.status = format!(
                "LLM select failed: {}",
                out.get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
            );
        }
        self.refresh_llm();
    }

    /// Store the BYOK field, or forget the stored key. Empty keeps storage.
    fn save_llm_key(&mut self, forget: bool) {
        use magpiecraft_core::command::{dispatch, Command};
        let key = self.llm_key_input.trim().to_string();
        if key.is_empty() && !forget {
            self.status = "type a key first, or Forget to clear the stored one".to_string();
            return;
        }
        let out = dispatch(
            &mut self.catalog,
            Command::LlmSetKey {
                provider: self.llm.provider.clone(),
                api_key: key,
                clear: forget,
            },
        );
        self.llm_key_input.clear();
        self.status = if out.get("ok").and_then(Value::as_bool) == Some(true) {
            "key stored (presence only from here on)".to_string()
        } else {
            format!(
                "key not stored: {}",
                out.get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
            )
        };
        self.refresh_llm();
    }

    /// One live completion on a worker thread; the UI never waits on it.
    fn start_llm_test(&mut self) {
        if self.llm_testing {
            return;
        }
        let config = self.llm.clone();
        let (tx, rx) = channel::<Result<Value, String>>();
        self.llm_test_rx = Some(rx);
        self.llm_testing = true;
        self.llm_test_out = None;
        std::thread::Builder::new()
            .name("magpie-llm-test".to_string())
            .spawn(move || {
                let out = magpiecraft_core::llm::test_completion(&config, None)
                    .map_err(|e| e.to_string());
                let _ = tx.send(out);
            })
            .ok();
    }

    /// What the chat sees: the open reader position or the browse spot.
    fn chat_selection(&self) -> Value {
        if let Some(reader) = &self.reader {
            json!({
                "view": "reader",
                "key": reader.key(),
                "page": reader.page(),
                "count": reader.count(),
            })
        } else {
            json!({
                "view": "browse",
                "library": self.browse.browse.library,
                "key": self.browse_key,
                "filter": self.browse.filter,
            })
        }
    }

    /// Live catalogue status for the chat preprompt, truncated by the worker.
    fn chat_status(&mut self) -> Value {
        use magpiecraft_core::command::{dispatch, Command};
        dispatch(&mut self.catalog, Command::Status)
    }

    /// Send the chat input on a worker thread. Never blocks the UI.
    fn send_chat(&mut self) {
        // Sending always reveals the rail on the Chat tab.
        self.right_open = true;
        self.right_tab = RightTab::Chat;
        let status = self.chat_status();
        let selection = self.chat_selection();
        let paths = self.catalog.paths().clone();
        let config = self.llm.clone();
        let loc = self.locale();
        self.chat.send(&config, 10, status, selection, paths, loc);
    }

    /// Probe the physical disks on a worker thread. A sick drive must never
    /// freeze the window.
    fn start_drive_check(&mut self) {
        if self.drive_busy {
            return;
        }
        let paths = self.catalog.paths().clone();
        let (tx, rx) = channel::<Value>();
        self.drive_rx = Some(rx);
        self.drive_busy = true;
        std::thread::Builder::new()
            .name("magpie-drives".to_string())
            .spawn(move || {
                let report = match Catalog::open(paths) {
                    Ok(mut catalog) => {
                        use magpiecraft_core::command::{dispatch, Command};
                        dispatch(&mut catalog, Command::DriveHealth)
                    }
                    Err(e) => json!({"ok": false, "error": e.to_string()}),
                };
                let _ = tx.send(report);
            })
            .ok();
    }

    /// Poll the drive worker. Call every frame; repaints while busy.
    /// Propose libraries from the drive roots on a worker thread. Nothing is
    /// created; confirming a proposal adds a real library.
    fn start_propose(&mut self) {
        if self.drive_propose_busy {
            return;
        }
        let paths = self.catalog.paths().clone();
        let (tx, rx) = channel::<Value>();
        self.drive_propose_rx = Some(rx);
        self.drive_propose_busy = true;
        self.propose_kinds.clear();
        std::thread::Builder::new()
            .name("magpie-propose".to_string())
            .spawn(move || {
                let report = match Catalog::open(paths) {
                    Ok(mut catalog) => {
                        use magpiecraft_core::command::{dispatch, Command};
                        dispatch(
                            &mut catalog,
                            Command::ProposeLibraries {
                                roots: None,
                                media_folder: None,
                            },
                        )
                    }
                    Err(e) => json!({"ok": false, "error": e.to_string()}),
                };
                let _ = tx.send(report);
            })
            .ok();
    }

    /// Poll the proposal worker. Call every frame; repaints while busy.
    fn poll_propose(&mut self, ctx: &egui::Context) {
        let mut busy = false;
        if let Some(rx) = &self.drive_propose_rx {
            match rx.try_recv() {
                Ok(report) => {
                    self.drive_proposals = Some(report);
                    self.drive_propose_busy = false;
                    self.drive_propose_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => busy = true,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.status = "proposal scan stopped unexpectedly".to_string();
                    self.drive_propose_busy = false;
                    self.drive_propose_rx = None;
                }
            }
        }
        if busy {
            ctx.request_repaint();
        }
    }

    /// Classify the unknown proposals with the effective classifier pair on
    /// a worker thread. Caps at 50 folders per run; results merge back into
    /// the proposal list for user review, never auto-confirm.
    fn start_classify(&mut self) {
        if self.classify_busy {
            return;
        }
        let Some(report) = self.drive_proposals.clone() else {
            return;
        };
        let unknowns: Vec<(String, String, Vec<String>)> = report
            .get("proposals")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|p| {
                p.get("kind")
                    .and_then(Value::as_str)
                    .is_none_or(|k| k == "unknown" || k.trim().is_empty())
            })
            .take(50)
            .filter_map(|p| {
                let path = p.get("path")?.as_str()?.to_string();
                if self.propose_kinds.contains_key(&path) {
                    return None;
                }
                let name = p.get("name")?.as_str().unwrap_or("?").to_string();
                let samples = p
                    .get("samples")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect();
                Some((path, name, samples))
            })
            .collect();
        if unknowns.is_empty() {
            self.status = "nothing unknown left to classify".to_string();
            return;
        }
        let config = self.llm.clone();
        let (tx, rx) = channel::<Vec<ClassifyHit>>();
        self.classify_rx = Some(rx);
        self.classify_busy = true;
        let cancel = magpiecraft_core::llm::Cancel::new();
        self.classify_cancel = Some(cancel.clone());
        std::thread::Builder::new()
            .name("magpie-classify".to_string())
            .spawn(move || {
                let mut hits = Vec::new();
                for (path, name, samples) in unknowns {
                    if cancel.is_cancelled() {
                        break;
                    }
                    match magpiecraft_core::llm::classify_folder_ai(
                        &config, &name, &samples, &cancel,
                    ) {
                        Ok((kind, confidence, reason)) => hits.push(ClassifyHit {
                            path,
                            kind,
                            confidence,
                            reason,
                        }),
                        Err(e) => hits.push(ClassifyHit {
                            path,
                            kind: "unknown".to_string(),
                            confidence: 0.0,
                            reason: format!("AI failed: {e}"),
                        }),
                    }
                }
                let _ = tx.send(hits);
            })
            .ok();
    }

    /// Merge classifier results into the proposal list. A hit only fills an
    /// unknown row; user overrides in propose_kinds always win.
    fn poll_classify(&mut self, ctx: &egui::Context) {
        let mut busy = false;
        if let Some(rx) = &self.classify_rx {
            match rx.try_recv() {
                Ok(hits) => {
                    if let Some(report) = self.drive_proposals.as_mut() {
                        if let Some(list) =
                            report.get_mut("proposals").and_then(Value::as_array_mut)
                        {
                            for item in list.iter_mut() {
                                let Some(path) =
                                    item.get("path").and_then(Value::as_str).map(str::to_string)
                                else {
                                    continue;
                                };
                                if self.propose_kinds.contains_key(&path) {
                                    continue;
                                }
                                if let Some(hit) = hits.iter().find(|h| h.path == path) {
                                    if let Some(obj) = item.as_object_mut() {
                                        obj.insert(
                                            "kind".to_string(),
                                            Value::String(hit.kind.clone()),
                                        );
                                        obj.insert(
                                            "confidence".to_string(),
                                            Value::from(hit.confidence),
                                        );
                                        obj.insert(
                                            "reason".to_string(),
                                            Value::String(format!("AI: {}", hit.reason)),
                                        );
                                    }
                                }
                            }
                        }
                    }
                    let n = hits.len();
                    self.status = format!("AI classified {n} folder(s); review and confirm");
                    self.classify_busy = false;
                    self.classify_rx = None;
                    self.classify_cancel = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => busy = true,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.status = "classification stopped unexpectedly".to_string();
                    self.classify_busy = false;
                    self.classify_rx = None;
                    self.classify_cancel = None;
                }
            }
        }
        if busy {
            ctx.request_repaint();
        }
    }

    /// Confirm one proposal as a real library (kind may be overridden in the row).
    fn confirm_proposal(&mut self, name: String, root: String, kind: String) {
        if self
            .catalog
            .add_library(&name, &root, &kind, false, None)
            .is_ok()
        {
            self.status = format!("added library {name} at {root}");
            self.propose_kinds.remove(&root);
            self.refresh();
        } else {
            self.status = "add failed (duplicate name?)".to_string();
        }
    }

    /// Confirm every proposal that already has a kind. Unknowns stay for review.
    fn confirm_all_proposals(&mut self) {
        let proposals = self
            .drive_proposals
            .clone()
            .and_then(|v| v.get("proposals").cloned())
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let mut added = 0;
        for p in &proposals {
            let Some(root) = p.get("path").and_then(Value::as_str) else {
                continue;
            };
            let name = p
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("?")
                .to_string();
            let kind = self
                .propose_kinds
                .get(root)
                .cloned()
                .or_else(|| p.get("kind").and_then(Value::as_str).map(str::to_string));
            if let Some(kind) = kind {
                if self
                    .catalog
                    .add_library(&name, root, &kind, false, None)
                    .is_ok()
                {
                    added += 1;
                }
            }
        }
        self.propose_kinds.clear();
        self.status = format!("added {added} libraries from the drive scan");
        self.refresh();
    }

    fn drive_report_stale(&self) -> bool {
        match self.drive_report_at {
            None => true,
            Some(at) => at.elapsed() >= DRIVE_REPORT_STALE,
        }
    }

    fn ensure_drive_data_fresh(&mut self) {
        if self.drive_busy {
            return;
        }
        if self.drive_report.is_none() || self.drive_report_stale() {
            self.start_drive_check();
        }
    }

    fn json_vol_size_free(value: &Value) -> (Option<u64>, Option<u64>) {
        let size = value
            .get("size_bytes")
            .and_then(Value::as_u64)
            .or_else(|| value.get("size").and_then(Value::as_u64));
        let free = value
            .get("free_bytes")
            .and_then(Value::as_u64)
            .or_else(|| value.get("free").and_then(Value::as_u64));
        (size, free)
    }

    fn on_drive_report(&mut self, report: Value) {
        if report.get("ok").and_then(Value::as_bool) != Some(false) {
            if let Some(volumes) = report.get("volumes").and_then(|v| {
                serde_json::from_value::<Vec<magpiecraft_health::smart::VolumeInfo>>(v.clone()).ok()
            }) {
                let snap_path = self.catalog.paths().drive_snapshot_file();
                let prev = magpiecraft_health::volume_snapshot::load(&snap_path);
                self.drive_growth_notes =
                    magpiecraft_health::volume_snapshot::growth_notes(&volumes, &prev);
                let mut next = prev;
                magpiecraft_health::volume_snapshot::refresh(&mut next, &volumes);
                let _ = magpiecraft_health::volume_snapshot::save(&snap_path, &next);
            }
        }
        self.drive_report = Some(report);
        self.drive_report_at = Some(Instant::now());
    }

    fn poll_drives(&mut self, ctx: &egui::Context) {
        let mut busy = false;
        if let Some(rx) = &self.drive_rx {
            match rx.try_recv() {
                Ok(report) => {
                    self.on_drive_report(report);
                    self.drive_busy = false;
                    self.drive_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => busy = true,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.status = "drive check stopped unexpectedly".to_string();
                    self.drive_busy = false;
                    self.drive_rx = None;
                }
            }
        }
        if busy {
            ctx.request_repaint();
        }
    }

    /// Removing a library drops its index rows only. The files on disk are
    /// never touched; the engine requires the confirm flag for the same reason.
    fn remove_library(&mut self, name: String) {
        match self.catalog.remove_library(&name, true) {
            Ok(value) => {
                let dropped = value
                    .get("items_dropped_from_index")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                self.status = format!(
                    "removed library {name} ({dropped} index rows dropped, files untouched)"
                );
                self.remove_armed = None;
                self.refresh();
            }
            Err(e) => self.status = format!("remove failed: {e}"),
        }
    }

    fn start_scan(&mut self, library: Option<String>, full: bool) {
        if self.scan_rx.is_some() {
            self.status = "a scan is already running".to_string();
            return;
        }
        let paths = self.catalog.paths().clone();
        let (tx, rx) = channel::<ScanMsg>();
        let cancel = Arc::new(AtomicBool::new(false));
        self.scan_cancel = Some(cancel.clone());
        let label = library
            .clone()
            .unwrap_or_else(|| "all libraries".to_string());
        self.scan_progress = Some(ScanProgressState {
            library: label.clone(),
            done: 0,
            total: 0,
            current: String::new(),
        });
        let thread_label = label.clone();
        std::thread::Builder::new()
            .name("magpie-scan".to_string())
            .spawn(move || {
                let message = match Catalog::open(paths) {
                    Ok(mut catalog) => {
                        let tx_progress = tx.clone();
                        match catalog.scan_with_hook(library.as_deref(), full, &|p| {
                            if cancel.load(Ordering::Relaxed) {
                                return false;
                            }
                            let _ = tx_progress.send(ScanMsg::Progress {
                                library: p.library.clone(),
                                done: p.done,
                                total: p.total,
                                current: p.current.clone(),
                            });
                            true
                        }) {
                            Ok(report) => format!(
                                "scan of {}: +{} new, {} changed, {} missing in {} ms",
                                thread_label,
                                report.added,
                                report.updated,
                                report.missing,
                                report.ms
                            ),
                            Err(e) => {
                                if e.kind() == "cancelled" {
                                    "scan cancelled, index kept as-is".to_string()
                                } else {
                                    format!("scan failed: {e}")
                                }
                            }
                        }
                    }
                    Err(e) => format!("scan could not open the catalogue: {e}"),
                };
                let _ = tx.send(ScanMsg::Done(message));
            })
            .ok();
        self.scan_rx = Some(rx);
        self.status = format!("scanning {label}...");
    }

    fn cancel_scan(&mut self) {
        let loc = self.locale();
        if let Some(cancel) = self.scan_cancel.as_ref() {
            cancel.store(true, Ordering::Relaxed);
            self.status = tl!(loc, "cancelling scan...").to_string();
        }
    }

    fn start_harvest(&mut self, source: String) {
        if self.harvest_rx.is_some() {
            self.status = "a harvest is already running".to_string();
            return;
        }
        let paths = self.catalog.paths().clone();
        let label = source.clone();
        let (tx, rx) = channel::<Result<magpiecraft_core::HarvestReportView, String>>();
        std::thread::Builder::new()
            .name(format!("magpie-harvest-{label}"))
            .spawn(move || {
                let result = Catalog::open(paths)
                    .map_err(|e| e.to_string())
                    .and_then(|mut catalog| catalog.harvest(&label).map_err(|e| e.to_string()));
                let _ = tx.send(result);
            })
            .ok();
        self.harvest_rx = Some(rx);
        self.harvest_busy = Some(source.clone());
        self.status = format!("harvesting from {source} (read-only)...");
    }

    fn start_poster_sweep(&mut self, library: Option<String>) {
        if self.poster_sweep_rx.is_some() {
            self.status = "a poster sweep is already running".to_string();
            return;
        }
        let paths = self.catalog.paths().clone();
        let label = library
            .clone()
            .unwrap_or_else(|| "all libraries".to_string());
        let (tx, rx) = channel::<Result<Value, String>>();
        std::thread::Builder::new()
            .name("magpie-poster-sweep".to_string())
            .spawn(move || {
                let result =
                    Catalog::open(paths)
                        .map_err(|e| e.to_string())
                        .and_then(|mut catalog| {
                            catalog
                                .poster_sweep(library.as_deref(), 0)
                                .map_err(|e| e.to_string())
                        });
                let _ = tx.send(result);
            })
            .ok();
        self.poster_sweep_rx = Some(rx);
        self.poster_sweep_busy = true;
        self.status = format!("poster sweep on {label} (Plex, Calibre covers, then ffmpeg)...");
    }

    fn apply_actions(&mut self, actions: Vec<Act>, ctx: &egui::Context) {
        for action in actions {
            match action {
                Act::None => {}
                Act::AddLibrary => {
                    self.dialog = Dialog::AddLibrary;
                    self.new_name.clear();
                    self.new_root.clear();
                    self.new_kind = "comics".to_string();
                    self.new_mature = false;
                }
                Act::ScanAll => self.start_scan(None, false),
                Act::ScanThis => self.start_scan(self.browse.browse.library.clone(), false),
                Act::ScanFull => self.start_scan(None, true),
                Act::ScanLibrary(name) => {
                    self.remove_armed = None;
                    self.start_scan(Some(name), false);
                }
                Act::BrowseLibrary(id) => self.open_library_browse(id),
                Act::GoSettingsLibraries => self.page = Page::Settings,
                Act::ShowLibraryProblems(library) => {
                    self.problems_library_filter = Some(library);
                    self.library_problems = self.catalog.library_problems(500).unwrap_or_default();
                    self.page = Page::Organise;
                }
                Act::ExportLibraryTsv(id) => {
                    if let Some(lib) = self.libraries.iter().find(|l| l.id == id) {
                        match library::export_library_root_tsv(&self.catalog, &lib.key) {
                            Ok(path) => self.status = format!("Exported {}", path.display()),
                            Err(e) => self.status = format!("Export failed: {e}"),
                        }
                    }
                }
                Act::ArmRemoveLibrary(name) => {
                    self.remove_armed = Some(name);
                    self.status =
                        "Confirm library removal on Statistics or in Settings.".to_string();
                    self.page = Page::Stats;
                    self.stats = self.catalog.stats().ok();
                }
                Act::ClearProblemsFilter => {
                    self.problems_library_filter = None;
                }
                Act::ExportProblemsTsv => {
                    let filtered: Vec<_> = self
                        .library_problems
                        .problems
                        .iter()
                        .filter(|p| {
                            self.problems_library_filter
                                .as_deref()
                                .is_none_or(|f| p.library == f)
                        })
                        .cloned()
                        .collect();
                    match self.catalog.export_library_problems_tsv(&filtered) {
                        Ok(path) => {
                            self.status = format!("Exported problems to {}", path.display());
                        }
                        Err(e) => {
                            self.status = format!("Export failed: {e}");
                        }
                    }
                }
                Act::RevealItem(key) => match self.catalog.item_file(&key) {
                    Ok(path) => {
                        if let Err(e) = reveal_in_file_manager(&path) {
                            self.status = format!("Open folder failed: {e}");
                        }
                    }
                    Err(e) => {
                        self.status = format!("Open folder failed: {e}");
                    }
                },
                Act::CancelScan => self.cancel_scan(),
                Act::RemoveLibrary(name) => self.remove_library(name),
                Act::HelpTab(tab) => {
                    self.page = Page::Help;
                    self.help_tab = tab;
                }
                Act::LlmDiscover => self.start_discover(),
                Act::LlmProvider(provider) => self.set_llm_provider(provider),
                Act::LlmUseModel(model) => self.use_llm_model(model),
                Act::LlmSaveKey => self.save_llm_key(false),
                Act::LlmForgetKey => self.save_llm_key(true),
                Act::LlmTest => self.start_llm_test(),
                Act::LlmSave => self.persist_llm("LLM settings saved"),
                Act::LlmClassifierProvider(provider) => self.set_llm_classifier_provider(provider),
                Act::LlmClassifierClear => {
                    self.llm.classify_provider.clear();
                    self.llm.classify_model.clear();
                    self.persist_llm("Classifier follows the chat pair");
                }
                Act::ToggleChat => {
                    if self.right_open && self.right_tab == RightTab::Chat {
                        self.right_open = false;
                    } else {
                        self.right_open = true;
                        self.right_tab = RightTab::Chat;
                    }
                    self.persist_shell();
                }
                Act::ShowChat => {
                    self.right_open = true;
                    self.right_tab = RightTab::Chat;
                    self.persist_shell();
                }
                Act::ToggleMetadata => {
                    if self.right_open && self.right_tab == RightTab::Metadata {
                        self.right_open = false;
                    } else {
                        self.right_open = true;
                        self.right_tab = RightTab::Metadata;
                    }
                    self.persist_shell();
                }
                Act::HideRail => {
                    self.right_open = false;
                    self.persist_shell();
                }
                Act::OpenSelection => self.open_selected(),
                Act::ChatSend => self.send_chat(),
                Act::ChatClear => self.chat.clear(),
                Act::ChatPrompt => {
                    self.chat.show_prompt = !self.chat.show_prompt;
                }
                Act::ChatAsk(text) => {
                    self.right_open = true;
                    self.right_tab = RightTab::Chat;
                    self.persist_shell();
                    self.chat.input = text;
                    self.send_chat();
                }
                Act::CheckDrives => self.start_drive_check(),
                Act::FocusProblem {
                    key,
                    title,
                    subtitle,
                } => {
                    let open = self
                        .catalog
                        .item(&key)
                        .map(|item| {
                            if item.kind.is_comicish() {
                                library::SelOpen::Read
                            } else {
                                library::SelOpen::Launch
                            }
                        })
                        .unwrap_or(library::SelOpen::Read);
                    self.selection = Some(Selection {
                        open,
                        key,
                        title,
                        subtitle,
                        library: None,
                    });
                    self.right_open = true;
                    self.right_tab = RightTab::Metadata;
                    self.inspect_key = None;
                    self.refresh_metadata();
                }
                Act::PosterSweep => self.start_poster_sweep(None),
                Act::Harvest(source) => self.start_harvest(source),
                Act::ScanDrives => self.start_propose(),
                Act::ProposeAdd { name, root, kind } => self.confirm_proposal(name, root, kind),
                Act::ProposeAddAll => self.confirm_all_proposals(),
                Act::ClassifyUnknowns => self.start_classify(),
                Act::CancelClassify => {
                    if let Some(cancel) = self.classify_cancel.take() {
                        cancel.cancel();
                    }
                }
                Act::Skin(skin) => self.set_skin(skin),
                Act::ZoomIn => {
                    if self.page == Page::Photo {
                        if let Some(photo) = self.photo.as_mut() {
                            photo.zoom_in();
                        }
                    } else {
                        self.set_zoom(ctx, self.zoom * 1.1);
                    }
                }
                Act::ZoomOut => {
                    if self.page == Page::Photo {
                        if let Some(photo) = self.photo.as_mut() {
                            photo.zoom_out();
                        }
                    } else {
                        self.set_zoom(ctx, self.zoom / 1.1);
                    }
                }
                Act::ZoomReset => {
                    if self.page == Page::Photo {
                        if let Some(photo) = self.photo.as_mut() {
                            photo.zoom_reset();
                        }
                    } else {
                        self.set_zoom(ctx, 1.0);
                    }
                }
                Act::TwoPages(on) => {
                    if let Some(reader) = self.reader.as_mut() {
                        reader.set_two_page(on);
                    }
                }
                Act::HalfPage(on) => {
                    if let Some(reader) = self.reader.as_mut() {
                        reader.set_half(on);
                    }
                }
                Act::Rtl => {
                    if let Some(reader) = self.reader.as_mut() {
                        reader.toggle_rtl();
                    }
                }
                Act::Offset(delta) => {
                    if let Some(reader) = self.reader.as_ref() {
                        let key = reader.key().to_string();
                        let current = self.catalog.pages(&key).map(|p| p.page_offset).unwrap_or(0);
                        let _ = self
                            .catalog
                            .set_page_offset(&key, (current + delta).clamp(-500, 500));
                    }
                }
                Act::SaveSettings => self.save_settings(),
                Act::GoLibraries => {
                    self.browse_key = None;
                    self.page = Page::Browse;
                    self.browse.search = None;
                    self.browse.pillar_filter = None;
                    self.browse.filter.clear();
                    self.refresh();
                }
                Act::BrowsePillar(pillar) => self.open_pillar_browse(pillar),
                Act::GoDashboard => {
                    self.stats = self.catalog.stats().ok();
                    self.refresh_organise();
                    self.page = Page::Dashboard;
                }
                Act::GoBack => {
                    let mut key = self.browse_key.clone();
                    if let Some(current) = key.clone() {
                        if let Some(ik) = magpiecraft_core::ItemKey::parse(&current) {
                            key = ik.parent().map(|p| p.as_string());
                        }
                    }
                    self.browse_key = key;
                    self.page = Page::Browse;
                    self.browse.search = None;
                    self.browse.pillar_filter = None;
                    self.refresh();
                }
                Act::GoStats => {
                    self.stats = self.catalog.stats().ok();
                    self.page = Page::Stats;
                }
                Act::GoOrganise => {
                    self.refresh_organise();
                    self.library_problems = self.catalog.library_problems(500).unwrap_or_default();
                    self.page = Page::Organise;
                }
                Act::PlanRename => {
                    let preset = "auto";
                    match self.catalog.plan_rename(None, preset, 5000) {
                        Ok(value) => {
                            let count = value["operations"].as_u64().unwrap_or(0);
                            let mut view = self.organise.take().unwrap_or_default();
                            view.message = format!(
                                "{count} operation(s) planned. Read the diff, then apply the plan."
                            );
                            self.organise = Some(view);
                            self.refresh_organise();
                        }
                        Err(e) => self.status = format!("plan failed: {e}"),
                    }
                }
                Act::ApplyPlan(id) => match self.catalog.apply_plan(&id, true) {
                    Ok(value) => {
                        self.status = format!(
                            "applied {} operation(s), {} failed",
                            value["applied"].as_u64().unwrap_or(0),
                            value["failed"].as_u64().unwrap_or(0)
                        );
                        self.refresh_organise();
                        self.refresh();
                    }
                    Err(e) => self.status = format!("apply failed: {e}"),
                },
                Act::UndoJournal(id) => match self.catalog.undo(&id, true) {
                    Ok(value) => {
                        self.status = format!(
                            "restored {} operation(s)",
                            value["restored"].as_u64().unwrap_or(0)
                        );
                        self.refresh_organise();
                        self.refresh();
                    }
                    Err(e) => self.status = format!("undo failed: {e}"),
                },
                Act::GoSettings => {
                    self.page = Page::Settings;
                    self.refresh();
                }
                Act::GoHelp => self.page = Page::Help,
                Act::GoOnboarding => {
                    self.page = Page::Onboarding;
                    self.onboard.start(self.catalog.paths().clone());
                }
                Act::OnboardRefresh => {
                    self.onboard.start(self.catalog.paths().clone());
                }
                Act::Dialog(d) => self.dialog = d,
                Act::Refresh => self.refresh(),
                Act::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Act::ToggleFullscreen => self.toggle_reader_fullscreen(ctx),
            }
        }
    }

    fn set_zoom(&mut self, ctx: &egui::Context, zoom: f32) {
        self.zoom = zoom.clamp(0.6, 2.5);
        ctx.set_zoom_factor(self.zoom);
        self.settings.zoom = self.zoom;
        self.save_settings();
    }

    fn save_settings(&mut self) {
        let settings = self.settings.clone();
        match self.catalog.set_settings(settings) {
            Ok(saved) => self.settings = saved,
            Err(e) => self.status = format!("settings not saved: {e}"),
        }
    }

    fn persist_shell(&mut self) {
        self.settings.left_open = self.left_open;
        self.settings.left_width = self.left_width.clamp(160.0, 520.0);
        self.settings.right_width = self.right_width.clamp(220.0, 520.0);
        self.settings.right_open = self.right_open;
        self.settings.right_tab = if self.right_tab == RightTab::Metadata {
            "metadata".to_string()
        } else {
            "chat".to_string()
        };
        self.save_settings();
    }

    fn open_pillar_browse(&mut self, pillar: MediaPillar) {
        match self.catalog.browse_pillar(pillar) {
            Ok(view) => {
                self.status = format!("{} items in {} pillar", view.count, pillar.label());
                self.browse_key = None;
                self.browse.filter.clear();
                self.browse.pillar_filter = Some(pillar);
                self.browse.search = Some(view);
                self.page = Page::Browse;
                self.stats = self.catalog.stats().ok();
                self.libraries = self.catalog.libraries().unwrap_or_default();
            }
            Err(e) => self.status = format!("pillar browse failed: {e}"),
        }
    }

    fn run_search(&mut self) {
        let query = self.search_query.trim().to_string();
        if query.is_empty() {
            return;
        }
        match self
            .catalog
            .search(&query, 0, magpiecraft_core::SearchMode::Auto)
        {
            Ok(view) => {
                self.status = format!("{} results for {query}", view.count);
                self.browse.pillar_filter = None;
                self.browse.search = Some(view);
                self.page = Page::Browse;
            }
            Err(e) => self.status = format!("search failed: {e}"),
        }
    }

    fn chrome_uses_buttonbar(&self) -> bool {
        self.settings.chrome_menu == "buttonbar"
    }

    fn search_toolbar(&mut self, ui: &mut egui::Ui, palette: &SkinPalette, actions: &mut Vec<Act>) {
        let loc = self.locale();
        theme::top_bar_row(
            ui,
            palette,
            "MagpieCraft",
            "M",
            |ui| {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.search_query)
                        .id_salt("global-search")
                        .desired_width((ui.available_width() - 90.0).clamp(60.0, 280.0))
                        .hint_text(tl!(loc, "Search whole collection (/)")),
                );
                if self.focus_search_next {
                    response.request_focus();
                    self.focus_search_next = false;
                }
                if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.run_search();
                }
                if ui.button(tl!(loc, "Search")).clicked() {
                    self.run_search();
                }
                if self.browse.search.is_some() && ui.small_button(tl!(loc, "Clear")).clicked() {
                    self.browse.search = None;
                }
            },
            |ui| {
                if ui
                    .small_button(tl!(loc, "Palette"))
                    .on_hover_text(tl!(loc, "Command palette"))
                    .clicked()
                {
                    actions.push(Act::Dialog(Dialog::Palette));
                }
                if ui.small_button(tl!(loc, "Browse libraries")).clicked() {
                    actions.push(Act::GoLibraries);
                }
                if ui.small_button(tl!(loc, "Settings")).clicked() {
                    actions.push(Act::GoSettings);
                }
            },
        );
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Act>) {
        if self.chrome_uses_buttonbar() {
            ui.horizontal(|ui| self.paint_menu_entries(ui, actions));
        } else {
            egui::MenuBar::new().ui(ui, |ui| self.paint_menu_entries(ui, actions));
        }
    }

    fn paint_menu_entries(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Act>) {
        let loc = self.locale();
        ui.menu_button(tl!(loc, "File"), |ui| {
            if ui.button(tl!(loc, "Add library...")).clicked() {
                actions.push(Act::AddLibrary);
                ui.close();
            }
            if ui.button(tl!(loc, "Scan all libraries")).clicked() {
                actions.push(Act::ScanAll);
                ui.close();
            }
            if ui.button(tl!(loc, "Scan this library")).clicked() {
                actions.push(Act::ScanThis);
                ui.close();
            }
            if ui
                .button(tl!(loc, "Full rescan (re-read unchanged files)"))
                .clicked()
            {
                actions.push(Act::ScanFull);
                ui.close();
            }
            ui.separator();
            if ui.button(tl!(loc, "Refresh view")).clicked() {
                actions.push(Act::Refresh);
                ui.close();
            }
            ui.separator();
            if ui.button(tl!(loc, "Quit")).clicked() {
                actions.push(Act::Quit);
                ui.close();
            }
        });
        ui.menu_button(tl!(loc, "Edit"), |ui| {
            if ui.button(tl!(loc, "Settings")).clicked() {
                actions.push(Act::GoSettings);
                ui.close();
            }
            if ui.button(tl!(loc, "Save settings now")).clicked() {
                actions.push(Act::SaveSettings);
                ui.close();
            }
        });
        ui.menu_button(tl!(loc, "View"), |ui| {
            let mut left = self.left_open;
            if ui
                .checkbox(&mut left, tl!(loc, "Sidebar (Ctrl+B)"))
                .changed()
            {
                self.left_open = left;
                self.persist_shell();
                ui.close();
            }
            ui.separator();
            let menubar = !self.chrome_uses_buttonbar();
            if ui.selectable_label(menubar, tl!(loc, "Menu bar")).clicked() && !menubar {
                self.settings.chrome_menu = "menubar".to_string();
                actions.push(Act::SaveSettings);
                ui.close();
            }
            if ui
                .selectable_label(!menubar, tl!(loc, "Compact button bar"))
                .clicked()
                && menubar
            {
                self.settings.chrome_menu = "buttonbar".to_string();
                actions.push(Act::SaveSettings);
                ui.close();
            }
            ui.separator();
            ui.menu_button(tl!(loc, "Skin"), |ui| {
                for skin in SkinId::ALL {
                    let mut checked = self.skin == skin;
                    if ui.checkbox(&mut checked, skin.label()).changed() && checked {
                        actions.push(Act::Skin(skin));
                        ui.close();
                    }
                }
            });
            ui.separator();
            if ui.button(tl!(loc, "Zoom in (Ctrl +)")).clicked() {
                actions.push(Act::ZoomIn);
                ui.close();
            }
            if ui.button(tl!(loc, "Zoom out (Ctrl -)")).clicked() {
                actions.push(Act::ZoomOut);
                ui.close();
            }
            if ui.button(tl!(loc, "Zoom 100%")).clicked() {
                actions.push(Act::ZoomReset);
                ui.close();
            }
            ui.separator();
            if ui.button(tl!(loc, "Statistics")).clicked() {
                actions.push(Act::GoStats);
                ui.close();
            }
        });
        ui.menu_button(tl!(loc, "Reading"), |ui| {
            let (two, half) = self
                .reader
                .as_ref()
                .map(|r| (r.two_pages(), r.half()))
                .unwrap_or((false, false));
            if ui
                .checkbox(&mut { two }, tl!(loc, "Two pages (T)"))
                .clicked()
            {
                actions.push(Act::TwoPages(!two));
                ui.close();
            }
            if ui
                .checkbox(&mut { half }, tl!(loc, "Half page (H)"))
                .clicked()
            {
                actions.push(Act::HalfPage(!half));
                ui.close();
            }
            if ui.button(tl!(loc, "Right to left (R)")).clicked() {
                actions.push(Act::Rtl);
                ui.close();
            }
            ui.separator();
            if ui.button(tl!(loc, "Page offset -1")).clicked() {
                actions.push(Act::Offset(-1));
                ui.close();
            }
            if ui.button(tl!(loc, "Page offset +1")).clicked() {
                actions.push(Act::Offset(1));
                ui.close();
            }
            if matches!(
                self.page,
                Page::Reader | Page::Photo | Page::Video | Page::Ebook
            ) {
                ui.separator();
                let fs = if self.reader_fullscreen {
                    tl!(self.locale(), "Exit fullscreen (F11)")
                } else {
                    tl!(self.locale(), "Fullscreen (F11)")
                };
                if ui.button(fs).clicked() {
                    actions.push(Act::ToggleFullscreen);
                    ui.close();
                }
            }
        });
        ui.menu_button(tl!(loc, "Go"), |ui| {
            if ui.button(tl!(loc, "Dashboard")).clicked() {
                actions.push(Act::GoDashboard);
                ui.close();
            }
            if ui.button(tl!(loc, "Libraries")).clicked() {
                actions.push(Act::GoLibraries);
                ui.close();
            }
            if ui.button(tl!(loc, "Up one folder")).clicked() {
                actions.push(Act::GoBack);
                ui.close();
            }
            ui.separator();
            if ui.button(tl!(loc, "Statistics")).clicked() {
                actions.push(Act::GoStats);
                ui.close();
            }
            if ui.button(tl!(loc, "Renames")).clicked() {
                actions.push(Act::GoOrganise);
                ui.close();
            }
            if ui.button(tl!(loc, "Getting started")).clicked() {
                actions.push(Act::GoOnboarding);
                ui.close();
            }
        });
        ui.menu_button(tl!(loc, "Window"), |ui| {
            if ui.button(tl!(loc, "Dashboard")).clicked() {
                actions.push(Act::GoDashboard);
                ui.close();
            }
            if ui.button(tl!(loc, "Browse")).clicked() {
                actions.push(Act::GoLibraries);
                ui.close();
            }
            if ui.button(tl!(loc, "Renames")).clicked() {
                actions.push(Act::GoOrganise);
                ui.close();
            }
            if ui.button(tl!(loc, "Settings")).clicked() {
                actions.push(Act::GoSettings);
                ui.close();
            }
            if ui.button(tl!(loc, "Statistics")).clicked() {
                actions.push(Act::GoStats);
                ui.close();
            }
            if ui.button(tl!(loc, "Help")).clicked() {
                actions.push(Act::GoHelp);
                ui.close();
            }
            ui.separator();
            let chat_label = if self.right_open && self.right_tab == RightTab::Chat {
                tl!(loc, "Close chat")
            } else {
                tl!(loc, "Chat (Ctrl+J)")
            };
            if ui.button(chat_label).clicked() {
                actions.push(Act::ToggleChat);
                ui.close();
            }
            let insp_label = if self.right_open && self.right_tab == RightTab::Metadata {
                tl!(loc, "Close metadata")
            } else {
                tl!(loc, "Metadata (Ctrl+I)")
            };
            if ui.button(insp_label).clicked() {
                actions.push(Act::ToggleMetadata);
                ui.close();
            }
        });
        ui.menu_button(tl!(loc, "Help"), |ui| {
            if ui.button(tl!(loc, "Command Palette...")).clicked() {
                actions.push(Act::Dialog(Dialog::Palette));
                ui.close();
            }
            if ui.button(tl!(loc, "Keyboard Shortcuts...")).clicked() {
                actions.push(Act::Dialog(Dialog::Shortcuts));
                ui.close();
            }
            ui.separator();
            if ui.button(tl!(loc, "Getting Started...")).clicked() {
                actions.push(Act::HelpTab(HelpTab::GettingStarted));
                ui.close();
            }
            if ui.button(tl!(loc, "Usage (GUI, CLI and MCP)...")).clicked() {
                actions.push(Act::HelpTab(HelpTab::Usage));
                ui.close();
            }
            if ui.button(tl!(loc, "Tips and Tricks...")).clicked() {
                actions.push(Act::HelpTab(HelpTab::Tips));
                ui.close();
            }
            if ui
                .button(tl!(loc, "Common Pitfalls and Safety..."))
                .clicked()
            {
                actions.push(Act::HelpTab(HelpTab::Pitfalls));
                ui.close();
            }
            if ui.button(tl!(loc, "Planned Extensions...")).clicked() {
                actions.push(Act::HelpTab(HelpTab::Planned));
                ui.close();
            }
            if ui.button(tl!(loc, "Bundled Skills...")).clicked() {
                actions.push(Act::HelpTab(HelpTab::Skills));
                ui.close();
            }
            if ui.button(tl!(loc, "Project Files and Docs...")).clicked() {
                actions.push(Act::Dialog(Dialog::Docs));
                ui.close();
            }
            ui.separator();
            if ui.button(tl!(loc, "Licenses and Notices...")).clicked() {
                actions.push(Act::Dialog(Dialog::Licences));
                ui.close();
            }
            if ui.button(tl!(loc, "About MagpieCraft")).clicked() {
                actions.push(Act::Dialog(Dialog::About));
                ui.close();
            }
        });
        ui.menu_button(tl!(loc, "Language"), |ui| {
            let current = self.settings.locale.trim().to_ascii_lowercase();
            if ui
                .selectable_label(current == "auto", tl!(loc, "Auto (system)"))
                .clicked()
                && current != "auto"
            {
                self.settings.locale = "auto".to_string();
                self.save_settings();
                ui.close();
            }
            for (code, label) in [
                ("en", "English"),
                ("de", "Deutsch"),
                ("es", "Espanol"),
                ("fr", "Francais"),
                ("ja", "Japanese (ja)"),
                ("ko", "Korean (ko)"),
                ("zh", "Chinese (zh)"),
            ] {
                if ui.selectable_label(current == code, label).clicked() && current != code {
                    self.settings.locale = code.to_string();
                    self.save_settings();
                    ui.close();
                }
            }
        });
    }

    /// Now-playing bar above the status bar. Text buttons only, so the glyph
    /// rule stays trivially satisfied; the whole card is already the click
    /// target, this bar is transport.
    fn audio_bar(&mut self, ui: &mut egui::Ui) {
        let Some(title) = self.audio.current().map(|t| t.title.clone()) else {
            return;
        };
        ui.horizontal(|ui| {
            let playing = self.audio.is_playing();
            if ui
                .small_button(if playing { "Pause" } else { "Play" })
                .clicked()
            {
                self.audio.toggle();
            }
            if ui.small_button("Stop").clicked() {
                let pos = self.audio.position();
                let total = self.audio.duration();
                self.end_scrobble(pos, total);
                self.audio.stop();
                self.scrub_pos = None;
            }
            ui.separator();
            let mut title = title;
            if title.chars().count() > 48 {
                title = format!("{}...", title.chars().take(45).collect::<String>());
            }
            ui.label(egui::RichText::new(title).strong());
            if self.scrobble_ready() {
                ui.label(
                    egui::RichText::new("fm")
                        .size(11.0)
                        .color(theme::dim_text(ui)),
                );
            }
            ui.separator();

            let pos = self.audio.position();
            let total = self.audio.duration().filter(|d| !d.is_zero());
            const RIGHT_CLUSTER: f32 = 210.0;
            let seek_w = (ui.available_width() - RIGHT_CLUSTER).max(120.0);
            ui.allocate_ui_with_layout(
                egui::vec2(seek_w, 22.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    let pos_secs = pos.as_secs_f32();
                    let (max_secs, time_label) = if let Some(total) = total {
                        (
                            total.as_secs_f32(),
                            format!("{} / {}", fmt_time(pos), fmt_time(total)),
                        )
                    } else {
                        let max_secs = pos_secs + 30.0;
                        (max_secs.max(1.0), format!("{} / ?", fmt_time(pos)))
                    };
                    let shown = self.scrub_pos.unwrap_or(pos_secs);
                    let mut value = shown.clamp(0.0, max_secs);
                    let response = ui.add_sized(
                        egui::vec2((seek_w - 72.0).max(60.0), 18.0),
                        egui::Slider::new(&mut value, 0.0..=max_secs).show_value(false),
                    );
                    if response.dragged() || response.changed() {
                        self.scrub_pos = Some(value);
                        self.audio.seek(Duration::from_secs_f32(value));
                    } else if !response.is_pointer_button_down_on() {
                        self.scrub_pos = None;
                    }
                    ui.label(
                        egui::RichText::new(time_label)
                            .size(12.0)
                            .color(theme::dim_text(ui)),
                    );
                },
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("X").clicked() {
                    let pos = self.audio.position();
                    let total = self.audio.duration();
                    self.end_scrobble(pos, total);
                    self.audio.stop();
                    self.scrub_pos = None;
                }
                if ui
                    .small_button("Visualizer")
                    .on_hover_text(
                        "Open Butterchurn (MilkDrop) in the browser, synced to this track",
                    )
                    .clicked()
                {
                    self.open_audio_visualizer();
                }
                ui.label("Vol");
                let mut volume = self.audio.volume();
                if ui
                    .add_sized(
                        egui::vec2(70.0, 18.0),
                        egui::Slider::new(&mut volume, 0.0..=1.0).show_value(false),
                    )
                    .changed()
                {
                    self.audio.set_volume(volume);
                    self.settings.volume = self.audio.volume();
                    self.save_settings();
                }
            });
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Act>) {
        let loc = self.locale();
        let palette = self.palette();
        ui.horizontal(|ui| {
            let items = self.stats.as_ref().map(|s| s.items).unwrap_or(0);
            let libraries = self.stats.as_ref().map(|s| s.libraries).unwrap_or(0);
            ui.label(tlf!(
                loc,
                "{libs}  |  {items}",
                "libs" => tln!(loc, "{n} library", "{n} libraries", libraries as i64).as_str(),
                "items" => tln!(loc, "{n} item", "{n} items", items as i64).as_str()
            ));
            ui.separator();
            ui.label(match self.page {
                Page::Dashboard => tl!(loc, "Dashboard"),
                Page::Browse => tl!(loc, "Browse"),
                Page::Reader => match self.reader.as_ref() {
                    Some(reader) => format!(
                        "{}  p.{} / {}",
                        tl!(loc, "Reader"),
                        reader.page(),
                        reader.count()
                    ),
                    None => tl!(loc, "Reader"),
                },
                Page::Photo => match self.photo.as_ref() {
                    Some(photo) => format!("{}  {}", tl!(loc, "Photo"), photo.title()),
                    None => tl!(loc, "Photo"),
                },
                Page::Video => match self.video.as_ref() {
                    Some(video) => format!("{}  {}", tl!(loc, "Video"), video.title()),
                    None => tl!(loc, "Video"),
                },
                Page::Ebook => match self.ebook.as_ref() {
                    Some(book) => format!("{}  {}", tl!(loc, "Book"), book.title()),
                    None => tl!(loc, "Book"),
                },
                Page::Stats => tl!(loc, "Statistics"),
                Page::Organise => tl!(loc, "Renames"),
                Page::Settings => tl!(loc, "Settings"),
                Page::Help => tl!(loc, "Help"),
                Page::Onboarding => tl!(loc, "Getting started"),
            });
            ui.separator();
            if self.page == Page::Photo {
                let pct = self
                    .photo
                    .as_ref()
                    .map(|p| p.zoom_factor() * 100.0)
                    .unwrap_or(100.0);
                ui.label(tlf!(loc, "image zoom {pct}%", "pct" => format!("{pct:.0}").as_str()));
            } else {
                ui.label(tlf!(loc, "ui zoom {pct}%", "pct" => format!("{:.0}", self.zoom * 100.0).as_str()));
            }
            if let Some(sel) = &self.selection {
                ui.separator();
                ui.label(tlf!(loc, "Selected: {title}", "title" => sel.title.as_str()));
            }
            if self.scan_rx.is_some() {
                ui.separator();
                if let Some(progress) = self.scan_progress.as_ref() {
                    let frac = if progress.total > 0 {
                        (progress.done as f32 / progress.total as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let mut current = progress.current.clone();
                    if current.len() > 48 {
                        current = format!("...{}", &current[current.len() - 45..]);
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "scanning {} {}/{} {current}",
                            progress.library, progress.done, progress.total
                        ))
                        .color(palette.accent),
                    );
                    ui.add(egui::ProgressBar::new(frac).desired_width(120.0));
                    if ui.small_button(tl!(loc, "Cancel")).clicked() {
                        actions.push(Act::CancelScan);
                    }
                } else {
                    ui.label(egui::RichText::new("scanning...").color(palette.accent));
                    if ui.small_button(tl!(loc, "Cancel")).clicked() {
                        actions.push(Act::CancelScan);
                    }
                }
            }
            if let Some(browse) = self.browse.browse.library.clone() {
                ui.separator();
                ui.label(browse);
            }
            if !self.status.is_empty() {
                ui.separator();
                // Cut to the window, the full text on hover.
                ui.add(
                    egui::Label::new(egui::RichText::new(&self.status).color(palette.accent))
                        .truncate(),
                );
            }
        });
    }

    fn refresh_organise(&mut self) {
        let review = self
            .catalog
            .review(None, 200)
            .ok()
            .and_then(|v| {
                v.get("entries")
                    .and_then(serde_json::Value::as_array)
                    .cloned()
            })
            .unwrap_or_default();
        let plans = self
            .catalog
            .plans()
            .ok()
            .and_then(|v| {
                v.get("plans")
                    .and_then(serde_json::Value::as_array)
                    .cloned()
            })
            .unwrap_or_default();
        let journals = self
            .catalog
            .journals()
            .ok()
            .and_then(|v| {
                v.get("journals")
                    .and_then(serde_json::Value::as_array)
                    .cloned()
            })
            .unwrap_or_default();
        let message = self
            .organise
            .as_ref()
            .map(|v| v.message.clone())
            .unwrap_or_default();
        self.organise = Some(OrganiseView {
            review,
            plans,
            journals,
            message,
        });
    }

    #[allow(clippy::too_many_arguments)] // egui paint fn: ui, skin, decor, actions plus filters
    fn paint_library_hygiene_card(
        &self,
        ui: &mut egui::Ui,
        palette: &SkinPalette,
        decor: &theme::DecorOpts,
        actions: &mut Vec<Act>,
        library_filter: Option<&str>,
        missing_only: bool,
        loc: Lang,
    ) {
        let rows: Vec<_> = self
            .library_problems
            .problems
            .iter()
            .filter(|p| library_filter.is_none_or(|f| p.library == f))
            .filter(|p| !missing_only || p.issue == "missing")
            .collect();
        if rows.is_empty() && library_filter.is_none() {
            return;
        }
        let missing_n = rows.iter().filter(|p| p.issue == "missing").count();
        let unopened_n = rows.iter().filter(|p| p.issue == "unopened").count();
        theme::card(ui, palette, Some(palette.accent), decor, |ui| {
            ui.horizontal(|ui| {
                let heading = if let Some(lib) = library_filter {
                    format!("Missing and problem items ({lib})")
                } else {
                    format!("Library hygiene ({missing_n} missing, {unopened_n} unopened)")
                };
                ui.label(egui::RichText::new(heading).strong().color(palette.accent));
                if library_filter.is_some() {
                    if ui.small_button("Show all libraries").clicked() {
                        actions.push(Act::ClearProblemsFilter);
                    }
                } else if ui.small_button(tl!(loc, "Renames")).clicked() {
                    actions.push(Act::GoOrganise);
                }
                if !rows.is_empty() && ui.small_button("Export TSV").clicked() {
                    actions.push(Act::ExportProblemsTsv);
                }
            });
            ui.label(
                egui::RichText::new(
                    "Click a row for metadata in the right rail. Run Scan after fixing paths on disk.",
                )
                .size(12.0)
                .color(theme::dim_text(ui)),
            );
            if rows.is_empty() {
                ui.label(
                    egui::RichText::new("No missing items for this library in the latest scan.")
                        .color(theme::dim_text(ui)),
                );
            } else {
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for p in rows.iter().take(80) {
                            let label =
                                format!("[{}] {} - {} ({})", p.issue, p.title, p.library, p.detail);
                            ui.horizontal(|ui| {
                                if ui
                                    .selectable_label(false, egui::RichText::new(label).small())
                                    .clicked()
                                {
                                    actions.push(Act::FocusProblem {
                                        key: p.key.clone(),
                                        title: p.title.clone(),
                                        subtitle: p.detail.clone(),
                                    });
                                }
                                if ui.small_button("Open folder").clicked() {
                                    actions.push(Act::RevealItem(p.key.clone()));
                                }
                            });
                        }
                        if self.library_problems.truncated {
                            ui.label(
                                egui::RichText::new(
                                    "(list may be truncated; raise limit in MCP library.problems)",
                                )
                                .size(11.0)
                                .color(theme::dim_text(ui)),
                            );
                        }
                    });
            }
        });
    }

    fn organise_page(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Act>) {
        ui.set_min_width(ui.available_width());
        let palette = self.palette();
        let loc = self.locale();
        let decor = self.decor();
        if self.problems_library_filter.is_some() {
            self.paint_library_hygiene_card(
                ui,
                &palette,
                &decor,
                actions,
                self.problems_library_filter.as_deref(),
                true,
                loc,
            );
            ui.add_space(8.0);
        }
        let view = self.organise.clone().unwrap_or_default();
        theme::card(ui, &palette, Some(palette.accent), &self.decor(), |ui| {
            ui.label(
                egui::RichText::new(tl!(loc, "Renames and review"))
                    .size(19.0)
                    .strong(),
            );
            ui.label(egui::RichText::new(tl!(loc, "Uncertain filenames the scanner flagged, rename plans you approve before apply, and a journal to undo. This is not a bulk fix-every-path tool: missing files are tracked separately on the dashboard.")).color(theme::dim_text(ui)));
            ui.add_space(4.0);
            ui.label(
                "Apply renames only after reading the diff. Deletes go to quarantine; applied plans are journalled and undoable.",
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Plan renames").clicked() {
                    actions.push(Act::PlanRename);
                }
                if ui.button(tl!(loc, "Refresh")).clicked() {
                    actions.push(Act::GoOrganise);
                }
                ui.label(
                    egui::RichText::new(format!(
                        "{} to review, {} plan(s), {} journal(s)",
                        view.review.len(),
                        view.plans.len(),
                        view.journals.len()
                    ))
                    .color(theme::dim_text(ui)),
                );
            });
            if !view.message.is_empty() {
                ui.label(egui::RichText::new(&view.message).color(palette.accent));
            }
        });
        ui.add_space(8.0);

        if !view.review.is_empty() {
            theme::card(ui, &palette, None, &self.decor(), |ui| {
                ui.label(egui::RichText::new("Needs a human").strong());
                ui.label(
                    egui::RichText::new(
                        "Names the parser is unsure about. Rename the file, or add ComicInfo.xml; the \
                         entry clears on the next scan.",
                    )
                    .color(theme::dim_text(ui)),
                );
                for entry in view.review.iter().take(60) {
                    let confidence = entry["confidence"].as_f64().unwrap_or(0.0);
                    let rel = entry["rel"].as_str().unwrap_or("");
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{confidence:.2}"))
                                .monospace()
                                .color(palette.accent),
                        );
                        ui.label(rel);
                    });
                }
            });
            ui.add_space(8.0);
        }

        if !view.plans.is_empty() {
            theme::card(ui, &palette, None, &self.decor(), |ui| {
                ui.label(egui::RichText::new("Plans waiting").strong());
                for plan in view.plans.iter().take(10) {
                    let id = plan["id"].as_str().unwrap_or("");
                    let kind = plan["kind"].as_str().unwrap_or("");
                    let ops = plan["operations"].as_u64().unwrap_or(0);
                    ui.horizontal(|ui| {
                        ui.label(format!("{kind}  {ops} operation(s)  {id}"));
                        if ui.button("Apply").clicked() && !id.is_empty() {
                            actions.push(Act::ApplyPlan(id.to_string()));
                        }
                    });
                    if let Some(diff) = plan["diff"].as_str() {
                        ui.label(
                            egui::RichText::new(
                                diff.lines().take(12).collect::<Vec<_>>().join("\n"),
                            )
                            .monospace()
                            .size(11.5)
                            .color(theme::dim_text(ui)),
                        );
                    }
                    ui.separator();
                }
            });
            ui.add_space(8.0);
        }

        if !view.journals.is_empty() {
            theme::card(ui, &palette, None, &self.decor(), |ui| {
                ui.label(egui::RichText::new("Applied plans").strong());
                for journal in view.journals.iter().take(10) {
                    let id = journal["id"].as_str().unwrap_or("");
                    let kind = journal["kind"].as_str().unwrap_or("");
                    let applied = journal["applied"].as_u64().unwrap_or(0);
                    let undone = journal["undone"].as_bool().unwrap_or(false);
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "{kind}  {applied} operation(s)  {}{}",
                            id,
                            if undone { "  (undone)" } else { "" }
                        ));
                        if !undone && ui.button("Undo").clicked() && !id.is_empty() {
                            actions.push(Act::UndoJournal(id.to_string()));
                        }
                    });
                }
            });
        }
    }

    fn settings_page(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, actions: &mut Vec<Act>) {
        let loc = self.locale();
        let palette = self.palette();
        self.llm_card(ui, &palette, actions);
        ui.add_space(8.0);
        theme::card(ui, &palette, Some(palette.accent), &self.decor(), |ui| {
            ui.label(egui::RichText::new("Libraries").size(19.0).strong());
            ui.label(
                egui::RichText::new(
                    "Every folder this app indexes. Removing drops the index rows \
                     only; your files are never touched. To point a library at a new \
                     folder, remove it and add the new folder below.",
                )
                .color(theme::dim_text(ui)),
            );
            ui.add_space(4.0);
            match self.catalog.libraries() {
                Err(e) => {
                    ui.label(egui::RichText::new(format!("libraries: {e}")).color(palette.accent));
                }
                Ok(libraries) => {
                    if libraries.is_empty() {
                        ui.label("No libraries yet. Add the first folder below.");
                    }
                    for lib in &libraries {
                        let items = self
                            .stats
                            .as_ref()
                            .and_then(|s| s.per_library.iter().find(|p| p.library_id == lib.id))
                            .map(|p| p.items)
                            .unwrap_or(0);
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&lib.name).strong());
                            ui.label(
                                egui::RichText::new(lib.kind.as_str())
                                    .size(12.0)
                                    .color(theme::dim_text(ui)),
                            );
                            if lib.mature {
                                ui.label(
                                    egui::RichText::new("mature")
                                        .size(12.0)
                                        .color(palette.accent),
                                );
                            }
                            ui.label(
                                egui::RichText::new(format!("{items} items"))
                                    .size(12.0)
                                    .color(theme::dim_text(ui)),
                            );
                        });
                        ui.label(
                            egui::RichText::new(&lib.root)
                                .size(12.0)
                                .color(theme::dim_text(ui)),
                        );
                        ui.horizontal(|ui| {
                            let armed = self.remove_armed.as_deref() == Some(lib.name.as_str());
                            if armed {
                                ui.label(tl!(loc, "Remove this library from the index?"));
                                if ui.small_button(tl!(loc, "Confirm remove")).clicked() {
                                    actions.push(Act::RemoveLibrary(lib.name.clone()));
                                }
                                if ui.small_button(tl!(loc, "Keep")).clicked() {
                                    self.remove_armed = None;
                                }
                            } else {
                                if ui.small_button(tl!(loc, "Scan")).clicked() {
                                    actions.push(Act::ScanLibrary(lib.name.clone()));
                                }
                                if ui.small_button(tl!(loc, "Remove...")).clicked() {
                                    self.remove_armed = Some(lib.name.clone());
                                }
                            }
                        });
                    }
                    ui.add_space(4.0);
                    if ui.button(tl!(loc, "Add library...")).clicked() {
                        actions.push(Act::AddLibrary);
                    }
                }
            }
        });
        ui.add_space(8.0);
        self.propose_card(ui, &palette, actions);
        ui.add_space(8.0);
        theme::card(ui, &palette, Some(palette.accent), &self.decor(), |ui| {
            ui.label(
                egui::RichText::new(tl!(loc, "Settings"))
                    .size(19.0)
                    .strong(),
            );
            ui.add_space(4.0);
            let mut mature = self.settings.mature_visible;
            if ui
                .checkbox(&mut mature, tl!(loc, "Show mature-flagged libraries"))
                .changed()
            {
                self.settings.mature_visible = mature;
                self.save_settings();
                actions.push(Act::Refresh);
            }
            ui.label(
                egui::RichText::new(tl!(loc, "Mature libraries are hidden from the grid, from search and from exports while this is off."))
                .color(theme::dim_text(ui)),
            );
            ui.add_space(6.0);
            let mut min_pages = self.settings.imgdir_min_pages;
            if ui
                .add(
                    egui::Slider::new(&mut min_pages, 1..=20)
                        .text(tl!(loc, "images needed for a page folder")),
                )
                .changed()
            {
                self.settings.imgdir_min_pages = min_pages;
                self.save_settings();
            }
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(tl!(loc, "Last.fm scrobbling"))
                    .size(16.0)
                    .strong(),
            );
            ui.label(
                egui::RichText::new(tl!(loc, "Set LASTFM_API_KEY and LASTFM_API_SECRET in the environment, then paste your username and session key from https://www.last.fm/api/auth . Uses harvested Plex/Jellyfin artist and title when available."))
                .color(theme::dim_text(ui)),
            );
            let mut scrobble_on = self.settings.scrobble_enabled;
            if ui
                .checkbox(&mut scrobble_on, tl!(loc, "Scrobble in-app audio plays"))
                .changed()
            {
                self.settings.scrobble_enabled = scrobble_on;
                self.save_settings();
            }
            if ui
                .add(
                    egui::TextEdit::singleline(&mut self.settings.lastfm_username)
                        .desired_width(200.0)
                        .hint_text(tl!(loc, "Last.fm username")),
                )
                .lost_focus()
            {
                self.save_settings();
            }
            if ui
                .add(
                    egui::TextEdit::singleline(&mut self.settings.lastfm_session_key)
                        .desired_width(320.0)
                        .hint_text(tl!(loc, "session key")),
                )
                .lost_focus()
            {
                self.save_settings();
            }
            let creds = scrobble::api_credentials().is_some();
            ui.label(
                egui::RichText::new(if creds {
                    tl!(loc, "API credentials: found in environment")
                } else {
                    tl!(
                        loc,
                        "API credentials: missing (set LASTFM_API_KEY and LASTFM_API_SECRET)"
                    )
                })
                .size(12.0)
                .color(if creds {
                    palette.kind_audio
                } else {
                    palette.accent
                }),
            );
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(tl!(loc, "Audio visualizer"))
                    .size(16.0)
                    .strong(),
            );
            ui.label(
                egui::RichText::new(tl!(loc, "Built-in WebGL visualizer needs no extra install. Optional: butterchurn-mcp at http://127.0.0.1:10879 (just web) for MilkDrop and more shaders."))
                .color(theme::dim_text(ui)),
            );
            if ui
                .add(
                    egui::TextEdit::singleline(&mut self.settings.butterchurn_web_url)
                        .desired_width(320.0)
                        .hint_text(tl!(loc, "leave empty for built-in only")),
                )
                .lost_focus()
            {
                self.save_settings();
            }
            ui.horizontal(|ui| {
                ui.label(tl!(loc, "Engine:"));
                if ui
                    .selectable_label(
                        self.settings.visualizer_engine == "shader",
                        tl!(loc, "GLSL shader"),
                    )
                    .clicked()
                {
                    self.settings.visualizer_engine = "shader".to_string();
                    self.save_settings();
                }
                if ui
                    .selectable_label(
                        self.settings.visualizer_engine == "butterchurn",
                        tl!(loc, "MilkDrop / butterchurn"),
                    )
                    .clicked()
                {
                    self.settings.visualizer_engine = "butterchurn".to_string();
                    self.save_settings();
                }
            });
            if self.settings.visualizer_engine == "shader" {
                let current = crate::viz_stream::normalize_builtin_scene(
                    self.settings.visualizer_scene.trim(),
                );
                let scenes = crate::viz_stream::builtin_scenes();
                ui.horizontal_wrapped(|ui| {
                    for (id, name, _) in scenes {
                        if ui
                            .selectable_label(current == *id, *name)
                            .on_hover_text(*id)
                            .clicked()
                        {
                            self.settings.visualizer_scene = (*id).to_string();
                            self.save_settings();
                        }
                    }
                });
                ui.label(
                    egui::RichText::new(tlf!(loc, "Keys 1-{max} switch scenes in the browser window. butterchurn-mcp: more scenes in Toolbox.", "max" => crate::viz_stream::builtin_scenes().len().min(9).to_string().as_str()))
                    .small()
                    .color(theme::dim_text(ui)),
                );
            }
            ui.add_space(6.0);
            ui.label(egui::RichText::new(tl!(loc, "Skin")).size(16.0).strong());
            ui.label(
                egui::RichText::new(tl!(
                    loc,
                    "Eleven curated palettes. Everything repaints at once."
                ))
                .color(theme::dim_text(ui)),
            );
            ui.add_space(2.0);
            for skin in SkinId::ALL {
                let selected = self.skin == skin;
                ui.horizontal(|ui| {
                    skin_swatch(ui, &skin.palette(), selected);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(skin.label()).strong());
                        ui.label(
                            egui::RichText::new(skin.blurb())
                                .size(12.0)
                                .color(theme::dim_text(ui)),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if selected {
                            ui.label(
                                egui::RichText::new("active")
                                    .size(12.0)
                                    .color(self.palette().accent),
                            );
                        } else if ui.small_button("use").clicked() {
                            actions.push(Act::Skin(skin));
                        }
                    });
                });
                ui.add_space(2.0);
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(format!("Zoom {:.0}%", self.zoom * 100.0));
                if ui.small_button("100%").clicked() {
                    actions.push(Act::ZoomReset);
                }
                ui.label("Ctrl + mouse wheel zooms anywhere");
            });
            let mut zoom_pct = self.zoom * 100.0;
            if ui
                .add(egui::Slider::new(&mut zoom_pct, 75.0..=150.0).text("zoom %"))
                .changed()
            {
                self.set_zoom(ctx, zoom_pct / 100.0);
            }
            let mut border = self.settings.border_width;
            if ui
                .add(egui::Slider::new(&mut border, 1.0..=3.0).text("card border"))
                .changed()
            {
                self.settings.border_width = border;
                self.save_settings();
            }
            let mut backdrop = self.settings.backdrop_amount * 100.0;
            if ui
                .add(egui::Slider::new(&mut backdrop, 0.0..=200.0).text("backdrop pattern %"))
                .changed()
            {
                self.settings.backdrop_amount = backdrop / 100.0;
                self.save_settings();
            }
            ui.add_space(6.0);
            let loc = self.locale();
            ui.label(
                egui::RichText::new(tl!(loc, "Language"))
                    .size(16.0)
                    .strong(),
            );
            ui.horizontal_wrapped(|ui| {
                let current = self.settings.locale.trim().to_ascii_lowercase();
                if ui
                    .selectable_label(current == "auto", tl!(loc, "Auto (system)"))
                    .clicked()
                    && current != "auto"
                {
                    self.settings.locale = "auto".to_string();
                    self.save_settings();
                }
                for (code, label) in [
                    ("en", "English"),
                    ("de", "Deutsch"),
                    ("es", "Espanol"),
                    ("fr", "Francais"),
                    ("ja", "Japanese (ja)"),
                    ("ko", "Korean (ko)"),
                    ("zh", "Chinese (zh)"),
                ] {
                    let on = current == code;
                    if ui.selectable_label(on, label).clicked() && !on {
                        self.settings.locale = code.to_string();
                        self.save_settings();
                    }
                }
            });
            ui.label(
                egui::RichText::new(tl!(loc, "Fit page: wheel turns pages (Ctrl + wheel zooms the window). Fit width: wheel pans vertically on the page; Ctrl + wheel zooms the page."))
                    .size(12.0)
                    .color(theme::dim_text(ui)),
            );
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(tl!(loc, "Card edges"))
                    .size(16.0)
                    .strong(),
            );
            ui.horizontal_wrapped(|ui| {
                let use_skin = self.settings.card_decor.is_empty();
                if ui
                    .selectable_label(use_skin, tl!(loc, "Use skin default"))
                    .clicked()
                {
                    self.settings.card_decor.clear();
                    self.save_settings();
                }
                for style in CardDecorStyle::ALL {
                    let on = CardDecorStyle::parse(&self.settings.card_decor) == Some(style);
                    if ui.selectable_label(on, style.label()).clicked() && !on {
                        self.settings.card_decor = style.id().to_string();
                        self.save_settings();
                    }
                }
            });
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(tl!(loc, "Background pattern"))
                    .size(16.0)
                    .strong(),
            );
            ui.horizontal_wrapped(|ui| {
                let use_skin = self.settings.backdrop.is_empty();
                if ui
                    .selectable_label(use_skin, tl!(loc, "Use skin default"))
                    .clicked()
                {
                    self.settings.backdrop.clear();
                    self.save_settings();
                }
                for style in BackdropStyle::ALL {
                    let on = BackdropStyle::parse(&self.settings.backdrop) == Some(style);
                    if ui.selectable_label(on, style.label()).clicked() && !on {
                        self.settings.backdrop = style.id().to_string();
                        self.save_settings();
                    }
                }
            });
        });
        ui.add_space(8.0);
        self.agentic_card(ui, &palette);
        ui.add_space(8.0);
        theme::card(ui, &palette, None, &self.decor(), |ui| {
            ui.label(egui::RichText::new("Storage").strong());
            ui.label(format!("Home: {}", self.catalog.paths().home().display()));
            ui.label(format!(
                "Catalogue: {}",
                self.catalog.paths().db_file().display()
            ));
            ui.label(format!(
                "Cover cache: {}",
                self.catalog.paths().covers_dir().display()
            ));
            ui.label(
                egui::RichText::new(
                    "Scanning never writes into a library. Covers, caches and manifests live here.",
                )
                .color(theme::dim_text(ui)),
            );
        });
    }

    /// LLM provider, model picker, keys and test. The file is shared across
    /// craft apps; discovery and the live test run on worker threads.
    fn llm_card(&mut self, ui: &mut egui::Ui, palette: &SkinPalette, actions: &mut Vec<Act>) {
        let loc = self.locale();
        theme::card(ui, palette, Some(palette.accent), &self.decor(), |ui| {
            ui.label(egui::RichText::new("LLM and chat").size(19.0).strong());
            ui.label(
                egui::RichText::new(
                    "One provider for every craft app: this page reads and writes the shared file, \
                     so the pick here is the pick everywhere. Local models stay on this machine; \
                     a cloud provider sends catalogue excerpts with the chat.",
                )
                .color(theme::dim_text(ui)),
            );
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Provider").strong());
            ui.horizontal_wrapped(|ui| {
                for provider in LlmProvider::ALL {
                    let selected = self.llm.provider_enum() == provider;
                    if ui
                        .selectable_label(selected, provider.label())
                        .on_hover_text(provider.id())
                        .clicked()
                    {
                        actions.push(Act::LlmProvider(provider));
                    }
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Model");
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.llm.model)
                        .desired_width(240.0)
                        .hint_text("pick below, or type a name"),
                );
                if response.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && !self.llm.model.trim().is_empty()
                {
                    actions.push(Act::LlmUseModel(self.llm.model.trim().to_string()));
                }
                if ui
                    .small_button(if self.llm_scanning {
                        "Scanning..."
                    } else {
                        "Discover"
                    })
                    .clicked()
                {
                    actions.push(Act::LlmDiscover);
                }
            });
            if !self.llm_models.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for found in self.llm_models.clone() {
                        let mut label = found.name.clone();
                        if let Some(gb) = found.size_gb {
                            label.push_str(&format!(" ({gb:.1} GB)"));
                        }
                        if found.resident {
                            label.push_str(" [VRAM]");
                        }
                        if ui.small_button(label).clicked() {
                            actions.push(Act::LlmUseModel(found.name.clone()));
                        }
                    }
                });
            } else if let Some(error) = self.llm_scan_error.clone() {
                ui.label(egui::RichText::new(format!("discovery: {error}")).color(palette.accent));
            }
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Classification").strong());
            ui.label(
                egui::RichText::new(
                    "Which pair the drive scan proposes with. Empty follows the chat pair above.",
                )
                .color(theme::dim_text(ui)),
            );
            {
                let (eff_provider, eff_model) = self.llm.classifier();
                let eff_text = if eff_model.trim().is_empty() {
                    format!("{} | no model", eff_provider.id())
                } else {
                    format!("{} | {}", eff_provider.id(), eff_model.trim())
                };
                ui.horizontal(|ui| {
                    ui.label("Effective:");
                    ui.label(egui::RichText::new(eff_text).strong());
                    let overriding = !self.llm.classify_provider.trim().is_empty()
                        || !self.llm.classify_model.trim().is_empty();
                    if overriding && ui.small_button("Follow chat").clicked() {
                        actions.push(Act::LlmClassifierClear);
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                for provider in LlmProvider::ALL {
                    let selected =
                        LlmProvider::parse(&self.llm.classify_provider) == Some(provider);
                    if ui
                        .selectable_label(selected, provider.label())
                        .on_hover_text(provider.id())
                        .clicked()
                    {
                        actions.push(Act::LlmClassifierProvider(provider));
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label("Model");
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.llm.classify_model)
                        .desired_width(240.0)
                        .hint_text("empty = same as chat"),
                );
                if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.llm.classify_model = self.llm.classify_model.trim().to_string();
                    actions.push(Act::LlmSave);
                }
            });
            ui.add_space(4.0);
            let provider = self.llm.provider_enum();
            if provider.local() {
                ui.label(
                    egui::RichText::new("Local provider: no key needed.")
                        .size(12.0)
                        .color(theme::dim_text(ui)),
                );
                if provider == LlmProvider::Ollama {
                    ui.horizontal(|ui| {
                        ui.label("Endpoint");
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut self.llm.ollama_endpoint)
                                    .desired_width(260.0),
                            )
                            .lost_focus()
                        {
                            actions.push(Act::LlmSave);
                        }
                    });
                }
                if provider == LlmProvider::LmStudio {
                    ui.horizontal(|ui| {
                        ui.label("Endpoint");
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut self.llm.lmstudio_endpoint)
                                    .desired_width(260.0),
                            )
                            .lost_focus()
                        {
                            actions.push(Act::LlmSave);
                        }
                    });
                }
            } else {
                ui.label(egui::RichText::new("API key (BYOK)").strong());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.llm_key_input)
                            .password(true)
                            .desired_width(260.0)
                            .hint_text("empty every launch; empty keeps the stored one"),
                    );
                    if ui.small_button("Save key").clicked() {
                        actions.push(Act::LlmSaveKey);
                    }
                    if ui.small_button("Forget").clicked() {
                        actions.push(Act::LlmForgetKey);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for (id, present) in self.llm.keys_present() {
                        let text = if present {
                            format!("{id}: SET")
                        } else {
                            format!("{id}: -")
                        };
                        ui.label(egui::RichText::new(text).size(12.0).color(if present {
                            palette.accent
                        } else {
                            theme::dim_text(ui)
                        }));
                    }
                });
                if provider == LlmProvider::Custom {
                    ui.horizontal(|ui| {
                        ui.label("Endpoint");
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut self.llm.custom_endpoint)
                                    .desired_width(260.0)
                                    .hint_text("https://host:port"),
                            )
                            .lost_focus()
                        {
                            actions.push(Act::LlmSave);
                        }
                    });
                }
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui
                    .small_button(if self.llm_testing {
                        "Testing..."
                    } else {
                        "Test connection"
                    })
                    .clicked()
                {
                    actions.push(Act::LlmTest);
                }
                if let Some(out) = self.llm_test_out.clone() {
                    ui.label(out);
                }
            });
            ui.add_space(4.0);
            let mut tools = self.llm.tools_enabled;
            if ui
                .checkbox(&mut tools, "Chat may call read-only tools")
                .changed()
            {
                self.llm.tools_enabled = tools;
                actions.push(Act::LlmSave);
            }
            let mut transcripts = self.llm.save_transcripts;
            if ui
                .checkbox(
                    &mut transcripts,
                    tl!(loc, "Keep chat transcripts (per-day files, no keys)"),
                )
                .changed()
            {
                self.llm.save_transcripts = transcripts;
                actions.push(Act::LlmSave);
            }
            ui.horizontal(|ui| {
                ui.label(tl!(loc, "Chat instructions"));
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.llm.user_extra_prompt)
                            .desired_width(320.0)
                            .hint_text(tl!(loc, "optional extra instructions for the chat")),
                    )
                    .lost_focus()
                {
                    actions.push(Act::LlmSave);
                }
            });
        });
    }

    /// Rebuild the metadata cache when the selection changes. Folders show
    /// counts from a fresh browse; items show the full catalogue record.
    fn refresh_metadata(&mut self) {
        let key = self.selection.as_ref().map(|s| s.key.clone());
        if key == self.inspect_key {
            return;
        }
        let loc = self.locale();
        self.inspect_key = key.clone();
        self.inspect_rows.clear();
        self.inspect_sources.clear();
        self.inspect_title.clear();
        self.inspect_sub.clear();
        self.inspect_kind.clear();
        self.inspect_description.clear();
        let Some(sel) = self.selection.clone() else {
            return;
        };
        self.inspect_title = sel.title;
        self.inspect_sub = sel.subtitle;
        match &sel.open {
            library::SelOpen::Folder => {
                self.inspect_kind = "Folder".to_string();
                if let Ok(view) = self.catalog.browse(Some(&sel.key)) {
                    self.inspect_rows.push((
                        tl!(loc, "Contents"),
                        tlf!(
                            loc,
                            "{folders}, {items}",
                            "folders" => tln!(loc, "{n} folder", "{n} folders", view.total_folders as i64).as_str(),
                            "items" => tln!(loc, "{n} item", "{n} items", view.total_items as i64).as_str()
                        ),
                    ));
                }
                if let Some(lib) = &sel.library {
                    self.inspect_rows.push((tl!(loc, "Library"), lib.clone()));
                }
                let rel = sel.key.split_once('|').map(|(_, r)| r.to_string());
                if let Some(rel) = rel {
                    if !rel.is_empty() {
                        self.inspect_rows.push((tl!(loc, "Path"), rel));
                    }
                }
            }
            library::SelOpen::Read | library::SelOpen::Launch => {
                match self.catalog.item(&sel.key) {
                    Ok(item) => {
                        self.inspect_kind = item.kind.as_str().to_string();
                        self.inspect_rows
                            .push((tl!(loc, "Library"), item.library.clone()));
                        self.inspect_rows
                            .push((tl!(loc, "Location"), item.rel.clone()));
                        self.inspect_rows
                            .push((tl!(loc, "Size"), human_bytes(item.size)));
                        if let Some(pages) = item.page_count {
                            self.inspect_rows
                                .push((tl!(loc, "Pages"), pages.to_string()));
                        }
                        if let Some(series) = &item.series {
                            if !series.is_empty() {
                                self.inspect_rows.push((tl!(loc, "Series"), series.clone()));
                            }
                        }
                        if let Some(info) = &item.classical {
                            if let Some(composer) = &info.composer {
                                self.inspect_rows
                                    .push((tl!(loc, "Composer"), composer.clone()));
                            }
                            if let Some(work) = &info.work {
                                if !work.is_empty() {
                                    self.inspect_rows.push((tl!(loc, "Work"), work.clone()));
                                }
                            }
                            if let Some(cat) = &info.catalogue {
                                self.inspect_rows.push((tl!(loc, "Opus"), cat.clone()));
                            }
                            if let Some(n) = info.movement_no {
                                let label = match &info.movement_title {
                                    Some(t) if !t.is_empty() => format!("{n}. {t}"),
                                    _ => n.to_string(),
                                };
                                self.inspect_rows.push((tl!(loc, "Movement"), label));
                            }
                            if let Some(perf) = &info.performer {
                                self.inspect_rows
                                    .push((tl!(loc, "Performer"), perf.clone()));
                            }
                            if let Some(cond) = &info.conductor {
                                self.inspect_rows
                                    .push((tl!(loc, "Conductor"), cond.clone()));
                            }
                            if let Some(sol) = &info.soloist {
                                self.inspect_rows.push((tl!(loc, "Soloist"), sol.clone()));
                            }
                            for orch in &info.orchestras {
                                self.inspect_rows
                                    .push((tl!(loc, "Orchestra"), orch.clone()));
                            }
                            if let Some(year) = info.year {
                                self.inspect_rows.push((tl!(loc, "Year"), year.to_string()));
                            }
                        }
                        self.inspect_rows
                            .push((tl!(loc, "Container"), item.container.as_str().to_string()));
                        if item.kind.is_handed_off() {
                            if let Ok(path) = self.catalog.item_file(&sel.key) {
                                self.inspect_rows
                                    .push((tl!(loc, "File"), path.display().to_string()));
                            }
                            self.inspect_rows.push((
                                tl!(loc, "Playable"),
                                if item.readable {
                                    tl!(loc, "yes")
                                } else {
                                    tl!(loc, "no (missing on disk)")
                                },
                            ));
                        } else {
                            self.inspect_rows.push((
                                tl!(loc, "Readable pages"),
                                if item.readable {
                                    tl!(loc, "yes")
                                } else {
                                    tl!(loc, "no (tool or container)")
                                },
                            ));
                        }
                    }
                    Err(e) => {
                        self.inspect_rows
                            .push((tl!(loc, "Lookup failed"), e.to_string()));
                    }
                }
                for row in self.catalog.item_external_metadata(&sel.key) {
                    self.inspect_rows.push(row);
                }
                self.inspect_sources = self
                    .catalog
                    .item_enrichment_sources(&sel.key)
                    .unwrap_or_default();
            }
        }
        self.promote_metadata_description();
    }

    fn promote_metadata_description(&mut self) {
        if !self.inspect_sub.is_empty() && self.inspect_description.is_empty() {
            self.inspect_description = self.inspect_sub.clone();
            self.inspect_sub.clear();
        }
        let Some(idx) = self.inspect_rows.iter().position(|(k, _)| {
            matches!(
                k.to_ascii_lowercase().as_str(),
                "description" | "summary" | "overview" | "plot" | "synopsis"
            )
        }) else {
            return;
        };
        let (_, body) = self.inspect_rows.remove(idx);
        if body.trim().is_empty() {
            return;
        }
        if self.inspect_description.is_empty() {
            self.inspect_description = body;
        } else {
            self.inspect_description.push_str("\n\n");
            self.inspect_description.push_str(&body);
        }
    }

    /// Metadata tab: fields for the single-click selection, plus an
    /// Open button. Selecting never navigates; only this button, Enter or a
    /// double-click opens.
    fn show_metadata(
        &mut self,
        ui: &mut egui::Ui,
        _rect: egui::Rect,
        palette: &SkinPalette,
        actions: &mut Vec<Act>,
    ) {
        let loc = self.locale();
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
        let decor = self.decor();
        theme::card(ui, palette, None, &decor, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(tl!(loc, "Metadata"))
                        .size(17.0)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.selection.is_some() && ui.small_button(tl!(loc, "Open")).clicked() {
                        actions.push(Act::OpenSelection);
                    }
                });
            });
            if self.selection.is_none() {
                ui.label(
                    egui::RichText::new(
                        tl!(loc, "Single-click any card or tree node to inspect it here. Double-click or Enter opens it."),
                    )
                    .color(theme::dim_text(ui)),
                );
                return;
            }
            self.refresh_metadata();
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(self.inspect_kind.clone()).strong());
                    ui.label(egui::RichText::new(self.inspect_title.clone()).size(16.0));
                    if !self.inspect_description.is_empty() {
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new("Description").strong());
                        ui.label(&self.inspect_description);
                    } else if !self.inspect_sub.is_empty() {
                        ui.label(
                            egui::RichText::new(self.inspect_sub.clone())
                                .color(theme::dim_text(ui)),
                        );
                    }
                    ui.add_space(6.0);
                    egui::Grid::new("metadata_grid")
                        .num_columns(2)
                        .spacing([8.0, 4.0])
                        .show(ui, |ui| {
                            for (k, v) in self.inspect_rows.clone() {
                                ui.label(egui::RichText::new(k).color(theme::dim_text(ui)));
                                ui.label(v);
                                ui.end_row();
                            }
                        });
                    if !self.inspect_sources.is_empty() {
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("Enrichment sources").strong());
                        let now = chrono::Utc::now();
                        let busy = self.harvest_busy.clone();
                        for (source, harvested_at) in self.inspect_sources.clone() {
                            let stale = magpiecraft_core::is_enrichment_stale(
                                &harvested_at,
                                now,
                                magpiecraft_core::DEFAULT_ENRICHMENT_STALE_DAYS,
                            );
                            let stamp = short_timestamp(&harvested_at);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("{source} ({stamp})"))
                                        .size(11.5)
                                        .color(theme::dim_text(ui)),
                                );
                                if stale {
                                    ui.label(
                                        egui::RichText::new("[STALE]")
                                            .size(11.0)
                                            .strong()
                                            .color(palette.accent),
                                    );
                                }
                                let running = busy.as_deref() == Some(source.as_str());
                                let can_run = busy.is_none() && source != "audible";
                                if ui
                                    .add_enabled(
                                        can_run,
                                        egui::Button::new(if running {
                                            "Harvesting..."
                                        } else {
                                            "Re-harvest"
                                        })
                                        .small(),
                                    )
                                    .clicked()
                                {
                                    actions.push(Act::Harvest(source));
                                }
                            });
                        }
                    }
                    ui.add_space(8.0);
                    if ui.button(tl!(loc, "Open")).clicked() {
                        actions.push(Act::OpenSelection);
                    }
                });
        });
    }

    /// Chat pane inside the right sidebar (wraps; does not cover the browser).
    fn show_chat(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        palette: &SkinPalette,
        actions: &mut Vec<Act>,
    ) {
        let loc = self.locale();
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
        let decor = self.decor();
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ui.set_clip_rect(rect);
            ui.set_max_height(rect.height());
            theme::card(ui, palette, None, &decor, |ui| {
                ui.horizontal(|ui| {
                    let pill = if self.llm.model.trim().is_empty() {
                        "no model".to_string()
                    } else {
                        // Canonical id, not the raw string: another app may have
                        // stored an alias like "local".
                        format!("{} | {}", self.llm.provider_enum().id(), self.llm.model)
                    };
                    if ui.small_button(pill).clicked() {
                        actions.push(Act::GoSettings);
                    }
                    let estimate = self.chat.last_prompt.len() / 4;
                    ui.label(
                        egui::RichText::new(format!("~{estimate}/16384"))
                            .size(12.0)
                            .color(theme::dim_text(ui)),
                    );
                });
                ui.horizontal(|ui| {
                    if ui.small_button(tl!(loc, "Prompt")).clicked() {
                        actions.push(Act::ChatPrompt);
                    }
                    let mut tools = self.llm.tools_enabled;
                    if ui.checkbox(&mut tools, tl!(loc, "Tools")).changed() {
                        self.llm.tools_enabled = tools;
                        actions.push(Act::LlmSave);
                    }
                    if ui.small_button(tl!(loc, "Clear")).clicked() {
                        actions.push(Act::ChatClear);
                    }
                    if ui.small_button(tl!(loc, "Close")).clicked() {
                        actions.push(Act::ToggleChat);
                    }
                });
                if !self.llm.provider_enum().local() {
                    ui.label(
                        egui::RichText::new(format!(
                            "This chat sends catalogue excerpts to {}",
                            self.llm.provider
                        ))
                        .size(12.0)
                        .color(palette.accent),
                    );
                }
                if self.chat.show_prompt {
                    egui::Window::new("Prompt sent to the model")
                        .resizable(true)
                        .show(ui.ctx(), |ui| {
                            egui::ScrollArea::vertical().show(ui, |ui| {
                                ui.label(format!("~{} tokens", self.chat.last_prompt.len() / 4));
                                ui.monospace(&self.chat.last_prompt);
                            });
                        });
                }
                const INPUT_ROWS_H: f32 = 56.0;
                let scroll_h = (ui.available_height() - INPUT_ROWS_H).max(72.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .max_height(scroll_h)
                    .show(ui, |ui| {
                        if self.chat.lines.is_empty() {
                            ui.label(
                                egui::RichText::new(
                                    tl!(loc, "Ask about your collection. Grounded in this catalogue, never the internet. Reads run read-only tools; writes live in the app, the CLI and MCP."),
                                )
                                .color(theme::dim_text(ui)),
                            );
                        }
                        for line in self.chat.lines.clone() {
                            match line {
                                ChatLine::User(text) => {
                                    ui.label(egui::RichText::new("You").strong());
                                    ui.label(&text);
                                }
                                ChatLine::Assistant(text) => {
                                    ui.label(egui::RichText::new("Magpie").color(palette.accent));
                                    ui.label(&text);
                                }
                                ChatLine::Tool { name, args, result } => {
                                    egui::CollapsingHeader::new(format!("tool: {name}")).show(
                                        ui,
                                        |ui| {
                                            ui.label(args.to_string());
                                            ui.label(crate::chat::truncate_result(&result));
                                        },
                                    );
                                }
                                ChatLine::Error(text) => {
                                    ui.label(egui::RichText::new(text).color(palette.accent));
                                }
                            }
                            ui.add_space(4.0);
                        }
                        if self.chat.busy {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                if ui.small_button(tl!(loc, "Cancel")).clicked() {
                                    self.chat.cancel();
                                }
                            });
                        }
                    });
                ui.separator();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    if ui.button(tl!(loc, "Send")).clicked() && !self.chat.busy {
                        actions.push(Act::ChatSend);
                    }
                    let response = ui.add(
                        egui::TextEdit::multiline(&mut self.chat.input)
                            .desired_rows(2)
                            .hint_text(tl!(loc, "Ask about your collection (Enter sends, Shift+Enter newline)")),
                    );
                    if response.has_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift)
                        && !self.chat.busy
                    {
                        actions.push(Act::ChatSend);
                    }
                });
            });
        });
    }

    /// How agents use this app without any LLM key: MCP over stdio.
    fn agentic_card(&self, ui: &mut egui::Ui, palette: &SkinPalette) {
        theme::card(ui, palette, None, &self.decor(), |ui| {
            ui.label(egui::RichText::new("Agentic DE coop (MCP)").strong());
            ui.label(
                egui::RichText::new(
                    "Agents in Antigravity, Claude or Cursor drive this app over MCP stdio: \
                     tools, skills and the catalogue, no LLM key needed.",
                )
                .color(theme::dim_text(ui)),
            );
            ui.label("magpiecraft-mcp mcp");
            ui.label(".\\start.ps1 -Mcp");
        });
    }

    /// Media drives and the proposal scan. Roots are plain drive letters (one
    /// per line, for example E:). Level-2 folders of "Multimedia Files" become
    /// library proposals with a pattern kind guess; unknown rows stay for the AI
    /// pass or manual correction. Confirming adds a real library.
    fn propose_card(&mut self, ui: &mut egui::Ui, palette: &SkinPalette, actions: &mut Vec<Act>) {
        let loc = self.locale();
        theme::card(ui, palette, None, &self.decor(), |ui| {
            ui.label(egui::RichText::new("Media drives").size(19.0).strong());
            ui.label(egui::RichText::new("One drive letter per line. The scan reads the level-1 media folder on each drive and proposes one library per level-2 folder. Confirming adds the library; nothing is created by the scan itself.").color(theme::dim_text(ui)));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Roots");
                ui.add(
                    egui::TextEdit::multiline(&mut self.drive_roots_text)
                        .desired_rows(2)
                        .desired_width(120.0)
                        .hint_text("E:\nF:"),
                );
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(tl!(loc, "Folder"));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.settings.media_folder)
                                .desired_width(180.0),
                        );
                    });
                    ui.horizontal(|ui| {
                        if ui.small_button("Save drives").clicked() {
                            self.settings.drive_roots = self
                                .drive_roots_text
                                .lines()
                                .map(|l| l.trim().to_string())
                                .filter(|l| !l.is_empty())
                                .collect();
                            self.save_settings();
                            self.drive_roots_text = self.settings.drive_roots.join("\n");
                        }
                        if ui
                            .small_button(if self.drive_propose_busy {
                                "Scanning..."
                            } else {
                                "Scan drives"
                            })
                            .clicked()
                        {
                            actions.push(Act::ScanDrives);
                        }
                    });
                });
            });
            if let Some(report) = self.drive_proposals.clone() {
                if report.get("ok").and_then(Value::as_bool) != Some(true) {
                    ui.label(
                        egui::RichText::new(format!(
                            "scan failed: {}",
                            report
                                .get("error")
                                .and_then(Value::as_str)
                                .unwrap_or("unknown")
                        ))
                        .color(palette.accent),
                    );
                } else {
                    let proposals = report
                        .get("proposals")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    let known = proposals
                        .iter()
                        .filter(|p| p.get("kind").and_then(Value::as_str).is_some())
                        .count();
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "{} proposals, {} with a kind guess",
                            proposals.len(),
                            known
                        ));
                        if !proposals.is_empty() && ui.small_button("Add all known").clicked() {
                            actions.push(Act::ProposeAddAll);
                        }
                    });
                    ui.horizontal(|ui| {
                        let unknown = proposals
                            .iter()
                            .filter(|p| {
                                let overridden = p
                                    .get("path")
                                    .and_then(Value::as_str)
                                    .is_some_and(|path| self.propose_kinds.contains_key(path));
                                !overridden
                                    && p.get("kind")
                                        .and_then(Value::as_str)
                                        .is_none_or(|k| k == "unknown" || k.trim().is_empty())
                            })
                            .count();
                        if self.classify_busy {
                            ui.label("Classifying with the AI pair...");
                            if ui.small_button(tl!(loc, "Cancel")).clicked() {
                                actions.push(Act::CancelClassify);
                            }
                        } else if unknown > 0
                            && ui
                                .small_button(format!("AI-classify {unknown} unknown"))
                                .clicked()
                        {
                            actions.push(Act::ClassifyUnknowns);
                        }
                    });
                    for p in &proposals {
                        let Some(root) = p.get("path").and_then(Value::as_str) else {
                            continue;
                        };
                        let name = p.get("name").and_then(Value::as_str).unwrap_or("?");
                        let guessed = p.get("kind").and_then(Value::as_str).map(str::to_string);
                        let chosen = self
                            .propose_kinds
                            .get(root)
                            .cloned()
                            .or_else(|| guessed.clone())
                            .unwrap_or_else(|| "unknown".to_string());
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(name).strong());
                            ui.label(
                                egui::RichText::new(root)
                                    .size(12.0)
                                    .color(theme::dim_text(ui)),
                            );
                        });
                        ui.horizontal_wrapped(|ui| {
                            for kind in [
                                "comics",
                                "manga",
                                "magazines",
                                "video",
                                "audio",
                                "ebook",
                                "photo",
                                "other",
                            ] {
                                if ui.selectable_label(chosen == kind, kind).clicked() {
                                    self.propose_kinds
                                        .insert(root.to_string(), kind.to_string());
                                }
                            }
                            let reason = p.get("reason").and_then(Value::as_str).unwrap_or("");
                            let conf = p.get("confidence").and_then(Value::as_f64).unwrap_or(0.0);
                            ui.label(
                                egui::RichText::new(format!("{reason} ({:.0}%)", conf * 100.0))
                                    .size(12.0)
                                    .color(theme::dim_text(ui)),
                            );
                        });
                        if let Some(samples) = p.get("samples").and_then(Value::as_array) {
                            let shown: Vec<&str> =
                                samples.iter().filter_map(Value::as_str).take(3).collect();
                            if !shown.is_empty() {
                                ui.label(
                                    egui::RichText::new(shown.join(", "))
                                        .size(12.0)
                                        .color(theme::dim_text(ui)),
                                );
                            }
                        }
                        ui.horizontal(|ui| {
                            let ready = chosen != "unknown";
                            if ui
                                .add_enabled(
                                    ready,
                                    egui::Button::new(if ready {
                                        "Add library"
                                    } else {
                                        "Pick a kind first"
                                    }),
                                )
                                .clicked()
                            {
                                actions.push(Act::ProposeAdd {
                                    name: name.to_string(),
                                    root: root.to_string(),
                                    kind: chosen.clone(),
                                });
                            }
                        });
                    }
                    if let Some(warnings) = report.get("warnings").and_then(Value::as_array) {
                        for w in warnings.iter().filter_map(Value::as_str) {
                            ui.label(egui::RichText::new(format!("! {w}")).color(palette.accent));
                        }
                    }
                }
            } else if self.drive_propose_busy {
                ui.label("Scanning drives...");
            }
        });
    }

    /// Best-effort one-line title for an organise entry of any shape.
    fn card_title(value: &serde_json::Value) -> String {
        for key in ["title", "name", "label", "key", "id", "path"] {
            if let Some(text) = value.get(key).and_then(serde_json::Value::as_str) {
                if !text.trim().is_empty() {
                    return text.to_string();
                }
            }
        }
        "item".to_string()
    }

    fn paint_drive_health_card(
        &self,
        ui: &mut egui::Ui,
        palette: &SkinPalette,
        actions: &mut Vec<Act>,
        title: &str,
        subtitle: Option<&str>,
    ) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(title).size(16.0).strong());
            if ui
                .small_button(if self.drive_busy {
                    "Checking..."
                } else {
                    "Check drives"
                })
                .clicked()
            {
                actions.push(Act::CheckDrives);
            }
        });
        if let Some(text) = subtitle {
            ui.label(
                egui::RichText::new(text)
                    .size(12.0)
                    .color(theme::dim_text(ui)),
            );
        }
        let Some(report) = self.drive_report.clone() else {
            ui.label(
                egui::RichText::new(
                    "Live probe: physical disk health, free space, and library mapping.",
                )
                .color(theme::dim_text(ui)),
            );
            if self.drive_busy {
                ui.spinner();
                ui.label("Checking drives...");
            }
            return;
        };
        if report.get("ok").and_then(Value::as_bool) == Some(false) {
            ui.label(
                egui::RichText::new(format!(
                    "Drive check failed: {}",
                    report
                        .get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown")
                ))
                .color(palette.accent),
            );
            return;
        }
        if let Some(source) = report.get("source").and_then(Value::as_str) {
            ui.label(
                egui::RichText::new(format!("Source: {source}"))
                    .size(11.0)
                    .color(theme::dim_text(ui)),
            );
        }
        let drives = report
            .get("drives")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let volumes = report
            .get("volumes")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let gb = 1024.0 * 1024.0 * 1024.0;
        for drive in &drives {
            let name = drive.get("name").and_then(Value::as_str).unwrap_or("?");
            let health = drive.get("health").and_then(Value::as_str).unwrap_or("?");
            let id = drive.get("id").and_then(|v| {
                v.as_str()
                    .map(str::to_string)
                    .or_else(|| v.as_u64().map(|n| n.to_string()))
            });
            let counters = drive
                .get("counters_known")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let detail = if counters {
                format!(
                    " wear {}%  temp {}C  hours {}",
                    drive
                        .get("wear_percent")
                        .and_then(Value::as_u64)
                        .map(|w| w.to_string())
                        .unwrap_or_else(|| "?".to_string()),
                    drive
                        .get("temp_c")
                        .and_then(Value::as_i64)
                        .map(|t| t.to_string())
                        .unwrap_or_else(|| "?".to_string()),
                    drive
                        .get("power_on_hours")
                        .and_then(Value::as_u64)
                        .map(|h| h.to_string())
                        .unwrap_or_else(|| "?".to_string())
                )
            } else {
                " counters unknown".to_string()
            };
            let line = format!("{name}  {health}{detail}");
            ui.label(if health.eq_ignore_ascii_case("healthy") {
                egui::RichText::new(line)
            } else {
                egui::RichText::new(format!("! {line}"))
                    .strong()
                    .color(palette.accent)
            });
            for vol in volumes.iter().filter(|v| {
                id.as_ref().is_some_and(|d| {
                    v.get("disk").and_then(|x| {
                        x.as_str()
                            .map(str::to_string)
                            .or_else(|| x.as_u64().map(|n| n.to_string()))
                    }) == Some(d.clone())
                })
            }) {
                let label = vol
                    .get("label")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .or_else(|| {
                        vol.get("letter")
                            .and_then(Value::as_str)
                            .map(|l| format!("drive {l}"))
                    })
                    .unwrap_or_else(|| "volume".to_string());
                let (size, free) = Self::json_vol_size_free(vol);
                if let (Some(size), Some(free)) = (size, free) {
                    if size > 0 {
                        let used = 1.0 - free as f32 / size as f32;
                        ui.horizontal(|ui| {
                            ui.label(format!(
                                "{}  {:.1} GB free of {:.1} GB",
                                label,
                                free as f32 / gb,
                                size as f32 / gb
                            ));
                            ui.add(
                                egui::ProgressBar::new(used.clamp(0.0, 1.0)).desired_width(140.0),
                            );
                        });
                    }
                } else {
                    ui.label(label);
                }
            }
        }
        for note in &self.drive_growth_notes {
            ui.label(
                egui::RichText::new(format!("! {note}"))
                    .size(12.0)
                    .color(palette.accent),
            );
        }
        if let Some(warnings) = report.get("warnings").and_then(Value::as_array) {
            if warnings.is_empty() && self.drive_growth_notes.is_empty() {
                ui.label("No drive warnings.");
            }
            for w in warnings.iter().filter_map(Value::as_str) {
                ui.label(egui::RichText::new(format!("! {w}")).color(palette.accent));
            }
        }
        if let Some(libraries) = report.get("libraries").and_then(Value::as_array) {
            for lib in libraries.iter().take(6) {
                let name = lib.get("library").and_then(Value::as_str).unwrap_or("?");
                let drive = lib
                    .get("drive")
                    .and_then(Value::as_str)
                    .unwrap_or("unmapped");
                ui.label(
                    egui::RichText::new(format!("{name} -> {drive}"))
                        .size(11.0)
                        .color(theme::dim_text(ui)),
                );
            }
        }
    }

    fn stats_kind_count(stats: &StatsView, kinds: &[&str]) -> usize {
        stats
            .per_kind
            .iter()
            .filter(|k| kinds.iter().any(|t| *t == k.kind.as_str()))
            .map(|k| usize::try_from(k.items).unwrap_or(usize::MAX))
            .sum()
    }

    /// Global overview: media pillars, enrichment, agent surface, drives, curation.
    fn dashboard_page(&mut self, ui: &mut egui::Ui, palette: &SkinPalette, actions: &mut Vec<Act>) {
        let w = ui.available_width();
        if w.is_finite() && w > 0.0 {
            ui.set_width(w);
        }
        if self.stats.is_none() {
            self.stats = self.catalog.stats().ok();
        }
        if self.organise.is_none() {
            self.refresh_organise();
        }
        self.ensure_drive_data_fresh();
        let stats = self.stats.clone().unwrap_or_default();
        let loc = self.locale();
        let decor = self.decor();
        theme::dashboard_header(
            ui,
            palette,
            &tl!(loc, "MagpieCraft"),
            &tl!(loc, "Your libraries, indexed on your own disks"),
            &[
                tl!(loc, "A collector's workbench for comics, films, music, books and photos."),
                tl!(loc, "Everything stays where it is: the catalogue only reads, and every rename, move or delete is a plan you confirm first."),
            ],
            &tl!(loc, "Run Scan to refresh the catalogue. KPIs below are live from catalogue.db."),
            |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ui.small_button(tl!(loc, "Chat")).clicked() {
                    actions.push(Act::ShowChat);
                }
                if ui.small_button(tl!(loc, "Statistics")).clicked() {
                    actions.push(Act::GoStats);
                }
                if ui.small_button(tl!(loc, "Settings")).clicked() {
                    actions.push(Act::GoSettings);
                }
                if ui.button(tl!(loc, "Getting started")).clicked() {
                    actions.push(Act::GoOnboarding);
                }
                if ui.button(tl!(loc, "Scan all libraries")).clicked() {
                    actions.push(Act::ScanAll);
                }
                if ui.button(tl!(loc, "Browse libraries")).clicked() {
                    actions.push(Act::GoLibraries);
                }
            },
        );
        ui.add_space(10.0);
        let missing_sub = if stats.missing > 0 {
            format!("{} unplugged or deleted", stats.missing)
        } else {
            "all paths found".to_string()
        };
        let kpis = [
            DashKpi {
                label: tl!(loc, "LIBRARIES"),
                value: stats.libraries.to_string(),
                sub: "click to browse".to_string(),
                accent: palette.accent,
            },
            DashKpi {
                label: tl!(loc, "ITEMS"),
                value: stats.items.to_string(),
                sub: "open the grid".to_string(),
                accent: palette.kind_comics,
            },
            DashKpi {
                label: tl!(loc, "PAGES"),
                value: stats.pages.to_string(),
                sub: tl!(loc, "Statistics").to_string(),
                accent: palette.kind_manga,
            },
            DashKpi {
                label: tl!(loc, "MISSING"),
                value: stats.missing.to_string(),
                sub: missing_sub,
                accent: if stats.missing > 0 {
                    palette.accent
                } else {
                    palette.kind_audio
                },
            },
        ];
        if let Some(idx) = theme::kpi_grid(ui, palette, &decor, &kpis) {
            match idx {
                0 | 1 => actions.push(Act::GoLibraries),
                2 => actions.push(Act::GoStats),
                _ => actions.push(Act::GoLibraries),
            }
        }
        ui.add_space(10.0);
        let pillars = [
            DashMediaPillar {
                title: tl!(loc, "Video"),
                subtitle: tl!(loc, "Films, series, clips"),
                count: Self::stats_kind_count(&stats, &["video"]),
                detail: tl!(loc, "in-app viewer (ffmpeg)"),
                accent: palette.kind_video,
            },
            DashMediaPillar {
                title: tl!(loc, "Audio"),
                subtitle: tl!(loc, "Music and spoken word"),
                count: Self::stats_kind_count(&stats, &["audio"]),
                detail: tl!(loc, "in-app audio bar"),
                accent: palette.kind_audio,
            },
            DashMediaPillar {
                title: tl!(loc, "Pictures"),
                subtitle: tl!(loc, "Photos and art files"),
                count: Self::stats_kind_count(&stats, &["photo"]),
                detail: tl!(loc, "image as its own cover"),
                accent: palette.kind_photo,
            },
            DashMediaPillar {
                title: tl!(loc, "Text"),
                subtitle: tl!(loc, "Books, comics, manga, magazines"),
                count: Self::stats_kind_count(&stats, &["ebook", "comics", "manga", "magazines"]),
                detail: tl!(loc, "reader or external"),
                accent: palette.kind_comics,
            },
        ];
        if let Some(idx) = theme::media_pillar_row(ui, palette, &decor, &pillars) {
            let pillar = match idx {
                0 => MediaPillar::Video,
                1 => MediaPillar::Audio,
                2 => MediaPillar::Picture,
                _ => MediaPillar::Text,
            };
            actions.push(Act::BrowsePillar(pillar));
        }
        ui.add_space(10.0);

        theme::card(ui, palette, Some(palette.accent_dim), &decor, |ui| {
            ui.label(
                egui::RichText::new(tl!(loc, "Enrichment studio"))
                    .size(17.0)
                    .strong(),
            );
            ui.label(
                egui::RichText::new(
                    "Read-only copies into MagpieCraft: JPEG posters in cache, JSON metadata in catalogue.db.",
                )
                .size(11.5)
                .color(theme::dim_text(ui)),
            );
        });
        ui.add_space(6.0);

        let posters = &self.poster_stats;
        let meta_rows: usize = self
            .harvest_status
            .stored_counts
            .iter()
            .map(|(_, n)| n)
            .sum();
        ui.horizontal_top(|ui| {
            let w = (ui.available_width() - ui.spacing().item_spacing.x) * 0.5;
            ui.allocate_ui_with_layout(
                egui::vec2(w, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    theme::card(ui, palette, Some(palette.kind_photo), &decor, |ui| {
                        ui.label(egui::RichText::new(tl!(loc, "Pictures and covers")).strong());
                        if posters.eligible > 0 {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} of {} posters cached",
                                    posters.cached, posters.eligible
                                ))
                                .size(20.0)
                                .strong(),
                            );
                            ui.label(
                                egui::RichText::new(format!("{} waiting for sweep", posters.uncached))
                                    .size(11.5)
                                    .color(theme::dim_text(ui)),
                            );
                        } else {
                            ui.label(
                                egui::RichText::new("Add libraries and scan to count poster-eligible items.")
                                    .size(12.0)
                                    .color(theme::dim_text(ui)),
                            );
                        }
                        ui.horizontal(|ui| {
                            if posters.eligible > 0
                                && ui
                                    .add_enabled(
                                        !self.poster_sweep_busy,
                                        egui::Button::new(if self.poster_sweep_busy {
                                            "Sweeping..."
                                        } else {
                                            "Sweep all"
                                        }),
                                    )
                                    .clicked()
                            {
                                actions.push(Act::PosterSweep);
                            }
                        });
                        if !posters.by_source.is_empty() {
                            let bits: Vec<String> = posters
                                .by_source
                                .iter()
                                .take(5)
                                .map(|(s, n)| format!("{s}: {n}"))
                                .collect();
                            ui.label(
                                egui::RichText::new(bits.join("  |  "))
                                    .size(11.0)
                                    .color(theme::dim_text(ui)),
                            );
                        }
                    });
                },
            );
            ui.allocate_ui_with_layout(
                egui::vec2(w, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    theme::card(ui, palette, Some(palette.kind_ebook), &decor, |ui| {
                        ui.label(egui::RichText::new(tl!(loc, "Metadata records")).strong());
                        ui.label(
                            egui::RichText::new(format!("{meta_rows} enrichment rows"))
                                .size(20.0)
                                .strong(),
                        );
                        ui.label(
                            egui::RichText::new(
                                "Plex, Jellyfin, Calibre, Immich (Audible reserved). Never writes to their stores.",
                            )
                            .size(11.5)
                            .color(theme::dim_text(ui)),
                        );
                        let busy = self.harvest_busy.clone();
                        ui.horizontal_wrapped(|ui| {
                            for (source, label) in [
                                ("plex", "Plex"),
                                ("jellyfin", "Jellyfin"),
                                ("calibre", "Calibre"),
                                ("immich", "Immich"),
                                ("audible", "Audible"),
                            ] {
                                let running = busy.as_deref() == Some(source);
                                if ui
                                    .add_enabled(
                                        busy.is_none(),
                                        egui::Button::new(if running {
                                            tlf!(loc, "{label}...", "label" => label)
                                        } else {
                                            label.to_string()
                                        }),
                                    )
                                    .clicked()
                                {
                                    actions.push(Act::Harvest(source.to_string()));
                                }
                            }
                        });
                        for (source, count) in &self.harvest_status.stored_counts {
                            let run = self
                                .harvest_status
                                .last_runs
                                .iter()
                                .find(|r| r.source == *source);
                            let line = format_harvest_run_line(source, *count, run);
                            let has_err = run
                                .is_some_and(|r| r.failed > 0 || r.detail.is_some());
                            ui.label(
                                egui::RichText::new(line)
                                    .size(11.0)
                                    .color(if has_err {
                                        palette.accent
                                    } else {
                                        theme::dim_text(ui)
                                    }),
                            );
                        }
                    });
                },
            );
        });
        ui.add_space(10.0);

        theme::card(ui, palette, None, &decor, |ui| {
            ui.label(
                egui::RichText::new(tl!(loc, "Agent workflows"))
                    .size(16.0)
                    .strong(),
            );
            ui.label(
                egui::RichText::new(tl!(loc, "Chat and MCP skills can search, inspect, plan renames, harvest metadata, and sweep posters. Multi-step autonomous agents are planned; tools you see today are the real surface."))
                    .size(12.0)
                    .color(theme::dim_text(ui)),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Open Chat").clicked() {
                    actions.push(Act::ShowChat);
                }
                if ui.button("Ask: posters").clicked() {
                    actions.push(Act::ChatAsk(
                        "Call catalog_poster_stats and summarize poster coverage, uncached count, and top sources.".into(),
                    ));
                }
                if ui.button("Ask: harvest").clicked() {
                    actions.push(Act::ChatAsk(
                        "Call catalog_harvest_status and summarize enrichment rows per source and the latest runs.".into(),
                    ));
                }
                if ui.button("Ask: hygiene").clicked() {
                    actions.push(Act::ChatAsk(
                        "Call catalog_library_problems with limit 30 and list missing and unopened items briefly.".into(),
                    ));
                }
                if ui.button("Tools (MCP)").clicked() {
                    actions.push(Act::HelpTab(HelpTab::Docs));
                }
                if ui.button("Skills").clicked() {
                    actions.push(Act::HelpTab(HelpTab::Skills));
                }
            });
        });
        ui.add_space(10.0);

        let alert_count = self
            .drive_report
            .as_ref()
            .and_then(|r| r.get("warnings"))
            .and_then(Value::as_array)
            .map(|a| a.len())
            .unwrap_or(0)
            + self.drive_growth_notes.len();
        let problems = &self.library_problems;
        let problem_total = problems.missing_total + problems.unopened_total;
        if problem_total > 0 {
            self.paint_library_hygiene_card(ui, palette, &decor, actions, None, false, loc);
            ui.add_space(8.0);
        }

        if alert_count > 0 {
            theme::card(ui, palette, Some(palette.accent), &decor, |ui| {
                ui.label(
                    egui::RichText::new(format!("Drive alerts ({alert_count})"))
                        .strong()
                        .color(palette.accent),
                );
                for note in &self.drive_growth_notes {
                    ui.label(egui::RichText::new(format!("! {note}")).color(palette.accent));
                }
                if let Some(warnings) = self
                    .drive_report
                    .as_ref()
                    .and_then(|r| r.get("warnings"))
                    .and_then(Value::as_array)
                {
                    for w in warnings.iter().filter_map(Value::as_str) {
                        ui.label(egui::RichText::new(format!("! {w}")).color(palette.accent));
                    }
                }
            });
            ui.add_space(8.0);
        }

        theme::card(ui, palette, None, &self.decor(), |ui| {
            self.paint_drive_health_card(
                ui,
                palette,
                actions,
                "Drives",
                Some(
                    "Refreshes automatically on the dashboard every 30 minutes. \
                     USB disks may hide counters until smartctl fills them in.",
                ),
            );
        });
        ui.add_space(8.0);

        let organise = self.organise.clone().unwrap_or_default();
        theme::card(ui, palette, None, &self.decor(), |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Curation pipeline").size(16.0).strong());
                if ui.small_button(tl!(loc, "Renames")).clicked() {
                    actions.push(Act::GoOrganise);
                }
            });
            ui.horizontal_top(|ui| {
                for (title, items) in [
                    ("To review", organise.review.as_slice()),
                    ("Planned", organise.plans.as_slice()),
                    ("Applied", organise.journals.as_slice()),
                ] {
                    ui.vertical(|ui| {
                        if ui
                            .small_button(format!("{} ({})", title, items.len()))
                            .on_hover_text("Open Renames page")
                            .clicked()
                        {
                            actions.push(Act::GoOrganise);
                        }
                        if items.is_empty() {
                            ui.label(
                                egui::RichText::new("nothing here")
                                    .size(12.0)
                                    .color(theme::dim_text(ui)),
                            );
                        }
                        for item in items.iter().take(4) {
                            ui.label(
                                egui::RichText::new(format!("- {}", Self::card_title(item)))
                                    .size(12.0),
                            );
                        }
                        if items.len() > 4 {
                            ui.label(
                                egui::RichText::new(format!("+ {} more", items.len() - 4))
                                    .size(12.0)
                                    .color(theme::dim_text(ui)),
                            );
                        }
                    });
                    ui.add_space(12.0);
                }
            });
        });
    }

    fn stats_page(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Act>) {
        let loc = self.locale();
        let palette = self.palette();
        let stats = self.stats.clone().unwrap_or_default();
        theme::card(ui, &palette, Some(palette.accent), &self.decor(), |ui| {
            ui.label(egui::RichText::new("Statistics").size(19.0).strong());
            ui.label(format!(
                "{} libraries, {} items, {} pages, {} series",
                stats.libraries, stats.items, stats.pages, stats.series
            ));
            if stats.missing > 0 {
                ui.label(
                    egui::RichText::new(format!(
                        "{} items are missing (unplugged drive or deleted file); they are kept so progress is not lost",
                        stats.missing
                    ))
                    .color(palette.accent),
                );
            }
            if let Some(ms) = stats.last_scan_ms {
                ui.label(format!("last scan: {ms} ms"));
            }
        });
        if !stats.by_decade.is_empty()
            || !stats.by_language.is_empty()
            || !stats.series_gaps.is_empty()
        {
            ui.add_space(8.0);
            theme::card(ui, &palette, None, &self.decor(), |ui| {
                if !stats.by_decade.is_empty() {
                    ui.label(egui::RichText::new("Decades (from enrichment)").strong());
                    let bits: Vec<String> = stats
                        .by_decade
                        .iter()
                        .take(10)
                        .map(|(d, n)| format!("{d}: {n}"))
                        .collect();
                    ui.label(
                        egui::RichText::new(bits.join("  |  "))
                            .size(12.0)
                            .color(theme::dim_text(ui)),
                    );
                }
                if !stats.by_language.is_empty() {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Languages (from enrichment)").strong());
                    let bits: Vec<String> = stats
                        .by_language
                        .iter()
                        .take(10)
                        .map(|(l, n)| format!("{l}: {n}"))
                        .collect();
                    ui.label(
                        egui::RichText::new(bits.join("  |  "))
                            .size(12.0)
                            .color(theme::dim_text(ui)),
                    );
                }
                if !stats.series_gaps.is_empty() {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "Series gaps ({} series with missing volumes)",
                            stats.series_gaps.len()
                        ))
                        .strong(),
                    );
                    for gap in stats.series_gaps.iter().take(12) {
                        let miss: Vec<String> =
                            gap.missing.iter().take(8).map(u32::to_string).collect();
                        let suffix = if gap.missing.len() > 8 { ", ..." } else { "" };
                        ui.label(
                            egui::RichText::new(format!(
                                "{}: have {} (up to {}); missing {}{}",
                                gap.series,
                                gap.have,
                                gap.max_volume,
                                miss.join(", "),
                                suffix
                            ))
                            .size(12.0)
                            .color(theme::dim_text(ui)),
                        );
                    }
                }
            });
        }
        ui.add_space(8.0);
        if let Some(lib_name) = self.remove_armed.clone() {
            theme::card(ui, &palette, Some(palette.accent), &self.decor(), |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "Remove \"{lib_name}\" from the index only? Your files on disk are not deleted."
                    ))
                    .strong()
                    .color(palette.accent),
                );
                ui.horizontal(|ui| {
                    if ui.button("Confirm remove").clicked() {
                        actions.push(Act::RemoveLibrary(lib_name));
                    }
                    if ui.button("Keep library").clicked() {
                        self.remove_armed = None;
                    }
                });
            });
            ui.add_space(8.0);
        }
        let decor = self.decor();
        if !stats.per_library.is_empty() {
            ui.label(
                egui::RichText::new(tl!(loc, "Libraries"))
                    .size(16.0)
                    .strong(),
            );
            ui.label(
                egui::RichText::new(
                    tl!(loc, "Click a card to open that library in browse. Use ... for scan, path copy and settings."),
                )
                .size(12.0)
                .color(theme::dim_text(ui)),
            );
            ui.add_space(4.0);
            let gap = ui.spacing().item_spacing.x;
            let cols = theme::stats_card_columns(ui.available_width(), gap);
            let libs = stats.per_library.clone();
            for chunk in libs.chunks(cols) {
                ui.columns(cols, |columns| {
                    for (idx, lib) in chunk.iter().enumerate() {
                        columns[idx].vertical(|ui| {
                            let accent = palette.kind_color(lib.kind);
                            let lib_id = lib.library_id;
                            let lib_name = lib.name.clone();
                            let root = self
                                .libraries
                                .iter()
                                .find(|l| l.id == lib_id)
                                .map(|l| l.root.clone());
                            let response = theme::card(ui, &palette, Some(accent), &decor, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(&lib.name).strong());
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.menu_button(
                                                egui::RichText::new("...").size(15.0),
                                                |ui| {
                                                    if ui.button("Open in browse").clicked() {
                                                        actions.push(Act::BrowseLibrary(lib_id));
                                                        ui.close();
                                                    }
                                                    if ui.button(tl!(loc, "Scan this library")).clicked() {
                                                        actions.push(Act::ScanLibrary(
                                                            lib_name.clone(),
                                                        ));
                                                        ui.close();
                                                    }
                                                    if let Some(root) = &root {
                                                        if ui.button(tl!(loc, "Copy root path")).clicked() {
                                                            ui.ctx().copy_text(root.clone());
                                                            ui.close();
                                                        }
                                                    }
                                                    if ui.button(tl!(loc, "Library settings")).clicked() {
                                                        actions.push(Act::GoSettingsLibraries);
                                                        ui.close();
                                                    }
                                                    ui.separator();
                                                    if ui
                                                        .button(tl!(loc, "Show missing items only"))
                                                        .clicked()
                                                    {
                                                        actions.push(Act::ShowLibraryProblems(
                                                            lib_name.clone(),
                                                        ));
                                                        ui.close();
                                                    }
                                                    if ui.button(tl!(loc, "Export TSV manifest")).clicked() {
                                                        actions.push(Act::ExportLibraryTsv(lib_id));
                                                        ui.close();
                                                    }
                                                    ui.menu_button(tl!(loc, "Harvest metadata"), |ui| {
                                                        let busy = self.harvest_busy.clone();
                                                        for (source, label) in [
                                                            ("plex", "Plex"),
                                                            ("jellyfin", "Jellyfin"),
                                                            ("calibre", "Calibre"),
                                                        ] {
                                                            let running =
                                                                busy.as_deref() == Some(source);
                                                            if ui
                                                                .add_enabled(
                                                                    busy.is_none(),
                                                                    egui::Button::new(if running {
                                                                        tlf!(loc, "{label}...", "label" => label)
                                                                    } else {
                                                                        label.to_string()
                                                                    }),
                                                                )
                                                                .clicked()
                                                            {
                                                                actions.push(Act::Harvest(
                                                                    source.to_string(),
                                                                ));
                                                                ui.close();
                                                            }
                                                        }
                                                    });
                                                    ui.separator();
                                                    if ui.button("Remove library...").clicked() {
                                                        actions.push(Act::ArmRemoveLibrary(
                                                            lib_name.clone(),
                                                        ));
                                                        ui.close();
                                                    }
                                                },
                                            );
                                            ui.label(
                                                egui::RichText::new(">")
                                                    .size(11.0)
                                                    .color(palette.text_dim),
                                            );
                                        },
                                    );
                                });
                                ui.label(
                                    egui::RichText::new(lib.kind.as_str())
                                        .size(11.5)
                                        .color(palette.text_dim),
                                );
                                ui.label(
                                    egui::RichText::new(lib.items.to_string())
                                        .size(22.0)
                                        .strong()
                                        .color(palette.text),
                                );
                                ui.label(
                                    egui::RichText::new("items")
                                        .size(11.0)
                                        .color(palette.text_dim),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!("{} pages", lib.pages))
                                            .size(11.5)
                                            .color(palette.text_dim),
                                    );
                                    ui.label(
                                        egui::RichText::new(human_bytes(lib.bytes))
                                            .size(11.5)
                                            .color(palette.text_dim),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!("{} folders", lib.dirs))
                                            .size(11.5)
                                            .color(palette.text_dim),
                                    );
                                });
                                if lib.missing > 0 {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} missing paths",
                                            lib.missing
                                        ))
                                        .color(palette.accent),
                                    );
                                } else if lib.mature {
                                    ui.label(egui::RichText::new("mature").color(palette.accent));
                                }
                            });
                            if response.clicked() {
                                actions.push(Act::BrowseLibrary(lib_id));
                            }
                        });
                    }
                });
                ui.add_space(6.0);
            }
        }
        if !stats.drives.is_empty() {
            ui.add_space(6.0);
            ui.label(egui::RichText::new("Drives").size(16.0).strong());
            ui.add_space(4.0);
            let gap = ui.spacing().item_spacing.x;
            let cols = theme::stats_card_columns(ui.available_width(), gap).min(3);
            let drives = stats.drives.clone();
            for chunk in drives.chunks(cols) {
                ui.columns(cols, |columns| {
                    for (idx, drive) in chunk.iter().enumerate() {
                        columns[idx].vertical(|ui| {
                            let accent = if drive.online {
                                palette.kind_audio
                            } else {
                                palette.accent
                            };
                            theme::card(ui, &palette, Some(accent), &decor, |ui| {
                                ui.label(
                                    egui::RichText::new(format!("Drive {}", drive.volume)).strong(),
                                );
                                ui.label(
                                    egui::RichText::new(if drive.online {
                                        "online"
                                    } else {
                                        "offline"
                                    })
                                    .size(11.5)
                                    .color(palette.text_dim),
                                );
                                ui.label(format!(
                                    "{} items  {}",
                                    drive.items,
                                    human_bytes(drive.bytes)
                                ));
                                if !drive.libraries.is_empty() {
                                    ui.label(
                                        egui::RichText::new(drive.libraries.join(", "))
                                            .size(11.5)
                                            .color(palette.text_dim),
                                    );
                                }
                                if let Some(volumes) = self
                                    .drive_report
                                    .as_ref()
                                    .and_then(|r| r.get("volumes"))
                                    .and_then(Value::as_array)
                                {
                                    for vol in volumes.iter().filter(|v| {
                                        v.get("letter")
                                            .and_then(Value::as_str)
                                            .is_some_and(|l| l.eq_ignore_ascii_case(&drive.volume))
                                    }) {
                                        let (size, free) = Self::json_vol_size_free(vol);
                                        if let (Some(size), Some(free)) = (size, free) {
                                            if size > 0 {
                                                let gb = 1024.0 * 1024.0 * 1024.0;
                                                ui.label(format!(
                                                    "{:.1} GB free of {:.1} GB ({:.0}% used)",
                                                    free as f32 / gb,
                                                    size as f32 / gb,
                                                    (1.0 - free as f32 / size as f32) * 100.0
                                                ));
                                            }
                                        }
                                    }
                                }
                            });
                        });
                    }
                });
                ui.add_space(6.0);
            }
        }
        theme::card(ui, &palette, None, &self.decor(), |ui| {
            ui.label(egui::RichText::new("External tools").strong());
            let report = self.catalog.tools_report();
            for (name, label) in [
                ("ffprobe", "ffprobe (technical inspection)"),
                ("seven_zip", "7-Zip (CBR/RAR, Tier 2)"),
                ("pdfcraft", "PdfCraft (PDF pages, Tier 2)"),
            ] {
                let found = report
                    .get(name)
                    .and_then(|t| t.get("found"))
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false);
                let text = if found {
                    format!("{label}: found")
                } else {
                    format!("{label}: not found (optional)")
                };
                ui.label(text);
            }
        });
        ui.add_space(8.0);
        self.drives_card(ui, &palette, actions);
    }

    /// SMART and space report for the disks behind the libraries. The probe
    /// runs on a worker thread; this card shows the last report.
    fn drives_card(&mut self, ui: &mut egui::Ui, palette: &SkinPalette, actions: &mut Vec<Act>) {
        self.ensure_drive_data_fresh();
        theme::card(ui, palette, None, &self.decor(), |ui| {
            self.paint_drive_health_card(
                ui,
                palette,
                actions,
                "Drive health",
                Some(
                    "Windows Storage API plus smartctl when installed. \
                     USB enclosures often need smartctl for counters.",
                ),
            );
        });
    }

    fn help_page(&mut self, ui: &mut egui::Ui) {
        let loc = self.locale();
        let palette = self.palette();
        ui.horizontal_wrapped(|ui| {
            for tab in HelpTab::ALL {
                if ui
                    .selectable_label(self.help_tab == tab, tab.label(loc))
                    .clicked()
                {
                    self.help_tab = tab;
                }
            }
        });
        ui.add_space(6.0);
        match self.help_tab {
            HelpTab::GettingStarted => self.help_started(ui, &palette, loc),
            HelpTab::Functions => self.help_functions(ui, &palette, loc),
            HelpTab::Usage => self.help_usage(ui, &palette, loc),
            HelpTab::Tips => self.help_tips(ui, &palette, loc),
            HelpTab::Pitfalls => self.help_pitfalls(ui, &palette, loc),
            HelpTab::Planned => self.help_planned(ui, &palette, loc),
            HelpTab::Skills => self.help_skills(ui, &palette, loc),
            HelpTab::Docs => self.help_docs(ui, &palette, loc),
        }
    }

    fn help_card(
        &self,
        ui: &mut egui::Ui,
        palette: &SkinPalette,
        title: &str,
        loc: magpiecraft_core::i18n::Lang,
        lines: &[&str],
    ) {
        theme::card(ui, palette, None, &self.decor(), |ui| {
            ui.label(egui::RichText::new(title).strong());
            for line in lines {
                ui.label(magpiecraft_core::i18n::t(loc, line));
            }
        });
        ui.add_space(8.0);
    }

    fn help_started(
        &self,
        ui: &mut egui::Ui,
        palette: &SkinPalette,
        loc: magpiecraft_core::i18n::Lang,
    ) {
        self.help_card(
            ui,
            palette,
            &tl!(loc, "What this app is"),
            loc, &[
                "MagpieCraft is a desktop catalogue and reader for comics, manga, magazines, film, music, books and photos you already store on your disks.",
                "It indexes folders you choose into catalogue.db under its own data home, shows covers and metadata, opens comics, photos and video in built-in viewers (video via ffmpeg-sidecar), plays music in the audio bar, opens EPUB and text-based PDF in the text reader, and hands MOBI and similar formats to the OS reader. Plex, Jellyfin, Calibre and Immich supply read-only enrichment.",
                "Optional harvest copies facts and poster JPEGs read-only from Plex, Jellyfin and Calibre. Chat and MCP can search and inspect that catalogue. Media is never downloaded.",
                "Scanning only reads your library folders. Files there change only through a plan you apply, or when you ask for a new subtitle or converted copy. Caches, manifests and enrichment rows live in MagpieCraft's home.",
            ],
        );
        self.help_card(
            ui,
            palette,
            &tl!(loc, "What this app is not"),
            loc, &[
                "Not a downloader, torrenter, stream ripper, or DRM stripper.",
                "Not a bulk fix-every-path database scrubber: missing files are tracked on the dashboard; the Renames page is for uncertain names and planned renames you approve.",
                "Not a streaming server or a full styled-subtitle engine (in-app video shows plain-text soft subs only). Video decode is ffmpeg via ffmpeg-sidecar (subprocess).",
            ],
        );
        self.help_card(
            ui,
            palette,
            &tl!(loc, "Get started in five steps"),
            loc, &[
                "1. Settings: add a library (name, folder path, kind). Kinds decide how files are interpreted in that tree.",
                "2. Scan: File menu, Scan all libraries, or Scan on the library row. Incremental scan skips unchanged paths.",
                "3. Browse: Libraries page or left tree; / or the search row searches the whole catalogue.",
                "4. Read or launch: Enter opens comics, photos and video in-app (ffmpeg required for video). Music plays in the audio bar. EPUB opens in-app; other ebooks use the system handler.",
                "5. Renames: review uncertain scanner names, build rename plans, read the diff, apply on confirm; journal supports undo.",
            ],
        );
        self.help_card(
            ui,
            palette,
            &tl!(loc, "Renames page (was Organise)"),
            loc, &[
                "To review: filenames the parser flagged as low confidence. Fix the file or add ComicInfo.xml, then rescan.",
                "Plans: batch renames waiting for you to read the diff and press Apply.",
                "Journals: what was applied; undo reverses journalled renames. Deletes go to quarantine, not the recycle bin.",
            ],
        );
    }

    fn help_functions(
        &self,
        ui: &mut egui::Ui,
        palette: &SkinPalette,
        loc: magpiecraft_core::i18n::Lang,
    ) {
        self.help_card(
            ui,
            palette,
            &tl!(loc, "Functions"),
            loc, &[
                "Catalogue: libraries, incremental scan, whole-collection search, series and reading progress.",
                "Reader: CBZ and ZIP pages, CBR through 7-Zip, PDF through PdfCraft, ComicInfo metadata, spreads, half-page and right-to-left.",
                "Playback: photos and films open in-app (ffmpeg on PATH; timeline, track picks, soft subs). Tracks use the audio bar. EPUB and text PDF in-app; other ebooks use the system handler. Resume positions live in catalogue.db.",
                "Renames: film and TV naming presets, rename plans with diff, journal and undo, quarantine instead of delete, review queue.",
                "Verify: BLAKE3 manifests, duplicate and near-duplicate grouping, verification schedule, backup status and verified copies.",
                "Drives: dashboard auto-checks disks, free space, and growth; Stats shows the same report.",
                "Drive scan: one proposed library per level-2 folder (Settings).",
                "Subtitles: list, shift, convert, extract and locally generate (whisperx/whisper) sidecar files next to your films.",
                "Convert plans: FFmpeg presets turned into reviewable plans, applied through the same journal as renames.",
            ],
        );
    }

    fn help_usage(
        &self,
        ui: &mut egui::Ui,
        palette: &SkinPalette,
        loc: magpiecraft_core::i18n::Lang,
    ) {
        self.help_card(
            ui,
            palette,
            &tl!(loc, "In this window"),
            loc, &[
                "Dashboard: the landing page. Global totals, drives with free-space bars, the curation pipeline, warnings.",
                "Left sidebar (Ctrl+B): your drives and folder tree. Single click opens a folder and selects it.",
                "Libraries page: folders, volumes, Continue reading, search with / or the search row. Single click selects, double-click or Enter opens.",
                "Right rail: Chat and Metadata tabs (Ctrl+J, Ctrl+I). Metadata shows whatever is selected.",
                "Reader: arrows, Space and Shift+Space turn pages. H half page, T two pages, R right to left, Home and End jump.",
                "Renames: Review lists uncertain names, Plans holds diffs to apply, Journals records what was applied.",
                "Settings: libraries, media drives with AI-assisted proposals, reading preferences, skins, zoom, LLM provider and chat (plus a separate classifier pair that defaults to chat).",
                "Statistics: totals plus per-library items, pages and bytes.",
            ],
        );
        self.help_card(
            ui,
            palette,
            &tl!(loc, "Command line (same engine, --json for scripts)"),
            loc, &[
                "magpiecraft status --json: version, home, counts, external tools.",
                "magpiecraft libraries / scan / browse / search / stats: the catalogue verbs.",
                "magpiecraft review / plan-rename / apply-plan / journals / undo: the organise verbs.",
                "magpiecraft duplicates / manifest-write / manifest-verify / verify-status / verify-run / backup-status: the verify verbs.",
            ],
        );
        self.help_card(
            ui,
            palette,
            &tl!(loc, "MCP server (agents and other apps)"),
            loc, &[
                "magpiecraft mcp speaks MCP over stdio: tools/list, then tools/call.",
                "Portmanteau tools: media_catalog, media_search, media_read, media_transform, media_health, media_curate, plus magpie_skill_read.",
                "library_remove needs confirm=true and drops index rows only. The files are untouched.",
                "Skill texts are MCP resources too: resources/list shows every skill:// URI, resources/read returns the body.",
            ],
        );
    }

    fn help_tips(
        &self,
        ui: &mut egui::Ui,
        palette: &SkinPalette,
        loc: magpiecraft_core::i18n::Lang,
    ) {
        self.help_card(
            ui,
            palette,
            &tl!(loc, "Keyboard"),
            loc, &[
                "Arrows / Space / Shift+Space: page forward and back",
                "H: half-page mode, top then bottom with 12 percent overlap",
                "T: two-page spread, the cover alone",
                "R: right-to-left reading for this item",
                "Home / End: first and last page",
                "Escape: back to the library",
                "/: jump to the search box",
                "Enter: open the selected card or folder",
                "Single click: select (metadata panel shows it); double-click: open",
                "Ctrl+J: chat tab of the right rail",
                "Ctrl+I: metadata tab of the right rail",
                "Ctrl+B: toggle the library sidebar",
                "Reader canvas, Fit: page: wheel turns pages; Ctrl + wheel zooms the window",
                "Reader canvas, Fit: width: wheel pans vertically; Ctrl + wheel zooms the page (0.5x-3x)",
                "F11: reader fullscreen",
            ],
        );
        self.help_card(
            ui,
            palette,
            &tl!(loc, "Search and scan"),
            loc, &[
                "The search row searches the whole collection. The filter above the grid narrows the folder you are in.",
                "Scan is incremental: unchanged files are skipped by path, size and time. Full rescan re-reads everything and takes longer.",
                "Removed or unplugged files are kept as missing, so progress is never lost. Plug the drive back and scan again.",
            ],
        );
        self.help_card(
            ui,
            palette,
            &tl!(loc, "Skins (DevCraft parity)"),
            loc, &[
                "Eleven palettes: Magpie stacks plus Battle Console, Daylight Studio, Synthwave Outrun and Starship Console.",
                "Settings: card frame (clean flat, drop shadow, neon, Baroque double, pill bracket) and backdrop (metal, carbon, sparkle club, starfield warp, robot circuit, damask).",
                "Starship Console uses amber borders, pill bracket frames and an animated warp grid; Battle Console defaults to robot circuit gears.",
                "Browse cover thumbnails and help cards share the same skinned borders as the dashboard.",
            ],
        );
    }

    fn help_pitfalls(
        &self,
        ui: &mut egui::Ui,
        palette: &SkinPalette,
        loc: magpiecraft_core::i18n::Lang,
    ) {
        self.help_card(
            ui,
            palette,
            &tl!(loc, "Common pitfalls and safety"),
            loc, &[
                "Mature-flagged libraries are hidden from the grid, search and exports until Settings shows them. That is a filter, not a lock.",
                "Removing a library drops its index rows. The files stay on disk, but rescan the folder to get them back.",
                "Rename, move and convert plans show a diff first and write a journal. Deletes go to quarantine, and Undo reverses the journal.",
                "CBR needs 7-Zip and PDF needs PdfCraft on PATH; video identity needs ffprobe. The status command reports what was found.",
                "Video uses the in-app viewer (ffmpeg-sidecar). Music uses the in-app audio bar. Resume positions for film and tracks live in catalogue.db.",
                "A chat answer is grounded in this catalogue, not the internet. With a cloud provider selected, the app says so before anything is sent.",
            ],
        );
    }

    fn help_planned(
        &self,
        ui: &mut egui::Ui,
        palette: &SkinPalette,
        loc: magpiecraft_core::i18n::Lang,
    ) {
        self.help_card(
            ui,
            palette,
            &tl!(loc, "Planned extensions"),
            loc, &[
                "SMART drive health: dashboard auto-checks disks, free space, and growth since the last snapshot.",
                "Local subtitle generation with a Rust engine, no cloud service.",
                "Undecided: an OPDS listener for e-readers. It would be the only network port in the product, so it stays undecided until the rest is solid.",
            ],
        );
    }

    fn help_skills(
        &self,
        ui: &mut egui::Ui,
        palette: &SkinPalette,
        loc: magpiecraft_core::i18n::Lang,
    ) {
        use magpiecraft_core::skills::SKILLS;
        let mut lines: Vec<String> = Vec::new();
        lines.push(tlf!(loc, "{n} skills ship inside the app and double as the chat preprompt: one source for agents, the chat model and you.", "n" => SKILLS.len().to_string().as_str()));
        for skill in SKILLS {
            lines.push(format!("{}: {}", skill.name, skill.description()));
        }
        lines.push(
            tl!(loc, "Agents read them over MCP (resources/list, resources/read, magpie_skill_read) or from the command line: magpiecraft skills list, magpiecraft skills show <name>, magpiecraft skills export --to <dir>"),
        );
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        self.help_card(ui, palette, &tl!(loc, "Bundled skills"), loc, &refs);
    }

    fn help_docs(
        &self,
        ui: &mut egui::Ui,
        palette: &SkinPalette,
        loc: magpiecraft_core::i18n::Lang,
    ) {
        self.help_card(
            ui,
            palette,
            &tl!(loc, "Project files and docs"),
            loc,
            &[
                "docs/FEATURE_MATRIX.md: what is implemented, partial, and planned.",
                "docs/ARCHITECTURE.md: crates, command bus, schema, scanning contract.",
                "docs/TOOLS.md: CLI and MCP reference.",
                "docs/READER_PARITY.md: reader behaviour and deliberate differences.",
                "docs/CONFIGURATION.md: settings and environment.",
                "HELP.md: this Help Center as a file.",
                "HANDOVER.md: what the next agent must know.",
            ],
        );
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let loc = self.locale();
        match self.dialog {
            Dialog::None => {}
            Dialog::AddLibrary => {
                let mut open = true;
                egui::Window::new(tl!(loc, "Add library"))
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui.label(tl!(loc, "Name"));
                        ui.add(egui::TextEdit::singleline(&mut self.new_name).desired_width(320.0));
                        ui.label(tl!(loc, "Folder"));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_root)
                                .desired_width(420.0)
                                .hint_text(tl!(loc, "absolute path, for example D:/Comics")),
                        );
                        ui.horizontal(|ui| {
                            ui.label(tl!(loc, "Kind"));
                            for kind in [
                                MediaKind::Comics,
                                MediaKind::Manga,
                                MediaKind::Magazines,
                                MediaKind::Ebook,
                                MediaKind::Other,
                            ] {
                                if ui
                                    .selectable_label(self.new_kind == kind.as_str(), kind.as_str())
                                    .clicked()
                                {
                                    self.new_kind = kind.as_str().to_string();
                                }
                            }
                        });
                        ui.checkbox(
                            &mut self.new_mature,
                            tl!(loc, "Flag as mature (hidden by default)"),
                        );
                        ui.add_space(4.0);
                        let mut submit = ui.button(tl!(loc, "Add library")).clicked();
                        // Enter submits the form, so a path can be finished from the keyboard.
                        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            submit = true;
                        }
                        if submit {
                            let name = self.new_name.trim().to_string();
                            let root = self.new_root.trim().to_string();
                            let kind = self.new_kind.clone();
                            let mature = self.new_mature;
                            match self.catalog.add_library(&name, &root, &kind, mature, None) {
                                Ok(lib) => {
                                    self.status =
                                        format!("added library {} at {}", lib.name, lib.root);
                                    self.dialog = Dialog::None;
                                    self.refresh();
                                }
                                Err(e) => self.status = e.to_string(),
                            }
                        }
                    });
                if !open {
                    self.dialog = Dialog::None;
                }
            }
            Dialog::Palette => {
                let mut open = true;
                egui::Window::new(tl!(loc, "Command palette"))
                    .open(&mut open)
                    .collapsible(false)
                    .show(ctx, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.palette_filter)
                                .desired_width(320.0)
                                .hint_text(tl!(loc, "type a command")),
                        );
                        let needle = self.palette_filter.to_lowercase();
                        let commands = [
                            (tl!(loc, "Add library"), Act::AddLibrary),
                            (tl!(loc, "Scan all libraries"), Act::ScanAll),
                            (tl!(loc, "Full rescan"), Act::ScanFull),
                            (
                                tl!(loc, "Skin: Baroque Velvet"),
                                Act::Skin(SkinId::BaroqueVelvet),
                            ),
                            (tl!(loc, "Skin: Magpie Ink"), Act::Skin(SkinId::MagpieInk)),
                            (
                                tl!(loc, "Skin: Paper Library"),
                                Act::Skin(SkinId::PaperLibrary),
                            ),
                            (tl!(loc, "Skin: Neon Shelf"), Act::Skin(SkinId::NeonShelf)),
                            (
                                tl!(loc, "Skin: Forest Stacks"),
                                Act::Skin(SkinId::ForestStacks),
                            ),
                            (tl!(loc, "Skin: Sepia Desk"), Act::Skin(SkinId::SepiaDesk)),
                            (
                                tl!(loc, "Skin: Midnight Archive"),
                                Act::Skin(SkinId::MidnightArchive),
                            ),
                            (tl!(loc, "Statistics"), Act::GoStats),
                            (tl!(loc, "Renames"), Act::GoOrganise),
                            (tl!(loc, "Dashboard"), Act::GoDashboard),
                            (tl!(loc, "Getting started"), Act::GoOnboarding),
                            (tl!(loc, "Chat"), Act::ToggleChat),
                            (tl!(loc, "Metadata"), Act::ToggleMetadata),
                            (tl!(loc, "Plan renames"), Act::PlanRename),
                            (tl!(loc, "Settings"), Act::GoSettings),
                            (tl!(loc, "Libraries"), Act::GoLibraries),
                            (tl!(loc, "Help"), Act::GoHelp),
                            (tl!(loc, "Zoom 100%"), Act::ZoomReset),
                            (tl!(loc, "Two pages"), Act::TwoPages(true)),
                            (tl!(loc, "Half page"), Act::HalfPage(true)),
                        ];
                        let mut chosen: Option<Act> = None;
                        for (label, act) in commands {
                            if (needle.is_empty() || label.to_lowercase().contains(&needle))
                                && ui.button(label).clicked()
                            {
                                chosen = Some(act);
                            }
                        }
                        if let Some(act) = chosen {
                            let mut batch = vec![act];
                            if self.palette_filter.is_empty() {
                                batch.push(Act::None);
                            }
                            self.palette_filter.clear();
                            self.dialog = Dialog::None;
                            self.apply_actions(batch, ctx);
                        }
                    });
                if !open {
                    self.dialog = Dialog::None;
                }
            }
            Dialog::About | Dialog::Shortcuts | Dialog::Docs | Dialog::Licences => {
                let mut open = true;
                let title = match self.dialog {
                    Dialog::About => tl!(loc, "About MagpieCraft"),
                    Dialog::Shortcuts => tl!(loc, "Keyboard shortcuts"),
                    Dialog::Docs => tl!(loc, "Project files and docs"),
                    _ => tl!(loc, "Licenses and notices"),
                };
                egui::Window::new(title)
                    .open(&mut open)
                    .collapsible(false)
                    .show(ctx, |ui| match self.dialog {
                        Dialog::About => {
                            ui.label(format!("MagpieCraft {}", magpiecraft_core::version()));
                            ui.label(tl!(loc, "Inventory, reader and curator for media you already own."));
                            ui.label(tl!(loc, "MIT OR Apache-2.0. No telemetry, no cloud account."));
                            ui.label(tlf!(loc, "Catalogue: {path}", "path" => self.catalog.paths().db_file().display().to_string().as_str()));
                        }
                        Dialog::Shortcuts => {
                            for line in [
                                tl!(loc, "Arrows, Space, Shift+Space: page"),
                                tl!(loc, "H, T, R: half page, two pages, right to left"),
                                tl!(loc, "Home, End: first and last page"),
                                tl!(loc, "Escape: back"),
                                tl!(loc, "/: search"),
                                tl!(loc, "F11: reader fullscreen"),
                                tl!(loc, "Fit page: wheel pages; Ctrl+wheel window zoom"),
                                tl!(loc, "Fit width: wheel pan; Ctrl+wheel page zoom"),
                            ] {
                                ui.label(line);
                            }
                        }
                        Dialog::Docs => {
                            ui.label(tl!(loc, "docs/FEATURE_MATRIX.md: implemented, partial, and planned"));
                            ui.label(tl!(loc, "docs/TOOLS.md: CLI and MCP tool reference"));
                            ui.label(tl!(loc, "docs/READER_PARITY.md: how the reader matches the prototype"));
                            ui.label(tl!(loc, "docs/ARCHITECTURE.md: crates and the command bus"));
                            ui.label(tl!(loc, "HANDOVER.md: what the next agent must know"));
                        }
                        _ => {
                            ui.label(tl!(loc, "MagpieCraft is MIT OR Apache-2.0."));
                            ui.label(tl!(loc, "External tools are invoked, never linked:"));
                            ui.label(tl!(loc, "ffprobe (FFmpeg project), 7-Zip (Igor Pavlov), PdfCraft."));
                            ui.label(tl!(loc, "Metadata providers keep their own terms; see docs/ATTRIBUTION.md."));
                        }
                    });
                if !open {
                    self.dialog = Dialog::None;
                }
            }
        }
    }

    fn ensure_tree_browse_channel(
        &mut self,
    ) -> std::sync::mpsc::Sender<(String, Result<magpiecraft_core::BrowseView, String>)> {
        if let Some(tx) = &self.tree_browse_tx {
            return tx.clone();
        }
        let (tx, rx) = channel();
        self.tree_browse_tx = Some(tx.clone());
        self.tree_browse_rx = Some(rx);
        tx
    }

    fn drain_tree_browse_queue(&mut self) {
        let keys = std::mem::take(&mut self.tree_ui.browse_queue);
        if keys.is_empty() {
            return;
        }
        let tx = self.ensure_tree_browse_channel();
        for key in keys {
            let paths = self.catalog.paths().clone();
            let tx = tx.clone();
            std::thread::spawn(move || {
                let result = match magpiecraft_core::Catalog::open(paths) {
                    Ok(catalog) => catalog
                        .browse_sidebar(Some(&key))
                        .map_err(|e| e.to_string()),
                    Err(e) => Err(e.to_string()),
                };
                let _ = tx.send((key, result));
            });
        }
    }

    fn poll_tree_browse(&mut self, ctx: &egui::Context) {
        let mut touched = false;
        if let Some(rx) = self.tree_browse_rx.as_ref() {
            loop {
                match rx.try_recv() {
                    Ok((key, Ok(view))) => {
                        self.tree_ui.errors.remove(&key);
                        self.tree_ui.kids.insert(key.clone(), view);
                        self.tree_ui.browse_pending.remove(&key);
                        touched = true;
                    }
                    Ok((key, Err(err))) => {
                        self.tree_ui.errors.insert(key.clone(), err);
                        self.tree_ui.kids.insert(key.clone(), empty_browse());
                        self.tree_ui.browse_pending.remove(&key);
                        touched = true;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.tree_browse_rx = None;
                        self.tree_browse_tx = None;
                        break;
                    }
                }
            }
        }
        if touched || !self.tree_ui.browse_pending.is_empty() {
            ctx.request_repaint();
        }
    }

    fn poll_scan(&mut self, ctx: &egui::Context) {
        let mut done: Option<String> = None;
        let mut disconnected = false;
        if let Some(rx) = self.scan_rx.as_ref() {
            loop {
                match rx.try_recv() {
                    Ok(ScanMsg::Progress {
                        library,
                        done: d,
                        total,
                        current,
                    }) => {
                        self.scan_progress = Some(ScanProgressState {
                            library: library.clone(),
                            done: d,
                            total,
                            current: current.clone(),
                        });
                        self.status = if total > 0 {
                            format!("scanning {library}: {d}/{total} {current}")
                        } else {
                            format!("scanning {library}: {current}")
                        };
                    }
                    Ok(ScanMsg::Done(message)) => {
                        done = Some(message);
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if disconnected && done.is_none() {
            done = Some("scan thread stopped unexpectedly".to_string());
        }
        if let Some(message) = done {
            self.status = message;
            self.scan_rx = None;
            self.scan_cancel = None;
            self.scan_progress = None;
            self.refresh();
        } else if self.scan_rx.is_some() {
            ctx.request_repaint();
        }
    }

    fn poll_harvest(&mut self, ctx: &egui::Context) {
        let mut done: Option<String> = None;
        if let Some(rx) = self.harvest_rx.as_ref() {
            match rx.try_recv() {
                Ok(Ok(report)) => {
                    done = Some(format!(
                        "harvest {}: {} stored, {} missed, {} failed ({} ms)",
                        report.source, report.stored, report.missed, report.failed, report.ms
                    ));
                }
                Ok(Err(e)) => done = Some(format!("harvest failed: {e}")),
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint();
                    return;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    done = Some("harvest thread stopped unexpectedly".to_string());
                }
            }
        }
        if let Some(message) = done {
            self.status = message;
            self.harvest_rx = None;
            self.harvest_busy = None;
            self.inspect_key = None;
            self.refresh();
        }
    }

    fn poll_poster_sweep(&mut self, ctx: &egui::Context) {
        let mut done: Option<String> = None;
        if let Some(rx) = self.poster_sweep_rx.as_ref() {
            match rx.try_recv() {
                Ok(Ok(value)) => {
                    let imported = value.get("imported").and_then(Value::as_u64).unwrap_or(0);
                    let failed = value.get("failed").and_then(Value::as_u64).unwrap_or(0);
                    done = Some(format!(
                        "poster sweep: {imported} imported, {failed} failed (see poster.stats)"
                    ));
                }
                Ok(Err(e)) => done = Some(format!("poster sweep failed: {e}")),
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint();
                    return;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    done = Some("poster sweep thread stopped unexpectedly".to_string());
                }
            }
        }
        if let Some(message) = done {
            self.status = message;
            self.poster_sweep_rx = None;
            self.poster_sweep_busy = false;
            self.refresh();
        }
    }

    fn handle_app_keys(&mut self, ctx: &egui::Context) {
        // A text field holds keyboard focus: global shortcuts stay out of the way.
        let typing = ctx.egui_wants_keyboard_input();
        let (slash, escape, f11, ctrl_f, ctrl_j, ctrl_i, ctrl_b, zoomin, zoomout, zero, enter) =
            ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::Slash),
                    i.key_pressed(egui::Key::Escape),
                    i.key_pressed(egui::Key::F11),
                    i.key_pressed(egui::Key::F) && (i.modifiers.ctrl || i.modifiers.command),
                    i.key_pressed(egui::Key::J) && (i.modifiers.ctrl || i.modifiers.command),
                    i.key_pressed(egui::Key::I) && (i.modifiers.ctrl || i.modifiers.command),
                    i.key_pressed(egui::Key::B) && (i.modifiers.ctrl || i.modifiers.command),
                    i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals),
                    i.key_pressed(egui::Key::Minus),
                    i.key_pressed(egui::Key::Num0),
                    i.key_pressed(egui::Key::Enter),
                )
            });
        let ctrl = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
        if ctrl && zoomin {
            if self.page == Page::Photo {
                if let Some(photo) = self.photo.as_mut() {
                    photo.zoom_in();
                }
            } else {
                self.set_zoom(ctx, self.zoom * 1.1);
            }
        }
        if ctrl && zoomout {
            if self.page == Page::Photo {
                if let Some(photo) = self.photo.as_mut() {
                    photo.zoom_out();
                }
            } else {
                self.set_zoom(ctx, self.zoom / 1.1);
            }
        }
        if ctrl && zero {
            if self.page == Page::Photo {
                if let Some(photo) = self.photo.as_mut() {
                    photo.zoom_reset();
                }
            } else {
                self.set_zoom(ctx, 1.0);
            }
        }
        if !typing && (slash || ctrl_f) {
            self.focus_search_next = true;
        }
        if !typing && ctrl_j {
            if self.right_open && self.right_tab == RightTab::Chat {
                self.right_open = false;
            } else {
                self.right_open = true;
                self.right_tab = RightTab::Chat;
            }
            self.persist_shell();
        }
        if !typing && ctrl_i {
            if self.right_open && self.right_tab == RightTab::Metadata {
                self.right_open = false;
            } else {
                self.right_open = true;
                self.right_tab = RightTab::Metadata;
            }
            self.persist_shell();
        }
        if !typing && ctrl_b && self.page != Page::Reader {
            self.left_open = !self.left_open;
            self.persist_shell();
        }
        if !typing && self.page == Page::Video {
            if let Some(video) = self.video.as_mut() {
                video.keyboard_action(ctx);
            }
        }
        if !typing && self.page == Page::Ebook {
            if let Some(book) = self.ebook.as_mut() {
                book.keyboard_action(ctx);
            }
        }
        if !typing
            && f11
            && (self.page == Page::Reader
                || self.page == Page::Photo
                || self.page == Page::Video
                || self.page == Page::Ebook)
        {
            self.toggle_reader_fullscreen(ctx);
        }
        // Enter opens the current selection on the Browse page. Text fields
        // keep Enter for themselves, guarded by `typing` above.
        if !typing && enter && self.dialog == Dialog::None && matches!(self.page, Page::Browse) {
            self.open_selected();
        }
        // Escape closes a dialog, but never while typing in one of its fields:
        // abandoning the add-library form mid-path would silently lose input.
        if escape && !typing && self.dialog != Dialog::None {
            self.dialog = Dialog::None;
        }
    }
}

impl eframe::App for MagpieApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // The menu bar, search row and status bar are painted straight onto the
        // window; eframe's default clear colour is near-black, which would frame
        // a light skin in black. The skin owns the background instead.
        let c = self.palette().canvas;
        egui::Color32::from_rgb(c.r(), c.g(), c.b()).to_normalized_gamma_f32()
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let block_window_ctrl_wheel = (self.page == Page::Reader
            && self
                .reader
                .as_ref()
                .is_some_and(|r| r.blocks_window_ctrl_wheel(ctx)))
            || (self.page == Page::Photo && self.photo.is_some())
            || (self.page == Page::Video && self.video.is_some())
            || (self.page == Page::Ebook && self.ebook.is_some());
        if !block_window_ctrl_wheel {
            if let Some(next) = theme::handle_ctrl_wheel(ctx, self.zoom) {
                self.set_zoom(ctx, next);
            }
        }
        self.poll_scan(ctx);
        self.poll_poster_sweep(ctx);
        self.poll_harvest(ctx);
        self.poll_tree_browse(ctx);
        self.poll_llm(ctx);
        self.poll_drives(ctx);
        self.poll_propose(ctx);
        self.poll_classify(ctx);
        self.onboard.poll(ctx);
        let home = self.catalog.paths().home().to_path_buf();
        let loc = self.locale();
        for line in self.chat.poll(ctx, loc) {
            if self.llm.save_transcripts {
                crate::chat::append_transcript(&home, std::slice::from_ref(&line));
            }
        }
        self.handle_app_keys(ctx);
        self.covers.poll(ctx);
        let covers_dir = self.catalog.paths().covers_dir().to_path_buf();
        self.posters.poll(ctx, &covers_dir);
        self.poll_audio(ctx);
        if let Some(err) = self.video.as_mut().and_then(|v| v.take_audio_error()) {
            self.status = err;
        }
        if self.palette().backdrop.animated() {
            ctx.request_repaint();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.zoom_pending {
            self.zoom_pending = false;
            ctx.set_zoom_factor(self.zoom);
        }
        let palette = self.palette();
        theme::apply_visuals(&ctx, &palette);
        let mut actions: Vec<Act> = Vec::new();

        let immersive_reader = (self.page == Page::Reader
            || self.page == Page::Photo
            || self.page == Page::Video
            || self.page == Page::Ebook)
            && self.reader_fullscreen;

        // Root Ui from eframe is unbounded; egui Panel/CentralPanel do not lay out correctly.
        if !immersive_reader {
            theme::chrome_frame(&palette).show(ui, |ui| {
                self.menu_bar(ui, &mut actions);
            });
            ui.separator();
            theme::chrome_frame(&palette).show(ui, |ui| {
                self.search_toolbar(ui, &palette, &mut actions);
            });
            ui.separator();
        }

        let window = ctx.content_rect();
        let status_height = if immersive_reader { 0.0 } else { 26.0 };
        let audio_height = if immersive_reader || self.audio.current().is_none() {
            0.0
        } else {
            34.0
        };
        let content_top = if immersive_reader {
            window.top()
        } else {
            ui.cursor().top()
        };
        let content = egui::Rect::from_min_max(
            egui::pos2(window.left(), content_top),
            egui::pos2(
                window.right(),
                (window.bottom() - status_height - audio_height).max(content_top + 80.0),
            ),
        );
        let status = egui::Rect::from_min_max(
            egui::pos2(window.left(), content.bottom() + audio_height),
            egui::pos2(window.right(), window.bottom()),
        );
        let show_left = self.left_open
            && self.page != Page::Reader
            && self.page != Page::Photo
            && self.page != Page::Video
            && self.page != Page::Ebook
            && !immersive_reader;
        let show_right_rail = self.right_open
            && self.page != Page::Reader
            && self.page != Page::Photo
            && self.page != Page::Video
            && self.page != Page::Ebook
            && !immersive_reader;

        ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
            let palette = self.palette();
            let time_sec = ui.input(|i| i.time) as f32;
            theme::paint_backdrop(ui, &palette, content, &self.decor(), time_sec);
            const RIGHT_SPLITTER_W: f32 = 6.0;
            const LEFT_SPLITTER_W: f32 = 6.0;
            const MIN_BROWSE_W: f32 = 300.0;
            const MIN_LEFT_W: f32 = 160.0;
            const MAX_LEFT_W: f32 = 520.0;
            let rail_reserve = if show_right_rail {
                self.right_width.clamp(220.0, 520.0) + RIGHT_SPLITTER_W
            } else {
                0.0
            };
            let max_left_w =
                (content.width() - MIN_BROWSE_W - rail_reserve - LEFT_SPLITTER_W).max(0.0);
            let mut rest = content;
            let mut audio_strip: Option<egui::Rect> = None;
            if show_left && max_left_w >= MIN_LEFT_W {
                let left_w = self
                    .left_width
                    .clamp(MIN_LEFT_W, MAX_LEFT_W)
                    .min(max_left_w);
                let left_rect = egui::Rect::from_min_max(
                    content.min,
                    egui::pos2(content.left() + left_w, content.bottom()),
                );
                let sel_key = self.selection.as_ref().map(|s| s.key.as_str());
                let loc = self.locale();
                let tree_out = ui.scope_builder(egui::UiBuilder::new().max_rect(left_rect), |ui| {
                    ui.set_min_width(left_rect.width());
                    ui.set_max_width(left_rect.width());
                    ui.set_min_height(left_rect.height());
                    theme::tree_surface_frame(&palette)
                        .show(ui, |ui| {
                            ui.set_min_height(left_rect.height() - 12.0);
                            crate::tree::show_tree(
                                ui,
                                &palette,
                                &self.catalog,
                                &self.libraries,
                                &mut self.tree_ui,
                                &self.browse_key,
                                sel_key,
                                loc,
                            )
                        })
                        .inner
                });
                self.drain_tree_browse_queue();
                match tree_out.inner {
                    crate::tree::TreeOut::None => {}
                    crate::tree::TreeOut::Open { key, select } => {
                        self.open_browse_at(key, select);
                    }
                    crate::tree::TreeOut::Select(select) => {
                        self.selection = Some(select);
                        self.right_open = true;
                        self.right_tab = RightTab::Metadata;
                    }
                }
                let split_x = left_rect.right();
                let splitter_rect = egui::Rect::from_min_max(
                    egui::pos2(split_x, content.top()),
                    egui::pos2(split_x + LEFT_SPLITTER_W, content.bottom()),
                );
                let split_id = ui.scope_id().with("left_tree_splitter");
                let split_resp = ui.interact(splitter_rect, split_id, egui::Sense::drag());
                if split_resp.dragged() {
                    self.left_width = (self.left_width + split_resp.drag_delta().x)
                        .clamp(MIN_LEFT_W, MAX_LEFT_W)
                        .min(max_left_w);
                }
                if split_resp.drag_stopped() {
                    self.persist_shell();
                }
                if split_resp.hovered() || split_resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                ui.painter().line_segment(
                    [
                        egui::pos2(split_x + LEFT_SPLITTER_W * 0.5, content.top()),
                        egui::pos2(split_x + LEFT_SPLITTER_W * 0.5, content.bottom()),
                    ],
                    egui::Stroke::new(
                        if split_resp.hovered() || split_resp.dragged() {
                            2.0
                        } else {
                            1.0
                        },
                        theme::shell_divider_color(&palette),
                    ),
                );
                rest = egui::Rect::from_min_max(
                    egui::pos2(split_x + LEFT_SPLITTER_W, content.top()),
                    content.right_bottom(),
                );
            }
            let rail_w = if show_right_rail {
                let max_rail = (rest.width() - MIN_BROWSE_W - RIGHT_SPLITTER_W).max(0.0);
                if max_rail < 220.0 {
                    0.0
                } else {
                    self.right_width.clamp(220.0, 520.0).min(max_rail)
                }
            } else {
                0.0
            };
            let page_rect = if rail_w > 0.0 {
                egui::Rect::from_min_max(
                    rest.min,
                    egui::pos2(rest.right() - rail_w - RIGHT_SPLITTER_W, rest.bottom()),
                )
            } else {
                rest
            };
            if audio_height > 0.0 {
                audio_strip = Some(egui::Rect::from_min_max(
                    egui::pos2(page_rect.left(), content.bottom()),
                    egui::pos2(page_rect.right(), content.bottom() + audio_height),
                ));
            }
            ui.scope_builder(egui::UiBuilder::new().max_rect(page_rect), |ui| {
                ui.set_min_width(page_rect.width());
                if !matches!(self.page, Page::Dashboard) {
                    ui.set_min_height(page_rect.height());
                }
                match self.page {
                    Page::Dashboard => {
                        egui::ScrollArea::vertical()
                            .id_salt(theme::MAIN_PAGE_SCROLL_DASHBOARD)
                            .auto_shrink([false, true])
                            .show(ui, |ui| self.dashboard_page(ui, &palette, &mut actions));
                    }
                    Page::Browse => {
                        let selected = self.selection.as_ref().map(|s| s.key.as_str());
                        let browse_decor = self.decor();
                        let loc = self.locale();
                        let mut save_browse_settings = false;
                        let nav = egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if let Some(msg) = self.browse_toast.clone() {
                                    ui.label(
                                        egui::RichText::new(msg).size(12.0).color(palette.accent),
                                    );
                                    ui.add_space(4.0);
                                }
                                library::show(
                                    ui,
                                    &mut self.browse,
                                    &mut self.covers,
                                    &mut self.posters,
                                    &mut self.catalog,
                                    &palette,
                                    &browse_decor,
                                    selected,
                                    &mut self.settings,
                                    &mut self.browse_toast,
                                    &mut save_browse_settings,
                                    loc,
                                )
                            })
                            .inner;
                        if save_browse_settings {
                            self.save_settings();
                        }
                        self.follow_nav(nav);
                    }
                    Page::Reader => {
                        let mut back = false;
                        let viewport = ui.max_rect();
                        let loc = self.locale();
                        if let Some(reader) = self.reader.as_mut() {
                            match reader.show(
                                ui,
                                &mut self.catalog,
                                viewport,
                                &palette,
                                self.reader_fullscreen,
                                loc,
                            ) {
                                Action::Back => back = true,
                                Action::ToggleFullscreen => {
                                    actions.push(Act::ToggleFullscreen);
                                }
                                Action::None | Action::FfmpegReady => {}
                            }
                        } else {
                            ui.label("No item is open.");
                        }
                        if back {
                            if self.reader_fullscreen {
                                self.reader_fullscreen = false;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
                            }
                            self.page = Page::Browse;
                            self.reader = None;
                            self.refresh();
                        }
                    }
                    Page::Photo => {
                        let mut back = false;
                        let viewport = ui.max_rect();
                        let loc = self.locale();
                        if let Some(photo) = self.photo.as_mut() {
                            match photo.show(
                                ui,
                                viewport,
                                &palette,
                                &self.catalog,
                                self.reader_fullscreen,
                                loc,
                            ) {
                                Action::Back => back = true,
                                Action::ToggleFullscreen => {
                                    actions.push(Act::ToggleFullscreen);
                                }
                                Action::None | Action::FfmpegReady => {}
                            }
                        } else {
                            ui.label(tl!(loc, "No photo is open."));
                            back = true;
                        }
                        if back {
                            if self.reader_fullscreen {
                                self.reader_fullscreen = false;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
                            }
                            self.page = Page::Browse;
                            self.photo = None;
                        }
                    }
                    Page::Video => {
                        let mut back = false;
                        let mut ffmpeg_ready = false;
                        let viewport = ui.max_rect();
                        let loc = self.locale();
                        if let Some(video) = self.video.as_mut() {
                            match video.show(ui, viewport, &palette, self.reader_fullscreen, loc) {
                                Action::Back => back = true,
                                Action::ToggleFullscreen => {
                                    actions.push(Act::ToggleFullscreen);
                                }
                                Action::FfmpegReady => ffmpeg_ready = true,
                                Action::None => {}
                            }
                        } else {
                            ui.label(tl!(loc, "No video is open."));
                            back = true;
                        }
                        if back {
                            self.persist_video_position();
                            if self.reader_fullscreen {
                                self.reader_fullscreen = false;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
                            }
                            self.page = Page::Browse;
                            self.video = None;
                        } else if ffmpeg_ready {
                            let own_dir = self.catalog.paths().tools_dir();
                            self.catalog
                                .set_tools(magpiecraft_tools::Toolchain::detect_with(Some(
                                    &own_dir,
                                )));
                            if let Some(key) = self.video.as_ref().map(|v| v.key().to_string()) {
                                self.open_video(&key);
                            }
                        }
                    }
                    Page::Ebook => {
                        let mut back = false;
                        let viewport = ui.max_rect();
                        let loc = self.locale();
                        if let Some(book) = self.ebook.as_mut() {
                            match book.show(ui, viewport, &palette, self.reader_fullscreen, loc) {
                                Action::Back => back = true,
                                Action::ToggleFullscreen => {
                                    actions.push(Act::ToggleFullscreen);
                                }
                                Action::None | Action::FfmpegReady => {}
                            }
                        } else {
                            ui.label(tl!(loc, "No book is open."));
                            back = true;
                        }
                        if back {
                            if let Some(book) = self.ebook.as_mut() {
                                book.persist_progress(&mut self.catalog);
                            }
                            if self.reader_fullscreen {
                                self.reader_fullscreen = false;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
                            }
                            self.page = Page::Browse;
                            self.ebook = None;
                        }
                    }
                    Page::Stats => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.stats_page(ui, &mut actions));
                    }
                    Page::Organise => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.organise_page(ui, &mut actions));
                    }
                    Page::Settings => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.settings_page(&ctx, ui, &mut actions));
                    }
                    Page::Help => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.help_page(ui));
                    }
                    Page::Onboarding => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let stats = self.stats.clone().unwrap_or_default();
                                let decor = self.decor();
                                let loc = self.locale();
                                crate::onboard::show(
                                    ui,
                                    &mut self.onboard,
                                    &palette,
                                    &decor,
                                    &mut actions,
                                    stats.libraries,
                                    stats.items,
                                    loc,
                                );
                            });
                    }
                }
            });
            if show_right_rail && rail_w > 0.0 {
                let split_x = rest.right() - rail_w - RIGHT_SPLITTER_W;
                let splitter_rect = egui::Rect::from_min_max(
                    egui::pos2(split_x, rest.top()),
                    egui::pos2(split_x + RIGHT_SPLITTER_W, rest.bottom()),
                );
                let split_id = ui.scope_id().with("right_rail_splitter");
                let split_resp = ui.interact(splitter_rect, split_id, egui::Sense::drag());
                if split_resp.dragged() {
                    let max_rail = (rest.width() - MIN_BROWSE_W - RIGHT_SPLITTER_W).max(0.0);
                    self.right_width = (self.right_width - split_resp.drag_delta().x)
                        .clamp(220.0, 520.0)
                        .min(max_rail.max(220.0));
                }
                if split_resp.drag_stopped() {
                    self.persist_shell();
                }
                if split_resp.hovered() || split_resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                ui.painter().line_segment(
                    [
                        egui::pos2(split_x + RIGHT_SPLITTER_W * 0.5, rest.top()),
                        egui::pos2(split_x + RIGHT_SPLITTER_W * 0.5, rest.bottom()),
                    ],
                    egui::Stroke::new(
                        if split_resp.hovered() || split_resp.dragged() {
                            2.0
                        } else {
                            1.0
                        },
                        theme::shell_divider_color(&palette),
                    ),
                );
                let rail_rect = egui::Rect::from_min_max(
                    egui::pos2(split_x + RIGHT_SPLITTER_W + 2.0, rest.top()),
                    egui::pos2(rest.right(), rest.bottom()),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(rail_rect), |ui| {
                    let loc = self.locale();
                    let palette = self.palette();
                    ui.set_min_height(rail_rect.height());
                    let mut tab_changed = false;
                    theme::tree_surface_frame(&palette).show(ui, |ui| {
                        ui.set_min_height(rail_rect.height() - 12.0);
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(
                                    self.right_tab == RightTab::Chat,
                                    tl!(loc, "Chat"),
                                )
                                .clicked()
                            {
                                self.right_tab = RightTab::Chat;
                                tab_changed = true;
                            }
                            if ui
                                .selectable_label(
                                    self.right_tab == RightTab::Metadata,
                                    tl!(loc, "Metadata"),
                                )
                                .clicked()
                            {
                                self.right_tab = RightTab::Metadata;
                                tab_changed = true;
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("X").clicked() {
                                        actions.push(Act::HideRail);
                                    }
                                },
                            );
                        });
                        ui.separator();
                        let pane = ui.available_rect_before_wrap();
                        match self.right_tab {
                            RightTab::Chat => self.show_chat(ui, pane, &palette, &mut actions),
                            RightTab::Metadata => {
                                self.show_metadata(ui, pane, &palette, &mut actions)
                            }
                        }
                        if tab_changed {
                            self.persist_shell();
                        }
                    });
                });
            }
            if audio_height > 0.0 && audio_strip.is_none() {
                audio_strip = Some(egui::Rect::from_min_max(
                    egui::pos2(content.left(), content.bottom()),
                    egui::pos2(content.right(), content.bottom() + audio_height),
                ));
            }
            if let Some(bar) = audio_strip {
                ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
                    theme::chrome_frame(&palette).show(ui, |ui| self.audio_bar(ui));
                });
            }
            ui.advance_cursor_after_rect(content);
        });

        if !immersive_reader {
            ui.scope_builder(egui::UiBuilder::new().max_rect(status), |ui| {
                theme::chrome_frame(&palette).show(ui, |ui| self.status_bar(ui, &mut actions));
            });
        }

        self.apply_actions(actions, &ctx);
        self.dialogs(&ctx);
    }
}

fn empty_browse() -> magpiecraft_core::BrowseView {
    magpiecraft_core::BrowseView {
        kind: None,
        library: None,
        mature: false,
        crumbs: Vec::new(),
        folders: Vec::new(),
        items: Vec::new(),
        total_folders: 0,
        total_items: 0,
    }
}

/// A painted preview of a skin: canvas, card, accent and one kind stripe.
fn skin_swatch(ui: &mut egui::Ui, palette: &SkinPalette, selected: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(64.0, 44.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, palette.canvas);
    let card = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 10.0, rect.top() + 6.0),
        egui::pos2(rect.right() - 10.0, rect.bottom() - 6.0),
    );
    painter.rect_filled(card, 3.0, palette.card);
    painter.rect_filled(
        egui::Rect::from_min_size(card.min, egui::vec2(3.0, card.height())),
        0.0,
        palette.kind_video,
    );
    painter.circle_filled(
        egui::pos2(card.right() - 10.0, card.center().y),
        4.0,
        palette.accent,
    );
    if selected {
        painter.rect_stroke(
            rect,
            4.0,
            egui::Stroke::new(2.0, palette.accent),
            egui::StrokeKind::Inside,
        );
    } else {
        painter.rect_stroke(
            rect,
            4.0,
            egui::Stroke::new(1.0, palette.border),
            egui::StrokeKind::Inside,
        );
    }
}

/// Browse key for the folder holding an item key (`lib:1|series/book.cbz` -> `lib:1|series`).
fn parent_browse_key_for_item(item_key: &str) -> String {
    let Some((prefix, rel)) = item_key.split_once('|') else {
        return item_key.to_string();
    };
    let Some(slash) = rel.rfind('/') else {
        return format!("{prefix}|");
    };
    format!("{prefix}|{}", &rel[..slash])
}

fn short_timestamp(ts: &str) -> String {
    let clean: String = ts.chars().take(16).collect();
    clean.replace('T', " ")
}

fn format_harvest_run_line(
    source: &str,
    count: usize,
    run: Option<&magpiecraft_core::HarvestRunView>,
) -> String {
    let Some(r) = run else {
        return format!("{source}: {count} rows | never run");
    };
    let when = short_timestamp(r.finished_at.as_deref().unwrap_or(&r.started_at));
    let mut line = format!(
        "{source}: {count} rows | last {when} (matched {}, stored {}, failed {}, {} ms)",
        r.matched, r.stored, r.failed, r.ms
    );
    if let Some(detail) = &r.detail {
        let trimmed = detail.trim();
        if !trimmed.is_empty() {
            let short: String = trimmed.chars().take(60).collect();
            line.push_str(&format!(" | {short}"));
        }
    }
    line
}

/// Open the file's parent folder in the OS file manager (selects the file when present).
fn reveal_in_file_manager(path: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = std::process::Command::new("explorer.exe");
        if path.exists() {
            // Explorer wants the quotes around the path only, and backslashes.
            let file = path.display().to_string().replace('/', "\\");
            cmd.raw_arg(format!("/select,\"{file}\""));
        } else if let Some(parent) = path.parent() {
            cmd.arg(parent);
        } else {
            return Err("no parent folder".to_string());
        }
        cmd.spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let target = path.parent().unwrap_or(path);
        std::process::Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

pub(crate) fn human_bytes(n: i64) -> String {
    let mut value = n as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < 4 {
        value /= 1024.0;
        unit += 1;
    }
    match unit {
        0 => format!("{n} B"),
        1 => format!("{value:.1} KiB"),
        2 => format!("{value:.1} MiB"),
        3 => format!("{value:.1} GiB"),
        _ => format!("{value:.2} TiB"),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn byte_sizes_are_human() {
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(1536), "1.5 KiB");
        assert!(human_bytes(3_221_225_472).ends_with("GiB"));
    }

    #[test]
    fn an_empty_browse_view_is_valid() {
        let view = empty_browse();
        assert!(view.crumbs.is_empty());
        assert_eq!(view.total_items, 0);
    }

    #[test]
    fn parent_browse_key_for_nested_items() {
        assert_eq!(
            parent_browse_key_for_item("lib:1|Steamboat Willie/Steamboat Willie (1928).cbz"),
            "lib:1|Steamboat Willie"
        );
        assert_eq!(parent_browse_key_for_item("lib:4|still.png"), "lib:4|");
    }

    #[test]
    fn harvest_run_line_formats_missing_and_completed_runs() {
        assert_eq!(
            format_harvest_run_line("plex", 0, None),
            "plex: 0 rows | never run"
        );
        let run = magpiecraft_core::HarvestRunView {
            source: "immich".to_string(),
            started_at: "2026-12-06T23:10:00Z".to_string(),
            finished_at: Some("2026-12-06T23:11:05Z".to_string()),
            matched: 12,
            stored: 11,
            missed: 2,
            failed: 1,
            ms: 340,
            detail: Some("timeout on 1 album".to_string()),
        };
        let line = format_harvest_run_line("immich", 11, Some(&run));
        assert!(line.contains("immich: 11 rows"));
        assert!(line.contains("2026-12-06 23:11"));
        assert!(line.contains("matched 12, stored 11, failed 1, 340 ms"));
        assert!(line.contains("timeout on 1 album"));
    }
}
