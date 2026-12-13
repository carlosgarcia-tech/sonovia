//! Schema migration tests.
//!
//! Opening a database written by an older build must move it to the current
//! version without losing audio, playback positions or rows. A database
//! written by a newer build must be rejected instead of being opened with a
//! schema this build does not understand.

use sonovia_domain::{
    AudiobookStore, ChapterId, EngineChoice, FragmentState, LibraryStore, PlaybackPosition,
    PlaybackStore, SettingsStore, StoreError,
};
use sonovia_persistence::{SqliteStore, SCHEMA_VERSION};

/// Columns added in v4, per table.
const RENDER_PROFILE_COLUMNS: [(&str, &str); 5] = [
    ("chapters", "render_engine"),
    ("chapters", "render_voice_es"),
    ("chapters", "render_voice_en"),
    ("fragments", "engine"),
    ("fragments", "voice"),
];

#[test]
fn rejects_a_newer_schema() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("library.db");
    {
        let store = SqliteStore::open(&path).expect("create schema");
        drop(store);
    }
    let connection = rusqlite::Connection::open(&path).expect("raw connection");
    connection
        .execute_batch("PRAGMA user_version = 5;")
        .expect("bump version");
    drop(connection);

    let error = match SqliteStore::open(&path) {
        Ok(_) => panic!("a newer schema must be rejected"),
        Err(error) => error,
    };
    assert!(matches!(
        error,
        StoreError::IncompatibleSchema {
            found: 5,
            expected: SCHEMA_VERSION
        }
    ));
}

#[test]
fn fresh_database_has_the_render_profile_columns() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("fresh.db");
    drop(SqliteStore::open(&path).expect("create schema"));

    let connection = rusqlite::Connection::open(&path).expect("raw connection");
    assert_render_profile_columns(&connection);
}

#[test]
fn migrates_a_version_one_database_without_losing_rows() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("legacy.db");
    {
        let connection = rusqlite::Connection::open(&path).expect("raw open");
        connection.execute_batch(V1_SCHEMA).expect("v1 schema");
        connection
            .execute_batch(
                "INSERT INTO books (id, path, format, authors)
                     VALUES (1, '/tmp/legacy.epub', 'epub', '[\"Ana\"]');
                 INSERT INTO chapters
                     (id, book_id, chapter_index, parser_id, title, level, text)
                     VALUES (1, 1, 1, 'epub:legacy', 'Legado', 1, 'texto');
                 INSERT INTO fragments
                     (chapter_id, fragment_index, text, state, audio, duration_ms, attempts)
                     VALUES (1, 0, 'texto', 'validated', X'0102', 500, 1);",
            )
            .expect("legacy rows");
    }

    let store = SqliteStore::open(&path).expect("migrated");
    let book_id = store
        .book_id("/tmp/legacy.epub")
        .expect("book lookup")
        .expect("book exists");
    let chapters = store.chapters(book_id).expect("chapters");
    assert_eq!(chapters.len(), 1);
    let fragments = store.fragments(chapters[0].id).expect("fragments");
    assert_eq!(fragments.len(), 1);
    assert_eq!(fragments[0].state, FragmentState::Validated);
    assert_eq!(fragments[0].audio_bytes, Some(2));

    store
        .save_position(chapters[0].id, &PlaybackPosition { position_ms: 100 })
        .expect("migrated playback table works");
    assert_eq!(
        store.engine().expect("legacy engine"),
        EngineChoice::Edge,
        "audio rendered before v4 came from Edge"
    );

    drop(store);
    let connection = rusqlite::Connection::open(&path).expect("raw verify");
    assert_eq!(read_version(&connection), SCHEMA_VERSION);
    assert_render_profile_columns(&connection);
}

#[test]
fn migrates_v2_positions_to_chapter_time() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("v2.db");
    write_v2_fixture(&path);

    let store = SqliteStore::open(&path).expect("migrated");
    assert_eq!(
        store.position(ChapterId::new(1)).expect("known"),
        Some(PlaybackPosition { position_ms: 1_500 })
    );
    assert_eq!(
        store.position(ChapterId::new(2)).expect("unknown"),
        Some(PlaybackPosition { position_ms: 0 })
    );

    drop(store);
    let connection = rusqlite::Connection::open(&path).expect("raw verify");
    assert_eq!(read_version(&connection), SCHEMA_VERSION);
    assert_eq!(
        table_columns(&connection, "playback_positions"),
        ["chapter_id", "position_ms", "updated_at"]
    );
    assert_render_profile_columns(&connection);
}

