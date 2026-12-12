//! Contract tests for the SQLite adapter.

use std::collections::HashSet;

use sonovia_domain::{
    AudiobookStore, BookId, BookRecord, ChapterId, ChapterRecord, DocumentFormat, FragmentId,
    FragmentState, LibraryStore, PlaybackPosition, PlaybackStore, StoreError,
};
use sonovia_persistence::{SqliteStore, SCHEMA_VERSION};

fn book() -> BookRecord {
    BookRecord {
        path: "/tmp/libro.epub".to_owned(),
        format: DocumentFormat::Epub,
        title: Some("Libro".to_owned()),
        authors: vec!["Ana".to_owned(), "Beto".to_owned()],
        language: Some("es".to_owned()),
        publisher: None,
    }
}

fn chapter(text: &str) -> ChapterRecord {
    ChapterRecord {
        index: 1,
        parser_id: "epub:ch1".to_owned(),
        title: "Capítulo 1".to_owned(),
        level: 1,
        text: text.to_owned(),
    }
}

fn seed(store: &SqliteStore) -> (BookId, ChapterId) {
    let book_id = store.upsert_book(&book()).expect("book");
    let chapter_id = store
        .upsert_chapter(book_id, &chapter("uno. dos."))
        .expect("chapter");
    (book_id, chapter_id)
}

fn texts(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

#[test]
fn persists_fragments_across_reopen() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("library.db");

    let (chapter_id, first_id) = {
        let store = SqliteStore::open(&path).expect("open");
        let (_, chapter_id) = seed(&store);
        let fragments = store
            .sync_fragments(chapter_id, &texts(&["uno.", "dos."]))
            .expect("sync");
        assert_eq!(fragments.len(), 2);
        assert!(store.claim_fragment(fragments[0].id, 3).expect("claim"));
        store
            .mark_validated(fragments[0].id, b"audio", Some(500))
            .expect("validate");
        (chapter_id, fragments[0].id)
    };

    let store = SqliteStore::open(&path).expect("reopen");
    let fragments = store.fragments(chapter_id).expect("fragments");
    assert_eq!(fragments.len(), 2);
    assert_eq!(fragments[0].id, first_id);
    assert_eq!(fragments[0].state, FragmentState::Validated);
    assert_eq!(
        store.audio(first_id).expect("audio"),
        Some(b"audio".to_vec())
    );
    assert_eq!(fragments[1].state, FragmentState::Pending);
}

