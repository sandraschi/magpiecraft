//! Video posters: imported on a worker thread, uploaded to GPU textures on
//! the UI thread.
//!
//! Posters are requested lazily, only for cards that are on screen. The
//! worker owns its own catalogue handle and a lazily built Plex index, so
//! the UI thread never waits on the Plex database, a bundle walk or an
//! ffmpeg frame grab. Imported JPEGs live in the same cover cache as page
//! covers; the label face stays as the fallback while a poster is missing.

use crate::covers::load_texture;
use magpiecraft_core::{Catalog, Paths};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};

const MAX_TEXTURES: usize = 200;
const LOADS_PER_FRAME: usize = 2;

enum Done {
    Imported(String),
    Failed(String),
}

pub struct PosterCache {
    tx: Sender<String>,
    rx: Receiver<Done>,
    textures: HashMap<String, egui::TextureHandle>,
    requested: HashSet<String>,
    failed: HashSet<String>,
}

/// Cached JPEG already on disk for this item key.
fn cache_hit(catalog: &Catalog, key: &str) -> bool {
    magpiecraft_core::cover::cache_file_for(&catalog.paths().covers_dir(), key).is_file()
}

impl PosterCache {
    pub fn new(paths: Paths) -> Self {
        let (job_tx, job_rx) = channel::<String>();
        let (done_tx, done_rx) = channel::<Done>();
        std::thread::Builder::new()
            .name("magpie-posters".to_string())
            .spawn(move || {
                let catalog = match Catalog::open(paths) {
                    Ok(c) => c,
                    Err(_) => return,
                };
                let mut plex: Option<magpiecraft_tools::plex::PlexIndex> = None;
                while let Ok(key) = job_rx.recv() {
                    // Fast path first: cached JPEGs, own-image content and
                    // sidecars need no Plex walk and no frame grab, so swept
                    // libraries and photos paint instantly. Only a real miss
                    // builds the index and runs the full chain.
                    let mut done = cache_hit(&catalog, &key);
                    if !done {
                        done = catalog.import_poster_fast(&key).unwrap_or(false);
                    }
                    if !done {
                        if plex.is_none() {
                            plex = catalog
                                .plex_home()
                                .map(|h| magpiecraft_tools::plex::PlexIndex::open(&h));
                        }
                        match plex.as_ref() {
                            Some(index) => {
                                done = catalog.import_poster(index, &key).is_ok()
                                    && cache_hit(&catalog, &key);
                            }
                            None => {
                                done = catalog.import_poster_without_plex(&key).is_ok()
                                    && cache_hit(&catalog, &key);
                            }
                        }
                    }
                    let msg = if done {
                        Done::Imported(key)
                    } else {
                        Done::Failed(key)
                    };
                    if done_tx.send(msg).is_err() {
                        break;
                    }
                }
            })
            .ok();
        PosterCache {
            tx: job_tx,
            rx: done_rx,
            textures: HashMap::new(),
            requested: HashSet::new(),
            failed: HashSet::new(),
        }
    }

    /// Ask for a poster once. The worker imports through Plex, sidecars,
    /// preview thumbs and ffmpeg, in that order.
    pub fn request(&mut self, key: &str) {
        if self.textures.contains_key(key)
            || self.requested.contains(key)
            || self.failed.contains(key)
        {
            return;
        }
        if self.tx.send(key.to_string()).is_ok() {
            self.requested.insert(key.to_string());
        }
    }

    pub fn texture(&self, key: &str) -> Option<&egui::TextureHandle> {
        self.textures.get(key)
    }

    pub fn failed(&self, key: &str) -> bool {
        self.failed.contains(key)
    }

    /// Upload finished posters. Call once per frame.
    pub fn poll(&mut self, ctx: &egui::Context, covers_dir: &std::path::Path) {
        let mut loads = 0usize;
        while loads < LOADS_PER_FRAME {
            match self.rx.try_recv() {
                Ok(Done::Imported(key)) => {
                    loads += 1;
                    let path = magpiecraft_core::cover::cache_file_for(covers_dir, &key);
                    if path.is_file() {
                        if let Some(handle) = load_texture(ctx, &key, &path) {
                            self.textures.insert(key, handle);
                            continue;
                        }
                    }
                    self.failed.insert(key);
                }
                Ok(Done::Failed(key)) => {
                    self.failed.insert(key);
                }
                Err(_) => break,
            }
        }
        if self.textures.len() > MAX_TEXTURES {
            // Same bound as covers: drop the GPU copies, keep the JPEGs,
            // and let visible cards request again.
            self.textures.clear();
            self.requested.clear();
            self.failed.clear();
        }
    }
}
