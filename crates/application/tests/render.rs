//! End-to-end tests for resumable chapter rendering.

use std::sync::Arc;
use std::time::Duration;

use sonovia_application::{
    render_chapter, render_document_chapter, DocumentRenderJob, RenderConfig, RenderError,
    SpeechSynthesizer, SynthesisConfig,
};
use sonovia_domain::{
    AudiobookStore, BookId, BookRecord, ChapterId, ChapterRecord, DocumentFormat, FragmentState,
    LibraryStore, TtsError,
};
use sonovia_persistence::SqliteStore;
use sonovia_test_support::{write_epub, EpubChapter, EpubSpec, EpubTocEntry, FakeTtsEngine};

fn book() -> BookRecord {
    BookRecord {
        path: "/tmp/render.epub".to_owned(),
        format: DocumentFormat::Epub,
        title: Some("Render".to_owned()),
        authors: vec!["Ana".to_owned()],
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

fn seed(store: &SqliteStore, text: &str) -> (BookId, ChapterId) {
    let book_id = store.upsert_book(&book()).expect("book");
    let chapter_id = store
        .upsert_chapter(book_id, &chapter(text))
        .expect("chapter");
    (book_id, chapter_id)
}

fn synthesizer(engine: Arc<FakeTtsEngine>) -> Arc<SpeechSynthesizer> {
    Arc::new(
        SpeechSynthesizer::new(engine, SynthesisConfig::default())
            .expect("default configuration is valid"),
    )
}

fn small_config() -> RenderConfig {
    RenderConfig {
        concurrency: 2,
        max_segment_chars: 6,
        max_attempts: 3,
    }
}

#[tokio::test]
async fn renders_every_fragment_and_persists_audio() {
    let store = Arc::new(SqliteStore::open_in_memory().expect("store"));
    let (_, chapter_id) = seed(&store, "Uno. Dos. Tres.");
    let engine = Arc::new(FakeTtsEngine::new());

    let report = render_chapter(
        store.clone(),
        synthesizer(engine.clone()),
        chapter_id,
        "Uno. Dos. Tres.",
        &small_config(),
    )
    .await
    .expect("render");

    assert_eq!(report.fragments, 3);
    assert_eq!(report.already_validated, 0);
    assert_eq!(report.newly_validated, 3);
    assert_eq!(report.failed, 0);
    assert_eq!(engine.calls().len(), 3);

    let fragments = store.fragments(chapter_id).expect("fragments");
    assert!(fragments
        .iter()
        .all(|fragment| fragment.state == FragmentState::Validated));
    assert!(fragments
        .iter()
        .all(|fragment| fragment.audio_bytes == Some(3)));
    assert!(fragments
        .iter()
        .all(|fragment| fragment.duration_ms == Some(500)));
}

#[tokio::test]
async fn resumes_without_synthesizing_validated_fragments_again() {
    let store = Arc::new(SqliteStore::open_in_memory().expect("store"));
    let (_, chapter_id) = seed(&store, "Uno. Dos. Tres.");
    let first_engine = Arc::new(FakeTtsEngine::new());
    render_chapter(
        store.clone(),
        synthesizer(first_engine.clone()),
        chapter_id,
        "Uno. Dos. Tres.",
        &small_config(),
    )
    .await
    .expect("first render");
    assert_eq!(first_engine.calls().len(), 3);

    let second_engine = Arc::new(FakeTtsEngine::new());
    let report = render_chapter(
        store.clone(),
        synthesizer(second_engine.clone()),
        chapter_id,
        "Uno. Dos. Tres.",
        &small_config(),
    )
    .await
    .expect("resume");

    assert_eq!(report.fragments, 3);
    assert_eq!(report.already_validated, 3);
    assert_eq!(report.newly_validated, 0);
    assert_eq!(report.failed, 0);
    assert!(
        second_engine.calls().is_empty(),
        "validated fragments must not reach the engine"
    );
}

#[tokio::test]
async fn records_failures_without_aborting_other_fragments() {
    let store = Arc::new(SqliteStore::open_in_memory().expect("store"));
    let (_, chapter_id) = seed(&store, "Uno. Dos. Tres.");
    let engine = Arc::new(FakeTtsEngine::failing());

    let report = render_chapter(
        store.clone(),
        synthesizer(engine.clone()),
        chapter_id,
        "Uno. Dos. Tres.",
        &small_config(),
    )
    .await
    .expect("render");

    assert_eq!(report.fragments, 3);
    assert_eq!(report.newly_validated, 0);
    assert_eq!(report.failed, 3);
    let fragments = store.fragments(chapter_id).expect("fragments");
    assert!(fragments
        .iter()
        .all(|fragment| fragment.state == FragmentState::Failed));
    assert!(fragments.iter().all(|fragment| fragment
        .error
        .as_deref()
        .is_some_and(|error| error.contains("E_SYNTH"))));
}

#[tokio::test]
async fn changing_the_text_without_reupserting_invalidates_stale_fragments() {
    let store = Arc::new(SqliteStore::open_in_memory().expect("store"));
    let (_, chapter_id) = seed(&store, "Uno. Dos.");
    render_chapter(
        store.clone(),
        synthesizer(Arc::new(FakeTtsEngine::new())),
        chapter_id,
        "Uno. Dos.",
        &small_config(),
    )
    .await
    .expect("first render");

    let engine = Arc::new(FakeTtsEngine::new());
    let report = render_chapter(
        store.clone(),
        synthesizer(engine.clone()),
        chapter_id,
        "Tres. Seis.",
        &small_config(),
    )
    .await
    .expect("second render");

    assert_eq!(report.newly_validated, 2);
    assert_eq!(report.already_validated, 0);
    assert_eq!(engine.calls().len(), 2);
    let fragments = store.fragments(chapter_id).expect("fragments");
    assert_eq!(fragments.len(), 2);
    assert_eq!(fragments[0].text, "Tres.");
    assert_eq!(fragments[1].text, "Seis.");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn honors_the_concurrency_limit() {
    let store = Arc::new(SqliteStore::open_in_memory().expect("store"));
    let (_, chapter_id) = seed(&store, "Uno. Dos. Tres. Seis. Ocho. Once.");
    let engine = Arc::new(FakeTtsEngine::new().with_delay(Duration::from_millis(20)));

    let report = render_chapter(
        store,
        synthesizer(engine.clone()),
        chapter_id,
        "Uno. Dos. Tres. Seis. Ocho. Once.",
        &RenderConfig {
            concurrency: 2,
            max_segment_chars: 5,
            max_attempts: 3,
        },
    )
    .await
    .expect("render");

    assert_eq!(report.fragments, 6);
    assert_eq!(report.newly_validated, 6);
    assert_eq!(report.failed, 0);
    assert_eq!(engine.max_in_flight(), 2);
}

#[tokio::test]
async fn rejects_a_blank_chapter() {
    let store = Arc::new(SqliteStore::open_in_memory().expect("store"));
    let (_, chapter_id) = seed(&store, "   ");

    let error = render_chapter(
        store,
        synthesizer(Arc::new(FakeTtsEngine::new())),
        chapter_id,
        "   ",
        &small_config(),
    )
    .await
    .expect_err("blank chapter");

    assert!(matches!(error, RenderError::EmptyChapter));
}

#[tokio::test]
async fn rejects_invalid_render_configuration() {
    let store = Arc::new(SqliteStore::open_in_memory().expect("store"));
    let (_, chapter_id) = seed(&store, "Uno.");
    let error = render_chapter(
        store,
        synthesizer(Arc::new(FakeTtsEngine::new())),
        chapter_id,
        "Uno.",
        &RenderConfig {
            concurrency: 0,
            ..RenderConfig::default()
        },
    )
    .await
    .expect_err("invalid concurrency");

    assert!(matches!(
        error,
        RenderError::Tts(TtsError::InvalidConfig {
            field: "concurrency",
            ..
        })
    ));
}

#[tokio::test]
async fn renders_a_chapter_straight_from_a_document() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("libro.epub");
    let spec = EpubSpec {
        chapters: vec![EpubChapter::new(
            "c1",
            "ch1.xhtml",
            "Capítulo 1",
            "<h1>Capítulo 1</h1><p>Uno. Dos. Tres.</p>",
        )],
        toc: vec![EpubTocEntry::chapter("Capítulo 1", "ch1.xhtml")],
        ..EpubSpec::default()
    };
    write_epub(&path, &spec).expect("write EPUB fixture");
    let source = sonovia_application::paths::canonicalize(&path).expect("canonical path");

    let store = Arc::new(SqliteStore::open_in_memory().expect("store"));
    let engine = Arc::new(FakeTtsEngine::new());
    let outcome = render_document_chapter(DocumentRenderJob {
        store: store.clone(),
        synthesizer: synthesizer(engine.clone()),
        path: &path,
        chapter: 1,
        config: &small_config(),
    })
    .await
    .expect("document render");

    assert_eq!(outcome.chapter.title, "Capítulo 1");
    assert_eq!(outcome.report.newly_validated, outcome.report.fragments);
    assert_eq!(engine.calls().len(), outcome.report.fragments);
    assert!(outcome.report.fragments >= 3);
    let book_id = store
        .book_id(&source.to_string_lossy())
        .expect("book lookup")
        .expect("book stored");
    assert_eq!(store.chapters(book_id).expect("chapters").len(), 1);
}

#[tokio::test]
async fn reports_a_missing_document_chapter() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("libro.epub");
    write_epub(
        &path,
        &EpubSpec {
            chapters: vec![EpubChapter::new("c1", "ch1.xhtml", "Uno", "<p>Uno.</p>")],
            toc: vec![EpubTocEntry::chapter("Uno", "ch1.xhtml")],
            ..EpubSpec::default()
        },
    )
    .expect("write EPUB fixture");

    let store = Arc::new(SqliteStore::open_in_memory().expect("store"));
    let error = render_document_chapter(DocumentRenderJob {
        store,
        synthesizer: synthesizer(Arc::new(FakeTtsEngine::new())),
        path: &path,
        chapter: 9,
        config: &small_config(),
    })
    .await
    .expect_err("missing chapter");

    assert!(matches!(error, RenderError::Document(_)));
    assert_eq!(error.code(), "E_DOC_CHAPTER");
}