#[test]
fn upsert_book_is_idempotent_and_updates_metadata() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("library.db");
    let store = SqliteStore::open(&path).expect("open");

    let first = store.upsert_book(&book()).expect("first upsert");
    let mut updated = book();
    updated.title = Some("Nuevo título".to_owned());
    updated.publisher = Some("Editorial".to_owned());
    let second = store.upsert_book(&updated).expect("second upsert");
    assert_eq!(first, second);

    let connection = rusqlite::Connection::open(&path).expect("raw connection");
    let (title, authors, publisher): (String, String, String) = connection
        .query_row(
            "SELECT title, authors, publisher FROM books WHERE path = ?1",
            ["/tmp/libro.epub"],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("stored book");
    assert_eq!(title, "Nuevo título");
    assert_eq!(authors, r#"["Ana","Beto"]"#);
    assert_eq!(publisher, "Editorial");
}

#[test]
fn sync_fragments_preserves_validated_work() {
    let store = SqliteStore::open_in_memory().expect("store");
    let (_, chapter_id) = seed(&store);
    let fragments = store
        .sync_fragments(chapter_id, &texts(&["uno.", "dos."]))
        .expect("sync");
    let first = fragments[0].id;
    assert!(store.claim_fragment(first, 3).expect("claim"));
    store
        .mark_validated(first, b"audio", Some(500))
        .expect("validate");

    let again = store
        .sync_fragments(chapter_id, &texts(&["uno.", "dos."]))
        .expect("sync again");
    let validated = again
        .iter()
        .find(|fragment| fragment.id == first)
        .expect("fragment is kept");
    assert_eq!(validated.state, FragmentState::Validated);
    assert_eq!(validated.audio_bytes, Some(5));
    assert_eq!(validated.duration_ms, Some(500));
    assert_eq!(validated.attempts, 1);
}

#[test]
fn changing_chapter_text_invalidates_previous_fragments() {
    let store = SqliteStore::open_in_memory().expect("store");
    let (book_id, chapter_id) = seed(&store);
    let old = store
        .sync_fragments(chapter_id, &texts(&["uno.", "dos."]))
        .expect("sync");
    assert!(store.claim_fragment(old[0].id, 3).expect("claim"));
    store
        .mark_validated(old[0].id, b"audio", Some(500))
        .expect("validate");
    let old_ids: HashSet<i64> = old.iter().map(|fragment| fragment.id.get()).collect();

    let new_chapter = chapter("tres. cuatro.");
    assert_eq!(
        store
            .upsert_chapter(book_id, &new_chapter)
            .expect("update chapter"),
        chapter_id
    );
    let fresh = store
        .sync_fragments(chapter_id, &texts(&["tres.", "cuatro."]))
        .expect("sync new text");

    assert_eq!(fresh.len(), 2);
    assert!(fresh
        .iter()
        .all(|fragment| fragment.state == FragmentState::Pending));
    assert!(fresh
        .iter()
        .all(|fragment| !old_ids.contains(&fragment.id.get())));
}

#[test]
fn sync_fragments_invalidates_text_changes_even_without_chapter_update() {
    let store = SqliteStore::open_in_memory().expect("store");
    let (_, chapter_id) = seed(&store);
    let old = store
        .sync_fragments(chapter_id, &texts(&["uno.", "dos."]))
        .expect("sync");
    assert!(store.claim_fragment(old[0].id, 3).expect("claim"));
    store
        .mark_validated(old[0].id, b"audio", Some(500))
        .expect("validate");

    let fresh = store
        .sync_fragments(chapter_id, &texts(&["tres.", "cuatro."]))
        .expect("sync changed text");

    assert_eq!(fresh.len(), 2);
    assert!(fresh
        .iter()
        .all(|fragment| fragment.state == FragmentState::Pending));
    assert!(fresh
        .iter()
        .all(|fragment| fragment.text != "uno." && fragment.text != "dos."));
}

#[test]
fn claim_respects_state_and_attempt_limit() {
    let store = SqliteStore::open_in_memory().expect("store");
    let (_, chapter_id) = seed(&store);
    let fragment = store
        .sync_fragments(chapter_id, &texts(&["uno."]))
        .expect("sync")
        .remove(0);

    assert!(store.claim_fragment(fragment.id, 1).expect("claim"));
    assert!(!store
        .claim_fragment(fragment.id, 1)
        .expect("already claimed"));
    assert_eq!(store.reset_interrupted(chapter_id).expect("reset"), 1);
    assert!(
        !store
            .claim_fragment(fragment.id, 1)
            .expect("attempt consumed"),
        "one attempt was already spent"
    );
    assert!(store.claim_fragment(fragment.id, 2).expect("retry allowed"));
    assert!(!store.claim_fragment(fragment.id, 2).expect("limit reached"));
}

#[test]
fn failed_fragments_can_be_retried_and_clear_audio() {
    let store = SqliteStore::open_in_memory().expect("store");
    let (_, chapter_id) = seed(&store);
    let fragment = store
        .sync_fragments(chapter_id, &texts(&["uno."]))
        .expect("sync")
        .remove(0);

    assert!(store.claim_fragment(fragment.id, 3).expect("claim"));
    store
        .mark_failed(fragment.id, "E_SYNTH: boom")
        .expect("mark failed");

    let stored = store.fragments(chapter_id).expect("fragments").remove(0);
    assert_eq!(stored.state, FragmentState::Failed);
    assert_eq!(stored.error.as_deref(), Some("E_SYNTH: boom"));
    assert_eq!(stored.audio_bytes, None);
    assert_eq!(store.audio(fragment.id).expect("audio"), None);

    assert!(store.claim_fragment(fragment.id, 2).expect("retry"));
    store
        .mark_validated(fragment.id, b"audio", Some(10))
        .expect("validate");
    assert_eq!(
        store.audio(fragment.id).expect("audio"),
        Some(b"audio".to_vec())
    );
}

#[test]
fn fragments_are_returned_in_order() {
    let store = SqliteStore::open_in_memory().expect("store");
    let (_, chapter_id) = seed(&store);
    store
        .sync_fragments(chapter_id, &texts(&["uno.", "dos.", "tres."]))
        .expect("sync");

    let fragments = store.fragments(chapter_id).expect("fragments");
    let indices: Vec<usize> = fragments.iter().map(|fragment| fragment.index).collect();
    assert_eq!(indices, [0, 1, 2]);
    assert_eq!(fragments[2].text, "tres.");
}

#[test]
fn marking_unknown_fragments_is_not_found() {
    let store = SqliteStore::open_in_memory().expect("store");
    let missing = FragmentId::new(999);

    assert!(matches!(
        store.mark_validated(missing, b"x", None),
        Err(StoreError::NotFound {
            entity: "fragment",
            id: 999
        })
    ));
    assert!(matches!(
        store.mark_failed(missing, "x"),
        Err(StoreError::NotFound { .. })
    ));
    assert!(matches!(
        store.audio(missing),
        Err(StoreError::NotFound { .. })
    ));
}

#[test]
fn reset_interrupted_only_touches_synthesizing_fragments() {
    let store = SqliteStore::open_in_memory().expect("store");
    let (_, chapter_id) = seed(&store);
    let fragments = store
        .sync_fragments(chapter_id, &texts(&["uno.", "dos."]))
        .expect("sync");
    assert!(store.claim_fragment(fragments[0].id, 3).expect("claim"));

    assert_eq!(store.reset_interrupted(chapter_id).expect("reset"), 1);
    let stored = store.fragments(chapter_id).expect("fragments");
    assert_eq!(stored[0].state, FragmentState::Pending);
    assert_eq!(stored[1].state, FragmentState::Pending);
}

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
        .execute_batch("PRAGMA user_version = 4;")
        .expect("bump version");
    drop(connection);

    let error = match SqliteStore::open(&path) {
        Ok(_) => panic!("a newer schema must be rejected"),
        Err(error) => error,
    };
    assert!(matches!(
        error,
        StoreError::IncompatibleSchema {
            found: 4,
            expected: SCHEMA_VERSION
        }
    ));
}

