//! End-to-end tests for chapter assembly and the manifest.

use sonovia_application::{
    assemble_book, manifest_path, AssemblyError, AssemblyJob, DEFAULT_TOLERANCE_MS,
};
use sonovia_domain::{
    AudiobookStore, BookId, BookRecord, ChapterId, ChapterRecord, DocumentFormat, LibraryStore,
    PlaybackPosition, PlaybackStore,
};
use sonovia_persistence::SqliteStore;
use sonovia_test_support::{edge_stamp, FakeAudioAssembler};
use tempfile::TempDir;

fn book() -> BookRecord {
    BookRecord {
        path: "/tmp/assembly.epub".to_owned(),
        format: DocumentFormat::Epub,
        title: Some("Ensamblado".to_owned()),
        authors: vec!["Ana".to_owned()],
        language: Some("es".to_owned()),
        publisher: None,
    }
}

fn chapter(index: usize, text: &str) -> ChapterRecord {
    ChapterRecord {
        index,
        parser_id: format!("epub:ch{index}"),
        title: format!("Capítulo {index}"),
        level: 1,
        text: text.to_owned(),
    }
}

fn seed_book(store: &SqliteStore) -> BookId {
    store.upsert_book(&book()).expect("book")
}

fn validate(store: &SqliteStore, chapter_id: ChapterId, texts: &[&str], durations: &[u64]) {
    let texts: Vec<String> = texts.iter().map(|text| (*text).to_owned()).collect();
    let fragments = store.sync_fragments(chapter_id, &texts).expect("sync");
    for (fragment, duration) in fragments.iter().zip(durations) {
        assert!(store.claim_fragment(fragment.id, 1).expect("claim"));
        store
            .mark_validated(fragment.id, &[1, 2, 3], Some(*duration), &edge_stamp())
            .expect("validate");
    }
}

fn create_chapter(store: &SqliteStore, book: BookId, index: usize, text: &str) -> ChapterId {
    store
        .upsert_chapter(book, &chapter(index, text))
        .expect("chapter")
}

fn job<'a>(
    store: &'a SqliteStore,
    assembler: &'a FakeAudioAssembler,
    output: &'a TempDir,
    tolerance_ms: u64,
) -> AssemblyJob<'a> {
    AssemblyJob {
        library: store,
        store,
        assembler,
        book_path: "/tmp/assembly.epub",
        output_dir: output.path(),
        tolerance_ms,
    }
}

#[tokio::test]
async fn assembles_validated_chapters_and_writes_a_manifest() {
    let store = SqliteStore::open_in_memory().expect("store");
    let book_id = seed_book(&store);
    let first = create_chapter(&store, book_id, 1, "Uno. Dos.");
    validate(&store, first, &["Uno.", "Dos."], &[500, 700]);
    let assembler = FakeAudioAssembler::new(1_200, 64);
    let output = TempDir::new().expect("output");

    let manifest = assemble_book(job(&store, &assembler, &output, DEFAULT_TOLERANCE_MS))
        .await
        .expect("assemble");

    assert_eq!(manifest.chapters.len(), 1);
    assert!(manifest.skipped.is_empty());
    let chapter = &manifest.chapters[0];
    assert_eq!(chapter.index, 1);
    assert_eq!(chapter.id, "epub:ch1");
    assert_eq!(chapter.file, "chapter-0001.mp3");
    assert_eq!(chapter.fragments, 2);
    assert_eq!(chapter.expected_ms, Some(1_200));
    assert_eq!(chapter.measured_ms, 1_200);
    assert_eq!(chapter.delta_ms, Some(0));
    assert_eq!(chapter.within_tolerance, Some(true));
    assert_eq!(chapter.bytes, 64);
    assert!(output.path().join("chapter-0001.mp3").is_file());
    assert!(manifest_path(output.path()).is_file());
    assert_eq!(assembler.calls().len(), 1);
    assert_eq!(assembler.calls()[0].fragments, 2);

    let stored: serde_json::Value = serde_json::from_slice(
        &std::fs::read(manifest_path(output.path())).expect("manifest file"),
    )
    .expect("valid json");
    assert_eq!(stored["schema_version"], 1);
    assert_eq!(stored["book"]["title"], "Ensamblado");
    assert_eq!(stored["chapters"][0]["file"], "chapter-0001.mp3");
}

#[tokio::test]
async fn skips_chapters_that_are_not_fully_validated() {
    let store = SqliteStore::open_in_memory().expect("store");
    let book_id = seed_book(&store);
    let ready = create_chapter(&store, book_id, 1, "Uno.");
    validate(&store, ready, &["Uno."], &[500]);
    let pending = create_chapter(&store, book_id, 2, "Dos.");
    store
        .sync_fragments(pending, &["Dos.".to_owned()])
        .expect("sync");
    create_chapter(&store, book_id, 3, "Tres.");
    let assembler = FakeAudioAssembler::new(500, 8);
    let output = TempDir::new().expect("output");

    let manifest = assemble_book(job(&store, &assembler, &output, DEFAULT_TOLERANCE_MS))
        .await
        .expect("assemble");

    assert_eq!(manifest.chapters.len(), 1);
    assert_eq!(manifest.chapters[0].index, 1);
    assert_eq!(manifest.skipped.len(), 2);
    assert!(manifest
        .skipped
        .iter()
        .any(|chapter| chapter.index == 2 && chapter.reason.contains("not validated")));
    assert!(manifest
        .skipped
        .iter()
        .any(|chapter| chapter.index == 3 && chapter.reason.contains("no rendered fragments")));
    assert_eq!(assembler.calls().len(), 1);
}

