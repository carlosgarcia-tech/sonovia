//! End-to-end tests for resumable chapter rendering.

use std::sync::Arc;
use std::time::Duration;

use sonovia_application::{
    render_chapter, render_chapter_mode, render_document_chapter, DocumentRenderJob, RenderConfig,
    RenderError, RenderMode, SpeechSynthesizer, SynthesisConfig,
};
use sonovia_domain::{
    AudiobookStore, BookId, BookRecord, ChapterId, ChapterRecord, DocumentFormat, EngineChoice,
    FragmentState, LibraryStore, PlaybackPosition, PlaybackStore, RenderProfile, TtsError, VoiceId,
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
        mode: RenderMode::Current,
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
        mode: RenderMode::Current,
    })
    .await
    .expect_err("missing chapter");

    assert!(matches!(error, RenderError::Document(_)));
    assert_eq!(error.code(), "E_DOC_CHAPTER");
}

fn offline_synthesizer(engine: Arc<FakeTtsEngine>) -> Arc<SpeechSynthesizer> {
    Arc::new(
        SpeechSynthesizer::new(engine, SynthesisConfig::offline())
            .expect("the offline preset is valid"),
    )
}

#[tokio::test]
async fn binds_the_chapter_to_the_engine_and_voices_that_render_it() {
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
    .expect("render");

    assert_eq!(
        store.chapter_profile(chapter_id).expect("profile"),
        Some(RenderProfile::new(
            EngineChoice::Edge,
            VoiceId::spanish_default(),
            VoiceId::english_default()
        ))
    );
    let fragments = store.fragments(chapter_id).expect("fragments");
    assert!(fragments
        .iter()
        .all(|fragment| fragment.engine == Some(EngineChoice::Edge)
            && fragment.voice == Some(VoiceId::spanish_default())));
}

#[tokio::test]
async fn refuses_to_finish_a_chapter_with_another_engine() {
    let store = Arc::new(SqliteStore::open_in_memory().expect("store"));
    let (_, chapter_id) = seed(&store, "Uno. Dos.");

    let failed = render_chapter(
        store.clone(),
        synthesizer(Arc::new(FakeTtsEngine::failing())),
        chapter_id,
        "Uno. Dos.",
        &small_config(),
    )
    .await
    .expect("the render completes with every fragment failed");
    assert_eq!(failed.failed, 2);

    let local = Arc::new(FakeTtsEngine::new());
    let error = render_chapter(
        store.clone(),
        offline_synthesizer(local.clone()),
        chapter_id,
        "Uno. Dos.",
        &small_config(),
    )
    .await
    .expect_err("the chapter belongs to Edge");

    assert!(matches!(
        error,
        RenderError::ProfileMismatch {
            field: "engine",
            ..
        }
    ));
    assert_eq!(error.code(), "E_RENDER_PROFILE");
    assert!(
        local.calls().is_empty(),
        "the engine must not run before the mismatch is reported"
    );
}

#[tokio::test]
async fn refuses_to_finish_a_chapter_with_another_voice() {
    let store = Arc::new(SqliteStore::open_in_memory().expect("store"));
    let (_, chapter_id) = seed(&store, "Uno. Dos.");

    render_chapter(
        store.clone(),
        synthesizer(Arc::new(FakeTtsEngine::failing())),
        chapter_id,
        "Uno. Dos.",
        &small_config(),
    )
    .await
    .expect("the render completes with every fragment failed");

    let other_voice = VoiceId::new("es-MX-JorgeNeural").expect("valid voice");
    let synthesizer = Arc::new(
        SpeechSynthesizer::new(
            Arc::new(FakeTtsEngine::new()),
            SynthesisConfig {
                spanish_voice: other_voice,
                ..SynthesisConfig::default()
            },
        )
        .expect("configuration"),
    );
    let error = render_chapter(
        store.clone(),
        synthesizer,
        chapter_id,
        "Uno. Dos.",
        &small_config(),
    )
    .await
    .expect_err("the chapter belongs to the default voice");

    match error {
        RenderError::ProfileMismatch {
            field,
            stored,
            requested,
        } => {
            assert_eq!(field, "spanish_voice");
            assert_eq!(stored, VoiceId::spanish_default().as_str());
            assert_eq!(requested, "es-MX-JorgeNeural");
        }
        other => panic!("unexpected error: {other}"),
    }
}

