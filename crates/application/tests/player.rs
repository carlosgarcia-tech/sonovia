//! Playlist, resume marks and manifest-safety tests.

use std::path::Path;

use sonovia_application::{
    add_pending_chapters, assemble_book, book_output_dir, book_view, clear_position, library_view,
    read_manifest, save_position, track_path, AssemblyJob, ChapterState, PlayerError,
    DEFAULT_TOLERANCE_MS,
};
use sonovia_domain::{
    AudiobookStore, BookId, BookRecord, ChapterId, ChapterRecord, ChapterSummary, DocumentFormat,
    EngineChoice, PlaybackPosition, PlaybackStore, RenderProfile, VoiceId,
};
use sonovia_persistence::SqliteStore;
use sonovia_test_support::{edge_stamp, FakeAudioAssembler};
use tempfile::TempDir;

fn book() -> BookRecord {
    BookRecord {
        path: "/tmp/player.epub".to_owned(),
        format: DocumentFormat::Epub,
        title: Some("Reproductor".to_owned()),
        authors: vec!["Ana".to_owned()],
        language: Some("es".to_owned()),
        publisher: None,
    }
}

fn chapter(index: usize, title: &str, text: &str) -> ChapterRecord {
    ChapterRecord {
        index,
        parser_id: format!("epub:ch{index}"),
        title: title.to_owned(),
        level: 1,
        text: text.to_owned(),
    }
}

fn seed(store: &SqliteStore) -> (BookId, ChapterId) {
    let book_id = store.upsert_book(&book()).expect("book");
    let chapter_id = store
        .upsert_chapter(book_id, &chapter(1, "Capítulo 1", "Uno. Dos."))
        .expect("chapter");
    let fragments = store
        .sync_fragments(chapter_id, &["Uno.".to_owned(), "Dos.".to_owned()])
        .expect("fragments");
    for fragment in fragments {
        assert!(store.claim_fragment(fragment.id, 1).expect("claim"));
        store
            .mark_validated(fragment.id, b"audio", Some(500), &edge_stamp())
            .expect("validate");
    }
    (book_id, chapter_id)
}

async fn assemble(store: &SqliteStore, output: &Path) -> FakeAudioAssembler {
    let assembler = FakeAudioAssembler::new(1_000, 32);
    assemble_book(AssemblyJob {
        library: store,
        store,
        assembler: &assembler,
        book_path: "/tmp/player.epub",
        output_dir: output,
        tolerance_ms: DEFAULT_TOLERANCE_MS,
    })
    .await
    .expect("assembly");
    assembler
}

#[tokio::test]
async fn builds_tracks_from_the_manifest_and_resume_marks() {
    let store = SqliteStore::open_in_memory().expect("store");
    let (_, chapter_id) = seed(&store);
    let output = TempDir::new().expect("output");
    assemble(&store, output.path()).await;
    store
        .save_position(chapter_id, &PlaybackPosition { position_ms: 750 })
        .expect("position");

    let view = book_view(&store, &store, &store, "/tmp/player.epub", output.path()).expect("view");

    assert_eq!(view.title.as_deref(), Some("Reproductor"));
    assert_eq!(view.chapters.len(), 1);
    let chapter = &view.chapters[0];
    assert_eq!(chapter.state, ChapterState::Ready);
    assert_eq!(chapter.fragments_validated, 2);
    let profile = chapter.profile.as_ref().expect("legacy profile");
    assert_eq!(profile.engine, "edge");
    assert_eq!(profile.voice_es, None, "the legacy voice is unknown");
    let track = chapter.track.as_ref().expect("track");
    assert_eq!(track.duration_ms, 1_000);
    assert_eq!(track.bytes, 32);
    assert_eq!(track.resume_ms, Some(750));
    assert!(track.available);
    assert!(Path::new(&track.file).is_file());
}

#[tokio::test]
async fn reports_state_and_marks_an_available_track_as_missing() {
    let store = SqliteStore::open_in_memory().expect("store");
    let (book_id, _) = seed(&store);
    store
        .upsert_chapter(book_id, &chapter(2, "Capítulo 2", "Tres."))
        .expect("chapter");
    let output = TempDir::new().expect("output");
    assemble(&store, output.path()).await;

    std::fs::remove_file(output.path().join("chapter-0001.mp3")).expect("remove file");
    let view = book_view(&store, &store, &store, "/tmp/player.epub", output.path()).expect("view");

    assert!(!view.chapters[0].track.as_ref().expect("track").available);
    assert_eq!(view.chapters[1].state, ChapterState::Empty);
    assert_eq!(view.chapters[1].fragments_total, 0);
    assert!(view.chapters[1].profile.is_none());
    assert!(view.chapters[1].track.is_none());
}