#[tokio::test]
async fn marks_a_duration_outside_the_tolerance() {
    let store = SqliteStore::open_in_memory().expect("store");
    let book_id = seed_book(&store);
    let chapter_id = create_chapter(&store, book_id, 1, "Uno.");
    validate(&store, chapter_id, &["Uno."], &[1_000]);
    let assembler = FakeAudioAssembler::new(3_000, 8);
    let output = TempDir::new().expect("output");

    let manifest = assemble_book(job(&store, &assembler, &output, 1_000))
        .await
        .expect("assemble");

    let chapter = &manifest.chapters[0];
    assert_eq!(chapter.delta_ms, Some(2_000));
    assert_eq!(chapter.within_tolerance, Some(false));
}

#[tokio::test]
async fn leaves_expected_duration_unknown_when_a_fragment_lacks_it() {
    let store = SqliteStore::open_in_memory().expect("store");
    let book_id = seed_book(&store);
    let chapter_id = create_chapter(&store, book_id, 1, "Uno.");
    let fragments = store
        .sync_fragments(chapter_id, &["Uno.".to_owned()])
        .expect("sync");
    assert!(store.claim_fragment(fragments[0].id, 1).expect("claim"));
    store
        .mark_validated(fragments[0].id, &[1, 2, 3], None, &edge_stamp())
        .expect("validate");
    let assembler = FakeAudioAssembler::new(500, 8);
    let output = TempDir::new().expect("output");

    let manifest = assemble_book(job(&store, &assembler, &output, DEFAULT_TOLERANCE_MS))
        .await
        .expect("assemble");

    let chapter = &manifest.chapters[0];
    assert_eq!(chapter.expected_ms, None);
    assert_eq!(chapter.delta_ms, None);
    assert_eq!(chapter.within_tolerance, None);
}

#[tokio::test]
async fn reports_a_book_that_was_never_rendered() {
    let store = SqliteStore::open_in_memory().expect("store");
    let assembler = FakeAudioAssembler::new(500, 8);
    let output = TempDir::new().expect("output");

    let error = assemble_book(job(&store, &assembler, &output, DEFAULT_TOLERANCE_MS))
        .await
        .expect_err("missing book");
    assert!(matches!(error, AssemblyError::BookNotRendered { .. }));
    assert!(!manifest_path(output.path()).exists());
}

#[tokio::test]
async fn reports_a_book_without_chapters() {
    let store = SqliteStore::open_in_memory().expect("store");
    seed_book(&store);
    let assembler = FakeAudioAssembler::new(500, 8);
    let output = TempDir::new().expect("output");

    let error = assemble_book(job(&store, &assembler, &output, DEFAULT_TOLERANCE_MS))
        .await
        .expect_err("no chapters");
    assert!(matches!(error, AssemblyError::NoChapters { .. }));
}

#[tokio::test]
async fn reports_an_audio_failure() {
    let store = SqliteStore::open_in_memory().expect("store");
    let book_id = seed_book(&store);
    let chapter_id = create_chapter(&store, book_id, 1, "Uno.");
    validate(&store, chapter_id, &["Uno."], &[500]);
    let assembler = FakeAudioAssembler::new(500, 8).failing();
    let output = TempDir::new().expect("output");

    let error = assemble_book(job(&store, &assembler, &output, DEFAULT_TOLERANCE_MS))
        .await
        .expect_err("audio failure");
    assert!(matches!(error, AssemblyError::Audio(_)));
    assert!(!manifest_path(output.path()).exists());
}

#[tokio::test]
async fn stores_and_clears_playback_positions() {
    let store = SqliteStore::open_in_memory().expect("store");
    let book_id = seed_book(&store);
    let chapter_id = create_chapter(&store, book_id, 1, "Uno.");
    let position = PlaybackPosition { position_ms: 2_500 };

    assert_eq!(store.position(chapter_id).expect("empty"), None);
    store
        .save_position(chapter_id, &position)
        .expect("save position");
    assert_eq!(store.position(chapter_id).expect("stored"), Some(position));
    store.clear_position(chapter_id).expect("clear");
    assert_eq!(store.position(chapter_id).expect("cleared"), None);
}

#[tokio::test]
async fn looks_up_books_chapters_and_the_first_chapter() {
    let store = SqliteStore::open_in_memory().expect("store");
    let book_id = seed_book(&store);
    let first = create_chapter(&store, book_id, 1, "Uno.");
    create_chapter(&store, book_id, 2, "Dos.");

    assert_eq!(
        store.book_id("/tmp/assembly.epub").expect("lookup"),
        Some(book_id)
    );
    assert_eq!(store.book_id("/tmp/other.epub").expect("miss"), None);
    assert_eq!(
        store.book(book_id).expect("book").title.as_deref(),
        Some("Ensamblado")
    );
    let chapters = store.chapters(book_id).expect("chapters");
    assert_eq!(chapters.len(), 2);
    assert_eq!(chapters[0].id, first);
    assert_eq!(
        store
            .chapter(book_id, 2)
            .expect("find")
            .expect("present")
            .title,
        "Capítulo 2"
    );
    assert!(store.chapter(book_id, 9).expect("missing").is_none());
}

#[test]
fn manifest_path_points_inside_the_output_directory() {
    let path = manifest_path(std::path::Path::new("/tmp/out"));
    assert_eq!(path, std::path::Path::new("/tmp/out/manifest.json"));
}