#[test]
fn migrates_v3_keeping_audio_and_legacy_engine() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("v3.db");
    write_v3_fixture(&path);

    let store = SqliteStore::open(&path).expect("migrated");
    let fragments = store.fragments(ChapterId::new(1)).expect("fragments");
    assert_eq!(fragments.len(), 1, "rows are kept");
    assert_eq!(fragments[0].state, FragmentState::Validated);
    assert_eq!(fragments[0].audio_bytes, Some(3), "audio is not rewritten");
    assert_eq!(fragments[0].duration_ms, Some(500));
    assert_eq!(
        store.position(ChapterId::new(1)).expect("position"),
        Some(PlaybackPosition { position_ms: 250 })
    );
    assert_eq!(store.engine().expect("legacy engine"), EngineChoice::Edge);

    store.set_engine(EngineChoice::Local).expect("set engine");
    assert_eq!(store.engine().expect("stored"), EngineChoice::Local);
    drop(store);

    let connection = rusqlite::Connection::open(&path).expect("raw verify");
    assert_eq!(read_version(&connection), SCHEMA_VERSION);
    let render_engine: Option<String> = connection
        .query_row(
            "SELECT render_engine FROM chapters WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .expect("render engine");
    assert_eq!(render_engine, None, "NULL means legacy Edge");
    assert_render_profile_columns(&connection);
}

fn read_version(connection: &rusqlite::Connection) -> u32 {
    let version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("version");
    u32::try_from(version).expect("non-negative version")
}

fn table_columns(connection: &rusqlite::Connection, table: &str) -> Vec<String> {
    connection
        .prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")
        .expect("prepare")
        .query_map([table], |row| row.get(0))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("columns")
}

fn assert_render_profile_columns(connection: &rusqlite::Connection) {
    for (table, column) in RENDER_PROFILE_COLUMNS {
        let columns = table_columns(connection, table);
        assert!(
            columns.iter().any(|name| name == column),
            "missing column {table}.{column}"
        );
    }
}

const V1_SCHEMA: &str = r#"
CREATE TABLE books (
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
CREATE TABLE chapters (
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
CREATE TABLE fragments (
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
CREATE INDEX idx_fragments_chapter_state ON fragments(chapter_id, state);
PRAGMA user_version = 1;
"#;

const V2_SCHEMA: &str = r#"
CREATE TABLE books (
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
CREATE TABLE chapters (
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
CREATE TABLE fragments (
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
CREATE TABLE playback_positions (
    chapter_id INTEGER PRIMARY KEY REFERENCES chapters(id) ON DELETE CASCADE,
    fragment_index INTEGER NOT NULL,
    offset_ms INTEGER NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
PRAGMA user_version = 2;
"#;

const V3_SCHEMA: &str = r#"
CREATE TABLE books (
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
CREATE TABLE chapters (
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
CREATE TABLE fragments (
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
CREATE INDEX idx_fragments_chapter_state ON fragments(chapter_id, state);
CREATE TABLE playback_positions (
    chapter_id INTEGER PRIMARY KEY REFERENCES chapters(id) ON DELETE CASCADE,
    position_ms INTEGER NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
PRAGMA user_version = 3;
"#;

fn write_v2_fixture(path: &std::path::Path) {
    let connection = rusqlite::Connection::open(path).expect("raw open");
    connection.execute_batch(V2_SCHEMA).expect("v2 schema");
    connection
        .execute_batch(
            "INSERT INTO books (id, path, format, authors)
                 VALUES (1, '/tmp/v2.epub', 'epub', '[]');
             INSERT INTO chapters
                 (id, book_id, chapter_index, parser_id, title, level, text)
                 VALUES (1, 1, 1, 'epub:known', 'Conocido', 1, 'texto'),
                    (2, 1, 2, 'epub:unknown', 'Desconocido', 1, 'texto');
             INSERT INTO fragments
                 (chapter_id, fragment_index, text, state, duration_ms)
                 VALUES (1, 0, 'a', 'validated', 500),
                    (1, 1, 'b', 'validated', 700),
                    (1, 2, 'c', 'validated', 900),
                    (2, 0, 'a', 'validated', NULL),
                    (2, 1, 'b', 'validated', 700);
             INSERT INTO playback_positions (chapter_id, fragment_index, offset_ms)
                 VALUES (1, 2, 300),
                    (2, 1, 250);",
        )
        .expect("v2 rows");
}

fn write_v3_fixture(path: &std::path::Path) {
    let connection = rusqlite::Connection::open(path).expect("raw open");
    connection.execute_batch(V3_SCHEMA).expect("v3 schema");
    connection
        .execute_batch(
            "INSERT INTO books (id, path, format, authors)
                 VALUES (1, '/tmp/v3.epub', 'epub', '[]');
             INSERT INTO chapters
                 (id, book_id, chapter_index, parser_id, title, level, text)
                 VALUES (1, 1, 1, 'epub:v3', 'V3', 1, 'texto');
             INSERT INTO fragments
                 (chapter_id, fragment_index, text, state, audio, duration_ms, attempts)
                 VALUES (1, 0, 'texto', 'validated', X'494433', 500, 1);
             INSERT INTO playback_positions (chapter_id, position_ms)
                 VALUES (1, 250);",
        )
        .expect("v3 rows");
}