#[tokio::test]
async fn exposes_the_engine_and_voices_recorded_for_the_chapter() {
    let store = SqliteStore::open_in_memory().expect("store");
    let (_, chapter_id) = seed(&store);
    store
        .set_chapter_profile(
            chapter_id,
            &RenderProfile::new(
                EngineChoice::Local,
                VoiceId::spanish_local(),
                VoiceId::english_local(),
            ),
        )
        .expect("profile");
    let output = TempDir::new().expect("output");

    let view = book_view(&store, &store, &store, "/tmp/player.epub", output.path()).expect("view");

    let profile = view.chapters[0].profile.as_ref().expect("profile");
    assert_eq!(profile.engine, "local");
    assert_eq!(profile.voice_es.as_deref(), Some("es_MX-claude-high"));
    assert_eq!(profile.voice_en.as_deref(), Some("en_US-libritts_r-medium"));
}

#[tokio::test]
async fn persists_and_clears_the_resume_mark() {
    let store = SqliteStore::open_in_memory().expect("store");
    let (_, chapter_id) = seed(&store);

    save_position(&store, &store, "/tmp/player.epub", 1, 1_250).expect("save");
    assert_eq!(
        store.position(chapter_id).expect("read"),
        Some(PlaybackPosition { position_ms: 1_250 })
    );
    clear_position(&store, &store, "/tmp/player.epub", 1).expect("clear");
    assert_eq!(store.position(chapter_id).expect("read"), None);
}

#[tokio::test]
async fn rejects_unknown_books_and_chapters() {
    let store = SqliteStore::open_in_memory().expect("store");
    seed(&store);

    let error = save_position(&store, &store, "/tmp/other.epub", 1, 10).expect_err("missing book");
    assert!(matches!(error, PlayerError::BookNotRendered { .. }));

    let error =
        save_position(&store, &store, "/tmp/player.epub", 9, 10).expect_err("missing chapter");
    assert!(matches!(
        error,
        PlayerError::ChapterNotFound { index: 9, .. }
    ));
}

#[tokio::test]
async fn reports_a_malformed_manifest_instead_of_ignoring_it() {
    let store = SqliteStore::open_in_memory().expect("store");
    seed(&store);
    let output = TempDir::new().expect("output");
    std::fs::write(output.path().join("manifest.json"), b"not json").expect("manifest");

    let error = book_view(&store, &store, &store, "/tmp/player.epub", output.path())
        .expect_err("malformed manifest");
    assert!(matches!(error, PlayerError::Manifest { .. }));
}

#[tokio::test]
async fn rejects_a_manifest_from_another_book() {
    let store = SqliteStore::open_in_memory().expect("store");
    seed(&store);
    let output = TempDir::new().expect("output");
    assemble(&store, output.path()).await;
    rewrite_manifest(output.path(), |json| {
        json["book"]["path"] = serde_json::json!("/tmp/other.epub");
    });

    let error = book_view(&store, &store, &store, "/tmp/player.epub", output.path())
        .expect_err("wrong book");
    assert!(matches!(error, PlayerError::ManifestBook { .. }));
}

#[tokio::test]
async fn rejects_a_traversing_file_name() {
    let store = SqliteStore::open_in_memory().expect("store");
    seed(&store);
    let output = TempDir::new().expect("output");
    assemble(&store, output.path()).await;
    rewrite_manifest(output.path(), |json| {
        json["chapters"][0]["file"] = serde_json::json!("../escape.mp3");
    });

    let error = book_view(&store, &store, &store, "/tmp/player.epub", output.path())
        .expect_err("unsafe file");
    assert!(matches!(error, PlayerError::UnsafeFile { .. }));
}

#[test]
fn derives_a_stable_output_directory_per_book() {
    let root = Path::new("/tmp/sonovia");
    let first = book_output_dir(root, "/libros/Cien años de soledad.epub");
    let second = book_output_dir(root, "/libros/Cien años de soledad.epub");
    let other = book_output_dir(root, "/libros/otro.epub");

    assert_eq!(first, second);
    assert_ne!(first, other);
    let name = first
        .file_name()
        .and_then(|name| name.to_str())
        .expect("name");
    assert!(name.starts_with("cien-a-os-de-soledad-"));
    assert_eq!(name.len(), "cien-a-os-de-soledad-".len() + 16);
    assert_eq!(
        book_output_dir(root, "/libros/???.epub")
            .file_name()
            .and_then(|name| name.to_str())
            .map(|name| name.starts_with("libro-")),
        Some(true)
    );
}