#[tokio::test]
async fn a_finished_chapter_keeps_its_audio_when_another_engine_is_requested() {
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
    .expect("render");
    let before = store.fragments(chapter_id).expect("fragments");

    let local = Arc::new(FakeTtsEngine::new());
    let report = render_chapter(
        store.clone(),
        offline_synthesizer(local.clone()),
        chapter_id,
        "Uno. Dos.",
        &small_config(),
    )
    .await
    .expect("nothing is left to generate");

    assert_eq!(report.already_validated, 2);
    assert_eq!(report.newly_validated, 0);
    assert!(local.calls().is_empty());
    assert_eq!(
        store.fragments(chapter_id).expect("fragments"),
        before,
        "the stored audio must not be rewritten"
    );
    for fragment in before {
        assert_eq!(
            store.audio(fragment.id).expect("audio"),
            Some(vec![1, 2, 3])
        );
    }
}

#[tokio::test]
async fn finishing_uses_the_engine_the_chapter_started_with() {
    let store = Arc::new(SqliteStore::open_in_memory().expect("store"));
    let (_, chapter_id) = seed(&store, "Uno. Dos.");

    let failed = render_chapter(
        store.clone(),
        synthesizer(Arc::new(FakeTtsEngine::failing())),
        chapter_id,
        "Uno. Dos.",
        &small_config(),
    )
    .await
    .expect("the run completes with every fragment failed");
    assert_eq!(failed.failed, 2);

    let edge = Arc::new(FakeTtsEngine::new());
    let report = render_chapter_mode(
        store.clone(),
        synthesizer(edge.clone()),
        chapter_id,
        "Uno. Dos.",
        &small_config(),
        RenderMode::Finish,
    )
    .await
    .expect("finish with the stored engine");

    assert_eq!(report.already_validated, 0);
    assert_eq!(report.newly_validated, 2);
    assert_eq!(report.failed, 0);
    assert_eq!(edge.calls().len(), 2);
    let profile = store
        .chapter_profile(chapter_id)
        .expect("profile")
        .expect("the chapter is bound");
    assert_eq!(profile.engine, EngineChoice::Edge);
    assert_eq!(profile.spanish_voice, Some(VoiceId::spanish_default()));
}

#[tokio::test]
async fn restarting_replaces_the_chapter_audio_and_profile() {
    let store = Arc::new(SqliteStore::open_in_memory().expect("store"));
    let (_, chapter_id) = seed(&store, "Uno. Dos.");

    render_chapter(
        store.clone(),
        synthesizer(Arc::new(FakeTtsEngine::failing())),
        chapter_id,
        "Uno. Dos.",
        &small_config(),
    )
    .await
    .expect("the first run fails every fragment");
    store
        .save_position(chapter_id, &PlaybackPosition { position_ms: 900 })
        .expect("save mark");
    let before = store.fragments(chapter_id).expect("fragments");

    let local = Arc::new(FakeTtsEngine::new());
    let report = render_chapter_mode(
        store.clone(),
        offline_synthesizer(local.clone()),
        chapter_id,
        "Uno. Dos.",
        &small_config(),
        RenderMode::Restart,
    )
    .await
    .expect("restart with the current engine");

    assert_eq!(report.already_validated, 0, "nothing is reused");
    assert_eq!(report.newly_validated, 2);
    assert_eq!(local.calls().len(), 2, "the old audio is gone");
    let after = store.fragments(chapter_id).expect("fragments");
    assert_eq!(after.len(), 2);
    assert_ne!(before[0].id, after[0].id, "the rows are recreated");
    for fragment in &after {
        assert_eq!(fragment.state, FragmentState::Validated);
        assert_eq!(fragment.engine, Some(EngineChoice::Local));
    }
    let profile = store
        .chapter_profile(chapter_id)
        .expect("profile")
        .expect("the chapter is bound");
    assert_eq!(profile.engine, EngineChoice::Local);
    assert_eq!(
        store.position(chapter_id).expect("position"),
        None,
        "the playback mark belongs to audio that no longer exists"
    );
}

