//! SQLite schema and connection setup.
//!
//! The schema is versioned with SQLite's `user_version` pragma. A database
//! written by a newer build is rejected instead of being silently corrupted.

use std::path::Path;

use rusqlite::Connection;
use sonovia_domain::{StoreError, StoreResult};

/// Schema version understood by this build.
pub const SCHEMA_VERSION: u32 = 2;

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
    UNIQUE(chapter_id, fragment_index)
);

CREATE INDEX IF NOT EXISTS idx_fragments_chapter_state
    ON fragments(chapter_id, state);

CREATE TABLE IF NOT EXISTS playback_positions (
    chapter_id INTEGER PRIMARY KEY REFERENCES chapters(id) ON DELETE CASCADE,
    fragment_index INTEGER NOT NULL,
    offset_ms INTEGER NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

PRAGMA user_version = 2;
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
    ensure_compatible_version(&connection)?;
    connection
        .execute_batch(SCHEMA)
        .map_err(|error| storage("create schema", error))?;
    Ok(connection)
}

fn ensure_compatible_version(connection: &Connection) -> StoreResult<()> {
    let version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|error| storage("read schema version", error))?;
    let version = u32::try_from(version).map_err(|_| StoreError::Storage {
        context: "read schema version",
        reason: format!("negative user_version {version}"),
    })?;
    if version > SCHEMA_VERSION {
        return Err(StoreError::IncompatibleSchema {
            found: version,
            expected: SCHEMA_VERSION,
        });
    }
    Ok(())
}

/// Builds a storage error with a consistent shape.
pub fn storage(context: &'static str, error: impl std::fmt::Display) -> StoreError {
    StoreError::Storage {
        context,
        reason: error.to_string(),
    }
}
