//! Contract tests for the SQLite adapter.

use std::collections::HashSet;

use sonovia_domain::{
    AudiobookStore, BookId, BookRecord, ChapterId, ChapterRecord, DocumentFormat, FragmentId,
    FragmentState, StoreError,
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
        .execute_batch("PRAGMA user_version = 2;")
        .expect("bump version");
    drop(connection);

    let error = match SqliteStore::open(&path) {
        Ok(_) => panic!("a newer schema must be rejected"),
        Err(error) => error,
    };
    assert!(matches!(
        error,
        StoreError::IncompatibleSchema {
            found: 2,
            expected: SCHEMA_VERSION
        }
    ));
}
