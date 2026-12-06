//! Schema and migrations.
//!
//! Migration rule: never rewrite an old statement's meaning. Add a new numbered
//! block and bump `SCHEMA_VERSION`. Every statement here is `IF NOT EXISTS`, so a
//! fresh file and an existing file both end up valid.

pub const SCHEMA_VERSION: &str = "7";

/// Additive step from schema 1 to 2: the review queue needs to know how confident
/// the filename parse was, and whether a human should look at it.
pub const MIGRATE_1_TO_2: &str = r#"
ALTER TABLE items ADD COLUMN confidence REAL NOT NULL DEFAULT 0;
ALTER TABLE items ADD COLUMN needs_review INTEGER NOT NULL DEFAULT 0;
"#;

/// Additive step from schema 2 to 3: an item carries its own media kind, because a
/// video in a comics library is still a video.
pub const MIGRATE_2_TO_3: &str = r#"
ALTER TABLE items ADD COLUMN media_kind TEXT NOT NULL DEFAULT '';
"#;

/// Data step from schema 3 to 4: rows written before the kind column existed take
/// their kind from the library they live in. That is exactly right for everything
/// the old scanner indexed (comic archives, page folders, PDFs in book libraries);
/// the next scan refines anything else.
pub const MIGRATE_3_TO_4: &str = r#"
UPDATE items
   SET media_kind = COALESCE(
       (SELECT kind FROM libraries WHERE libraries.id = items.library_id),
       'other')
 WHERE media_kind = '';
"#;

/// Additive step from schema 4 to 5: films and tracks resume in seconds, not pages.
pub const MIGRATE_4_TO_5: &str = r#"
ALTER TABLE items ADD COLUMN duration_secs INTEGER;
ALTER TABLE progress ADD COLUMN position_secs INTEGER;
ALTER TABLE progress ADD COLUMN duration_secs INTEGER;
"#;

/// Additive step from schema 5 to 6: checksum verifications are recorded per run so
/// "what is due" is a query, not a guess.
pub const MIGRATE_5_TO_6: &str = r#"
CREATE TABLE IF NOT EXISTS verifications (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    library_id INTEGER NOT NULL,
    checked_at TEXT NOT NULL,
    checked    INTEGER NOT NULL,
    ok         INTEGER NOT NULL,
    missing    INTEGER NOT NULL,
    changed    INTEGER NOT NULL,
    baseline   INTEGER NOT NULL DEFAULT 0,
    ms         INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_verifications_library ON verifications(library_id, checked_at);
"#;

/// Additive step from schema 6 to 7: harvested metadata from Plex, Calibre and other
/// read-only sources (never written back to those apps).
pub const MIGRATE_6_TO_7: &str = r#"
CREATE TABLE IF NOT EXISTS item_enrichment (
    library_id   INTEGER NOT NULL,
    rel          TEXT NOT NULL,
    source       TEXT NOT NULL,
    harvested_at TEXT NOT NULL,
    payload      TEXT NOT NULL,
    PRIMARY KEY (library_id, rel, source)
);
CREATE INDEX IF NOT EXISTS idx_item_enrichment_source ON item_enrichment(source);

CREATE TABLE IF NOT EXISTS harvest_runs (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    source      TEXT NOT NULL,
    started_at  TEXT NOT NULL,
    finished_at TEXT,
    matched     INTEGER NOT NULL DEFAULT 0,
    stored      INTEGER NOT NULL DEFAULT 0,
    missed      INTEGER NOT NULL DEFAULT 0,
    failed      INTEGER NOT NULL DEFAULT 0,
    ms          INTEGER NOT NULL DEFAULT 0,
    detail      TEXT
);
CREATE INDEX IF NOT EXISTS idx_harvest_runs_source ON harvest_runs(source, started_at);
"#;

pub const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS libraries (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL UNIQUE,
    root        TEXT NOT NULL,
    kind        TEXT NOT NULL,
    mature      INTEGER NOT NULL DEFAULT 0,
    rtl_default INTEGER,
    created_at  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS dirs (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    library_id INTEGER NOT NULL,
    rel        TEXT NOT NULL,
    parent     TEXT NOT NULL,
    name       TEXT NOT NULL,
    volume     INTEGER NOT NULL DEFAULT 0,
    UNIQUE(library_id, rel)
);
CREATE INDEX IF NOT EXISTS idx_dirs_parent ON dirs(library_id, parent);

CREATE TABLE IF NOT EXISTS series (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    library_id INTEGER NOT NULL,
    rel        TEXT NOT NULL,
    title      TEXT NOT NULL,
    rtl        INTEGER,
    UNIQUE(library_id, rel)
);

CREATE TABLE IF NOT EXISTS items (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    library_id INTEGER NOT NULL,
    rel        TEXT NOT NULL,
    parent     TEXT NOT NULL,
    name       TEXT NOT NULL,
    title      TEXT NOT NULL,
    container  TEXT NOT NULL,
    size       INTEGER NOT NULL DEFAULT 0,
    mtime      INTEGER NOT NULL DEFAULT 0,
    page_count INTEGER,
    series_id  INTEGER,
    volume     TEXT,
    rtl        INTEGER,
    comic_info INTEGER NOT NULL DEFAULT 0,
    hash       TEXT,
    page_offset INTEGER NOT NULL DEFAULT 0,
    missing    INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL,
    UNIQUE(library_id, rel)
);
CREATE INDEX IF NOT EXISTS idx_items_parent ON items(library_id, parent, missing);
CREATE INDEX IF NOT EXISTS idx_items_size ON items(size);
CREATE INDEX IF NOT EXISTS idx_items_series ON items(series_id);

CREATE TABLE IF NOT EXISTS progress (
    key        TEXT PRIMARY KEY,
    page       INTEGER NOT NULL,
    total      INTEGER NOT NULL,
    finished   INTEGER NOT NULL DEFAULT 0,
    title      TEXT,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS scans (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    library_id  INTEGER,
    started_at  TEXT NOT NULL,
    finished_at TEXT,
    added       INTEGER NOT NULL DEFAULT 0,
    updated     INTEGER NOT NULL DEFAULT 0,
    missing     INTEGER NOT NULL DEFAULT 0,
    total       INTEGER NOT NULL DEFAULT 0,
    ms          INTEGER NOT NULL DEFAULT 0,
    full        INTEGER NOT NULL DEFAULT 0
);

CREATE VIRTUAL TABLE IF NOT EXISTS items_fts USING fts5(
    title,
    series,
    path,
    library,
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TABLE IF NOT EXISTS item_enrichment (
    library_id   INTEGER NOT NULL,
    rel          TEXT NOT NULL,
    source       TEXT NOT NULL,
    harvested_at TEXT NOT NULL,
    payload      TEXT NOT NULL,
    PRIMARY KEY (library_id, rel, source)
);
CREATE INDEX IF NOT EXISTS idx_item_enrichment_source ON item_enrichment(source);

CREATE TABLE IF NOT EXISTS harvest_runs (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    source      TEXT NOT NULL,
    started_at  TEXT NOT NULL,
    finished_at TEXT,
    matched     INTEGER NOT NULL DEFAULT 0,
    stored      INTEGER NOT NULL DEFAULT 0,
    missed      INTEGER NOT NULL DEFAULT 0,
    failed      INTEGER NOT NULL DEFAULT 0,
    ms          INTEGER NOT NULL DEFAULT 0,
    detail      TEXT
);
CREATE INDEX IF NOT EXISTS idx_harvest_runs_source ON harvest_runs(source, started_at);
"#;