#[tokio::test]
async fn lists_every_rendered_book() {
    let store = SqliteStore::open_in_memory().expect("store");
    seed(&store);
    let output = TempDir::new().expect("output");
    let book_root = output.path().join("libros");
    let book_dir = book_output_dir(&book_root, "/tmp/player.epub");
    std::fs::create_dir_all(&book_dir).expect("book dir");
    assemble(&store, &book_dir).await;

    let books = library_view(&store, &store, &store, &book_root).expect("library");
    assert_eq!(books.len(), 1);
    assert_eq!(books[0].path, "/tmp/player.epub");
    assert!(books[0].chapters[0].track.is_some());
}

#[test]
fn track_path_only_accepts_plain_mp3_names() {
    let root = Path::new("/tmp/audiobook");
    assert_eq!(
        track_path(root, "chapter-0001.mp3").expect("safe"),
        root.join("chapter-0001.mp3")
    );
    for file in [
        "../chapter.mp3",
        "/etc/passwd",
        "sub/chapter.mp3",
        ".hidden.mp3",
        "chapter.mp3.exe",
        "chapter wav.mp3",
        "",
    ] {
        assert!(
            matches!(track_path(root, file), Err(PlayerError::UnsafeFile { .. })),
            "{file:?} must be rejected"
        );
    }
}

#[test]
fn read_manifest_returns_none_when_absent() {
    let output = TempDir::new().expect("output");
    assert!(read_manifest(output.path()).expect("manifest").is_none());
}

fn rewrite_manifest(output: &Path, mutate: impl FnOnce(&mut serde_json::Value)) {
    let path = output.join("manifest.json");
    let mut json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("manifest file")).expect("json");
    mutate(&mut json);
    std::fs::write(&path, serde_json::to_vec(&json).expect("serialize")).expect("write");
}

fn outline(chapters: usize) -> Vec<ChapterSummary> {
    (1..=chapters)
        .map(|index| {
            ChapterSummary::new(
                index,
                format!("epub:ch{index}"),
                format!("Capítulo {index}"),
                1,
            )
        })
        .collect()
}

#[test]
fn keeps_offering_the_chapters_that_were_never_rendered() {
    let store = SqliteStore::open_in_memory().expect("store");
    seed(&store);
    let output = TempDir::new().expect("output");
    let mut view =
        book_view(&store, &store, &store, "/tmp/player.epub", output.path()).expect("view");

    add_pending_chapters(&mut view, &outline(3));

    let rows: Vec<_> = view.chapters.iter().map(|c| (c.index, c.state)).collect();
    assert_eq!(
        rows,
        [
            (1, ChapterState::Ready),
            (2, ChapterState::Empty),
            (3, ChapterState::Empty),
        ]
    );
    let pending = &view.chapters[1];
    assert_eq!(pending.id, "epub:ch2");
    assert_eq!(pending.title, "Capítulo 2");
    assert_eq!(pending.level, 1);
    assert_eq!(pending.fragments_total, 0);
    assert_eq!(pending.fragments_validated, 0);
    assert!(pending.profile.is_none());
    assert!(pending.track.is_none());
}

#[test]
fn leaves_the_view_untouched_when_every_chapter_exists() {
    let store = SqliteStore::open_in_memory().expect("store");
    let (book_id, _) = seed(&store);
    store
        .upsert_chapter(book_id, &chapter(2, "Capítulo 2", "Tres."))
        .expect("chapter");
    let output = TempDir::new().expect("output");
    let mut view =
        book_view(&store, &store, &store, "/tmp/player.epub", output.path()).expect("view");
    let before = view.clone();

    add_pending_chapters(&mut view, &outline(2));

    assert_eq!(view, before);
    assert_eq!(view.chapters.len(), 2);
}

#[test]
fn does_nothing_with_an_empty_outline() {
    let store = SqliteStore::open_in_memory().expect("store");
    seed(&store);
    let output = TempDir::new().expect("output");
    let mut view =
        book_view(&store, &store, &store, "/tmp/player.epub", output.path()).expect("view");
    let before = view.clone();

    add_pending_chapters(&mut view, &[]);

    assert_eq!(view, before);
}
