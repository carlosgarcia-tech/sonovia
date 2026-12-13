//! SQLite schema and connection setup.
//!
//! The schema is versioned with SQLite's `user_version` pragma. A database
//! written by a newer build is rejected instead of being silently corrupted.

use std::path::Path;

use rusqlite::Connection;
use sonovia_domain::{StoreError, StoreResult};

/// Schema version understood by this build.
pub const SCHEMA_VERSION: u32 = 4;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS books (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    path TEXT NOT NULL UNIQUE,
    format TEXT NOT NULL,
    title TEXT,
    authors TEXT NOT NULL DEFAULT '[]',
    language TEXT,
    publisher TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS chapters (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    book_id INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
    chapter_index INTEGER NOT NULL,
    parser_id TEXT NOT NULL,
    title TEXT NOT NULL,
    level INTEGER NOT NULL,
    text TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    render_engine TEXT,
    render_voice_es TEXT,
    render_voice_en TEXT,
    UNIQUE(book_id, chapter_index)
);

CREATE TABLE IF NOT EXISTS fragments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    chapter_id INTEGER NOT NULL REFERENCES chapters(id) ON DELETE CASCADE,
    fragment_index INTEGER NOT NULL,
    text TEXT NOT NULL,
    state TEXT NOT NULL,
    audio BLOB,
    duration_ms INTEGER,
    error TEXT,
    attempts INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    engine TEXT,
    voice TEXT,
    UNIQUE(chapter_id, fragment_index)
);

CREATE INDEX IF NOT EXISTS idx_fragments_chapter_state
    ON fragments(chapter_id, state);

CREATE TABLE IF NOT EXISTS playback_positions (
    chapter_id INTEGER PRIMARY KEY REFERENCES chapters(id) ON DELETE CASCADE,
    position_ms INTEGER NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

PRAGMA user_version = 4;
"#;

/// Rewrites the v2 fragment-based marks into chapter-time marks.
///
/// A saved fragment is translated to the sum of the durations before it plus
/// its offset. When any previous duration is unknown the conversion is not
/// trustworthy, so the mark is reset to the start of the chapter instead of
/// inventing a position.
const MIGRATE_V2_TO_V3: &str = r#"
BEGIN;
ALTER TABLE playback_positions RENAME TO playback_positions_v2;
CREATE TABLE playback_positions (
    chapter_id INTEGER PRIMARY KEY REFERENCES chapters(id) ON DELETE CASCADE,
    position_ms INTEGER NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
INSERT INTO playback_positions (chapter_id, position_ms, updated_at)
SELECT p.chapter_id,
       CASE WHEN EXISTS (
           SELECT 1 FROM fragments f
           WHERE f.chapter_id = p.chapter_id
             AND f.fragment_index < p.fragment_index
             AND f.duration_ms IS NULL
       ) THEN 0
       ELSE COALESCE((
           SELECT SUM(f.duration_ms) FROM fragments f
           WHERE f.chapter_id = p.chapter_id
             AND f.fragment_index < p.fragment_index
       ), 0) + p.offset_ms
       END,
       p.updated_at
FROM playback_positions_v2 p;
DROP TABLE playback_positions_v2;
COMMIT;
"#;

/// Adds the render profile and the settings table introduced in v4.
///
/// A `NULL` render engine means the audio was produced by Edge before v4, so
/// existing rows keep their meaning without a rewrite. `settings` is created
/// by [`SCHEMA`] itself; only the columns need `ALTER TABLE`, which SQLite
/// cannot express idempotently.
const MIGRATE_V3_TO_V4: &str = r#"
BEGIN;
ALTER TABLE chapters ADD COLUMN render_engine TEXT;
ALTER TABLE chapters ADD COLUMN render_voice_es TEXT;
ALTER TABLE chapters ADD COLUMN render_voice_en TEXT;
ALTER TABLE fragments ADD COLUMN engine TEXT;
ALTER TABLE fragments ADD COLUMN voice TEXT;
COMMIT;
"#;

/// Opens (and creates when missing) a file-backed database.
pub fn open_file(path: &Path) -> StoreResult<Connection> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)
            .map_err(|error| storage("create store directory", error))?;
    }
    let connection = Connection::open(path).map_err(|error| storage("open store", error))?;
    configure(connection, true)
}

/// Opens a private in-memory database, used by tests and benchmarks.
pub fn open_memory() -> StoreResult<Connection> {
    let connection =
        Connection::open_in_memory().map_err(|error| storage("open in-memory store", error))?;
    configure(connection, false)
}

fn configure(connection: Connection, persistent: bool) -> StoreResult<Connection> {
    // WAL keeps incremental writes durable without blocking readers; an
    // in-memory database does not support it.
    let pragmas = if persistent {
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;"
    } else {
        "PRAGMA foreign_keys = ON;"
    };
    connection
        .execute_batch(pragmas)
        .map_err(|error| storage("configure store", error))?;
    let version = read_version(&connection)?;
    if version > SCHEMA_VERSION {
        return Err(StoreError::IncompatibleSchema {
            found: version,
            expected: SCHEMA_VERSION,
        });
    }
    migrate(&connection, version)?;
    connection
        .execute_batch(SCHEMA)
        .map_err(|error| storage("create schema", error))?;
    Ok(connection)
}

/// Applies every migration the database still needs.
///
/// Steps are keyed by the exact version that needs them, not by "anything
/// older": a future v5 must not re-run the v4 `ALTER TABLE` statements, which
/// would fail on duplicate columns. Version 0 is a fresh database, created
/// whole by [`SCHEMA`].
fn migrate(connection: &Connection, version: u32) -> StoreResult<()> {
    if version == 2 {
        connection
            .execute_batch(MIGRATE_V2_TO_V3)
            .map_err(|error| storage("migrate schema v2 to v3", error))?;
    }
    // v1, v2 and v3 share the tables that v4 extends; their columns are added
    // in one step, and the transaction makes it all-or-nothing.
    if (1..4).contains(&version) {
        connection
            .execute_batch(MIGRATE_V3_TO_V4)
            .map_err(|error| storage("migrate schema v3 to v4", error))?;
    }
    Ok(())
}

fn read_version(connection: &Connection) -> StoreResult<u32> {
    let version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|error| storage("read schema version", error))?;
    u32::try_from(version).map_err(|_| StoreError::Storage {
        context: "read schema version",
        reason: format!("negative user_version {version}"),
    })
}

/// Builds a storage error with a consistent shape.
pub fn storage(context: &'static str, error: impl std::fmt::Display) -> StoreError {
    StoreError::Storage {
        context,
        reason: error.to_string(),
    }
}
