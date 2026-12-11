//! In-app text reader: EPUB chapters via rbook + html2text; PDF pages via pdf-extract.
//!
//! rbook on crates.io is EPUB-only today; PDF uses the same scrolling UI until rbook ships PDF.

use crate::reader::Action;
use crate::skins::SkinPalette;
use magpiecraft_core::Catalog;
use rbook::epub::Epub;
use std::path::Path;

pub struct EbookView {
    key: String,
    title: String,
    backend: Option<BookBackend>,
    chapter: usize,
    body: String,
    error: Option<String>,
    escape_requested: bool,
}

enum BookBackend {
    Epub {
        /// Boxed: the parsed EPUB is far larger than the PDF variant.
        epub: Box<Epub>,
        spine_indices: Vec<usize>,
    },
    Pdf {
        pages: Vec<String>,
    },
}

impl EbookView {
    pub fn open(catalog: &Catalog, key: &str) -> Self {
        let item = match catalog.item(key) {
            Ok(i) => i,
            Err(e) => {
                return Self::error_only(key, String::new(), format!("cannot open book: {e}"))
            }
        };
        let path = match catalog.item_file(key) {
            Ok(p) => p,
            Err(e) => {
                return Self::error_only(key, item.title, format!("cannot open book: {e}"));
            }
        };
        let saved = item
            .progress
            .as_ref()
            .map(|p| usize::try_from(p.page.saturating_sub(1)).unwrap_or(0))
            .unwrap_or(0);
        let is_pdf = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
        if is_pdf {
            Self::open_pdf(key, item.title, &path, saved)
        } else {
            Self::open_epub(key, item.title, &path, saved)
        }
    }

    fn open_epub(key: &str, fallback_title: String, path: &Path, saved_chapter: usize) -> Self {
        let epub = match Epub::open(path) {
            Ok(e) => e,
            Err(e) => {
                return Self::error_only(
                    key,
                    fallback_title,
                    format!("not a readable EPUB ({}): {e}", path.display()),
                );
            }
        };
        let spine_indices = linear_spine_indices(&epub);
        if spine_indices.is_empty() {
            return Self::error_only(
                key,
                fallback_title,
                "EPUB has no linear readable chapters (fixed-layout books are not supported yet)"
                    .to_string(),
            );
        }
        let title = epub
            .metadata()
            .title()
            .map(|t| t.value().to_string())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(fallback_title);
        let chapter = saved_chapter.min(spine_indices.len().saturating_sub(1));
        let backend = BookBackend::Epub {
            epub: Box::new(epub),
            spine_indices,
        };
        let (body, error) = match load_body(&backend, chapter, 72) {
            Ok(t) => (t, None),
            Err(e) => (String::new(), Some(e)),
        };
        EbookView {
            key: key.to_string(),
            title,
            backend: Some(backend),
            chapter,
            body,
            error,
            escape_requested: false,
        }
    }