#[test]
fn persists_playback_positions_across_reopen() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("library.db");
    let position = PlaybackPosition { position_ms: 1_250 };

    let chapter_id = {
        let store = SqliteStore::open(&path).expect("open");
        let (_, chapter_id) = seed(&store);
        assert_eq!(store.position(chapter_id).expect("empty"), None);
        store
            .save_position(chapter_id, &position)
            .expect("save position");
        chapter_id
    };

    let store = SqliteStore::open(&path).expect("reopen");
    assert_eq!(store.position(chapter_id).expect("stored"), Some(position));
    store.clear_position(chapter_id).expect("clear");
    assert_eq!(store.position(chapter_id).expect("cleared"), None);
}

#[test]
fn rejects_a_position_for_an_unknown_chapter() {
    let store = SqliteStore::open_in_memory().expect("store");
    let error = store
        .save_position(ChapterId::new(404), &PlaybackPosition { position_ms: 0 })
        .expect_err("unknown chapter");
    assert!(matches!(
        error,
        StoreError::NotFound {
            entity: "chapter",
            id: 404
        }
    ));
}

#[test]
fn lists_books_and_chapters_without_loading_text() {
    let store = SqliteStore::open_in_memory().expect("store");
    let (book_id, chapter_id) = seed(&store);

    assert_eq!(
        store.book_id("/tmp/libro.epub").expect("book lookup"),
        Some(book_id)
    );
    assert_eq!(store.book_id("/tmp/other.epub").expect("miss"), None);
    let stored = store.book(book_id).expect("book");
    assert_eq!(stored.title.as_deref(), Some("Libro"));
    assert_eq!(stored.authors, ["Ana", "Beto"]);
    let books = store.books().expect("book list");
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].path, "/tmp/libro.epub");

    let chapters = store.chapters(book_id).expect("chapters");
    assert_eq!(chapters.len(), 1);
    assert_eq!(chapters[0].id, chapter_id);
    assert_eq!(chapters[0].title, "Capítulo 1");
    assert_eq!(
        store.chapter(book_id, 1).expect("one").expect("present").id,
        chapter_id
    );
    assert!(store.chapter(book_id, 2).expect("missing").is_none());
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

    let connection = rusqlite::Connection::open(&path).expect("raw verify");
    let version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("version");
    assert_eq!(version, i64::from(SCHEMA_VERSION));
}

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

    let connection = rusqlite::Connection::open(&path).expect("raw verify");
    let version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .expect("version");
    assert_eq!(version, i64::from(SCHEMA_VERSION));
    let columns: Vec<String> = connection
        .prepare("SELECT name FROM pragma_table_info('playback_positions')")
        .expect("prepare")
        .query_map([], |row| row.get(0))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("columns");
    assert_eq!(columns, ["chapter_id", "position_ms", "updated_at"]);
}