#[tokio::test]
async fn restarting_one_chapter_leaves_another_chapter_alone() {
    let store = Arc::new(SqliteStore::open_in_memory().expect("store"));
    let (book_id, first) = seed(&store, "Uno.");
    let second = store
        .upsert_chapter(
            book_id,
            &ChapterRecord {
                index: 2,
                parser_id: "epub:ch2".to_owned(),
                title: "Capítulo 2".to_owned(),
                level: 1,
                text: "Dos.".to_owned(),
            },
        )
        .expect("second chapter");
    for (chapter, text) in [(first, "Uno."), (second, "Dos.")] {
        render_chapter(
            store.clone(),
            synthesizer(Arc::new(FakeTtsEngine::new())),
            chapter,
            text,
            &small_config(),
        )
        .await
        .expect("render");
    }
    let second_profile = store.chapter_profile(second).expect("profile");
    let second_fragments = store.fragments(second).expect("fragments");

    render_chapter_mode(
        store.clone(),
        offline_synthesizer(Arc::new(FakeTtsEngine::new())),
        first,
        "Uno.",
        &small_config(),
        RenderMode::Restart,
    )
    .await
    .expect("restart the first chapter");

    assert_eq!(
        store
            .chapter_profile(first)
            .expect("profile")
            .expect("bound")
            .engine,
        EngineChoice::Local
    );
    assert_eq!(
        store.chapter_profile(second).expect("profile"),
        second_profile,
        "another chapter keeps its engine"
    );
    assert_eq!(
        store.fragments(second).expect("fragments"),
        second_fragments,
        "another chapter keeps its audio and rows"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_offline_engine_never_runs_two_fragments_at_once() {
    let store = Arc::new(SqliteStore::open_in_memory().expect("store"));
    let (_, chapter_id) = seed(&store, "Uno. Dos. Tres. Seis.");
    let engine = Arc::new(FakeTtsEngine::new().with_delay(Duration::from_millis(20)));

    let report = render_chapter(
        store,
        offline_synthesizer(engine.clone()),
        chapter_id,
        "Uno. Dos. Tres. Seis.",
        &RenderConfig {
            concurrency: 4,
            max_segment_chars: 6,
            max_attempts: 3,
        },
    )
    .await
    .expect("render");

    assert_eq!(report.newly_validated, 4);
    assert_eq!(
        engine.max_in_flight(),
        1,
        "the offline engine holds one model and reads one fragment at a time"
    );
}

#[tokio::test]
async fn renders_each_language_in_one_block() {
    let store = Arc::new(SqliteStore::open_in_memory().expect("store"));
    let text = "Hola mundo. This is one sentence in English. Adiós mundo.";
    let (_, chapter_id) = seed(&store, text);
    let engine = Arc::new(FakeTtsEngine::new());

    let report = render_chapter(
        store,
        offline_synthesizer(engine.clone()),
        chapter_id,
        text,
        &RenderConfig {
            concurrency: 1,
            max_segment_chars: 33,
            max_attempts: 3,
        },
    )
    .await
    .expect("render");

    assert_eq!(report.newly_validated, 3);
    let voices: Vec<String> = engine.calls().into_iter().map(|call| call.voice).collect();
    assert_eq!(
        voices,
        [
            VoiceId::spanish_local().as_str().to_owned(),
            VoiceId::spanish_local().as_str().to_owned(),
            VoiceId::english_local().as_str().to_owned(),
        ],
        "Spanish fragments run first so the English model loads once"
    );
}