    fn open_pdf(key: &str, fallback_title: String, path: &Path, saved_page: usize) -> Self {
        let pages = match pdf_extract::extract_text_by_pages(path) {
            Ok(p) => p,
            Err(e) => {
                return Self::error_only(
                    key,
                    fallback_title,
                    format!(
                        "cannot read PDF text ({}): {e}. Scanned PDFs need the page reader (PdfCraft).",
                        path.display()
                    ),
                );
            }
        };
        if pages.is_empty() {
            return Self::error_only(
                key,
                fallback_title,
                format!("PDF has no pages ({})", path.display()),
            );
        }
        let has_text = pages.iter().any(|p| !p.trim().is_empty());
        if !has_text {
            return Self::error_only(
                key,
                fallback_title,
                "this PDF has no extractable text (likely a scan). Open it from a comics library with PdfCraft for page images."
                    .to_string(),
            );
        }
        let chapter = saved_page.min(pages.len().saturating_sub(1));
        let backend = BookBackend::Pdf { pages };
        let (body, error) = match load_body(&backend, chapter, 72) {
            Ok(t) => (t, None),
            Err(e) => (String::new(), Some(e)),
        };
        EbookView {
            key: key.to_string(),
            title: fallback_title,
            backend: Some(backend),
            chapter,
            body,
            error,
            escape_requested: false,
        }
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    fn chapter_count(&self) -> usize {
        match self.backend.as_ref() {
            Some(BookBackend::Epub { spine_indices, .. }) => spine_indices.len(),
            Some(BookBackend::Pdf { pages }) => pages.len(),
            None => 0,
        }
    }

    fn nav_label(&self, loc: magpiecraft_core::i18n::Lang) -> String {
        match self.backend.as_ref() {
            Some(BookBackend::Pdf { .. }) => magpiecraft_core::i18n::t(loc, "Page"),
            _ => magpiecraft_core::i18n::t(loc, "Chapter"),
        }
    }

    pub fn persist_progress(&self, catalog: &mut Catalog) {
        if self.backend.is_none() {
            return;
        }
        let _ = catalog.progress_set(
            &self.key,
            self.chapter + 1,
            Some(self.chapter_count()),
            false,
        );
    }

    pub fn keyboard_action(&mut self, ctx: &egui::Context) {
        let (esc, left, right) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
            )
        });
        if left {
            self.prev_chapter(72);
        }
        if right {
            self.next_chapter(72);
        }
        if esc {
            self.escape_requested = true;
        }
    }

    fn prev_chapter(&mut self, wrap_cols: usize) {
        if self.chapter == 0 || self.backend.is_none() {
            return;
        }
        self.chapter -= 1;
        self.reload_body(wrap_cols);
    }

    fn next_chapter(&mut self, wrap_cols: usize) {
        if self.backend.is_none() || self.chapter + 1 >= self.chapter_count() {
            return;
        }
        self.chapter += 1;
        self.reload_body(wrap_cols);
    }

    fn reload_body(&mut self, wrap_cols: usize) {
        let Some(ref backend) = self.backend else {
            return;
        };
        match load_body(backend, self.chapter, wrap_cols) {
            Ok(t) => {
                self.body = t;
                self.error = None;
            }
            Err(e) => {
                self.body.clear();
                self.error = Some(e);
            }
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        viewport: egui::Rect,
        palette: &SkinPalette,
        viewer_fullscreen: bool,
        loc: magpiecraft_core::i18n::Lang,
    ) -> Action {
        if self.escape_requested {
            return Action::Back;
        }

        let mut action = Action::None;
        ui.painter().rect_filled(viewport, 0.0, palette.canvas);
        ui.scope_builder(egui::UiBuilder::new().max_rect(viewport), |ui| {
            let show_title = !viewer_fullscreen;
            let chrome_h = if show_title { 28.0 } else { 0.0 };
            let canvas = egui::Rect::from_min_max(
                egui::pos2(viewport.left(), viewport.top() + chrome_h),
                viewport.right_bottom(),
            );
            if show_title {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&self.title)
                            .strong()
                            .color(palette.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(tl!(
                                loc,
                                "Left/Right page - Esc back - F11 fullscreen"
                            ))
                            .small()
                            .color(palette.text_dim),
                        );
                    });
                });
            }
            let bar_h = if self.backend.is_some() { 40.0 } else { 0.0 };
            let text_area = egui::Rect::from_min_max(
                canvas.left_top(),
                egui::pos2(canvas.right(), canvas.bottom() - bar_h),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(text_area), |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                if let Some(err) = &self.error {
                    ui.label(egui::RichText::new(err).color(palette.accent));
                }
                if self.backend.is_some() {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .wheel_scroll_multiplier(egui::vec2(1.0, -1.0))
                        .show(ui, |ui| {
                            ui.set_width(text_area.width() - 16.0);
                            if self.body.is_empty() && self.error.is_none() {
                                ui.label(
                                    egui::RichText::new(tl!(loc, "(empty page)"))
                                        .color(palette.text_dim),
                                );
                            } else {
                                ui.label(egui::RichText::new(&self.body).color(palette.text));
                            }
                        });
                }
            });
            if self.backend.is_some() {
                let bar = egui::Rect::from_min_max(
                    egui::pos2(canvas.left(), canvas.bottom() - bar_h),
                    canvas.right_bottom(),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
                    ui.horizontal_centered(|ui| {
                        let total = self.chapter_count();
                        let label = self.nav_label(loc);
                        let can_prev = self.chapter > 0;
                        let can_next = self.chapter + 1 < total;
                        if ui
                            .add_enabled(can_prev, egui::Button::new(tl!(loc, "Prev")))
                            .clicked()
                        {
                            self.prev_chapter(72);
                        }
                        ui.label(format!("{label} {} / {}", self.chapter + 1, total.max(1)));
                        if ui
                            .add_enabled(can_next, egui::Button::new(tl!(loc, "Next")))
                            .clicked()
                        {
                            self.next_chapter(72);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(tl!(loc, "F11 fullscreen")).clicked() {
                                action = Action::ToggleFullscreen;
                            }
                        });
                    });
                });
            }
        });
        action
    }

    fn error_only(key: &str, title: String, message: String) -> Self {
        EbookView {
            key: key.to_string(),
            title,
            backend: None,
            chapter: 0,
            body: String::new(),
            error: Some(message),
            escape_requested: false,
        }
    }
}

fn load_body(backend: &BookBackend, index: usize, wrap_cols: usize) -> Result<String, String> {
    match backend {
        BookBackend::Epub {
            epub,
            spine_indices,
        } => {
            let spine_i = *spine_indices
                .get(index)
                .ok_or_else(|| "chapter out of range".to_string())?;
            load_epub_chapter(epub, spine_i, wrap_cols)
        }
        BookBackend::Pdf { pages } => pages
            .get(index)
            .map(|p| p.trim().to_string())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "(no text on this page)".to_string()),
    }
}

fn linear_spine_indices(epub: &Epub) -> Vec<usize> {
    let spine = epub.spine();
    let mut out = Vec::new();
    for i in 0..spine.len() {
        let Some(entry) = spine.get(i) else {
            continue;
        };
        if !entry.is_linear() {
            continue;
        }
        if entry.manifest_entry().is_none() {
            continue;
        }
        out.push(i);
    }
    out
}

fn load_epub_chapter(epub: &Epub, spine_index: usize, wrap_cols: usize) -> Result<String, String> {
    let entry = epub
        .spine()
        .get(spine_index)
        .ok_or_else(|| "chapter out of range".to_string())?;
    let manifest = entry
        .manifest_entry()
        .ok_or_else(|| "chapter missing from manifest".to_string())?;
    let html = manifest.read_str().map_err(|e| e.to_string())?;
    html2text::from_read(html.as_bytes(), wrap_cols).map_err(|e| e.to_string())
}
