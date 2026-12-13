//! Offline checks of the real binary contract: exit codes and stream safety.

use std::process::{Command, Stdio};

use sonovia_test_support::{
    mp3_duration_ms, mp3_frames, write_epub, EpubChapter, EpubSpec, EpubTocEntry,
};

fn sonovia() -> Command {
    // `env_clear` keeps the checks deterministic when the developer machine has
    // SONOVIA_* variables exported.
    let mut command = Command::new(env!("CARGO_BIN_EXE_sonovia"));
    command.env_clear();
    command
}

#[test]
fn invalid_profile_exits_with_the_config_code() {
    let output = sonovia()
        .args(["tts", "--profile", "chat"])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E_CONFIG"), "stderr was: {stderr}");
    assert!(
        output.stdout.is_empty(),
        "no audio must be written on error"
    );
}

#[test]
fn empty_stdin_exits_with_the_empty_text_code() {
    let output = sonovia()
        .arg("tts")
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(4));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E_EMPTY_TEXT"), "stderr was: {stderr}");
    assert!(
        output.stdout.is_empty(),
        "no audio must be written on error"
    );
}

#[test]
#[cfg(not(feature = "local"))]
fn the_offline_engine_requires_a_build_that_includes_it() {
    let directory = tempfile::tempdir().expect("temp dir");
    let input = directory.path().join("texto.txt");
    std::fs::write(&input, "Hola mundo.").expect("fixture text is writable");

    let output = sonovia()
        .args([
            "tts",
            "--engine",
            "local",
            "--local-models",
            "/models",
            "--input",
            input.to_str().expect("utf-8 path"),
        ])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E_CONFIG"), "stderr was: {stderr}");
    assert!(
        stderr.contains("compiled with the `local` feature"),
        "the message must say how to get the engine: {stderr}"
    );
    assert!(
        output.stdout.is_empty(),
        "nothing must be synthesized, let alone fall back to Edge"
    );
}

#[test]
#[cfg(feature = "local")]
fn the_offline_engine_needs_a_model_directory() {
    let directory = tempfile::tempdir().expect("temp dir");
    let input = directory.path().join("texto.txt");
    std::fs::write(&input, "Hola mundo.").expect("fixture text is writable");

    let output = sonovia()
        .args([
            "tts",
            "--engine",
            "local",
            "--input",
            input.to_str().expect("utf-8 path"),
        ])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("local_models") && stderr.contains("SONOVIA_LOCAL_MODELS"),
        "stderr was: {stderr}"
    );
}

#[test]
#[cfg(feature = "local")]
fn a_missing_model_is_reported_and_never_falls_back_to_edge() {
    let directory = tempfile::tempdir().expect("temp dir");
    let input = directory.path().join("texto.txt");
    std::fs::write(&input, "Hola mundo.").expect("fixture text is writable");
    let empty_models = directory.path().join("sin-modelos");
    std::fs::create_dir_all(&empty_models).expect("empty model root");

    let output = sonovia()
        .args([
            "tts",
            "--engine",
            "local",
            "--local-models",
            empty_models.to_str().expect("utf-8 path"),
            "--input",
            input.to_str().expect("utf-8 path"),
        ])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(5));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E_LOCAL_MODEL"), "stderr was: {stderr}");
    assert!(
        output.stdout.is_empty(),
        "no audio must be produced and no Edge request must run"
    );
}

#[test]
fn help_exits_successfully() {
    let output = sonovia()
        .arg("--help")
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("tts"), "help was: {stdout}");
    assert!(stdout.contains("inspect"), "help was: {stdout}");
    assert!(stdout.contains("extract"), "help was: {stdout}");
    assert!(stdout.contains("render"), "help was: {stdout}");
    assert!(stdout.contains("assemble"), "help was: {stdout}");
    assert!(stdout.contains("progress"), "help was: {stdout}");
}

#[test]
fn unknown_flag_exits_with_the_usage_code() {
    let output = sonovia()
        .args(["tts", "--nope"])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn missing_input_file_exits_with_the_io_code() {
    let directory = std::env::temp_dir().join(format!(
        "sonovia-binary-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock is after the epoch")
            .as_nanos()
    ));
    std::fs::create_dir_all(&directory).expect("test directory is creatable");
    let missing = directory.join("absent.txt");

    let output = sonovia()
        .args(["tts", "--input", missing.to_str().expect("utf-8 temp path")])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(7));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E_IO"), "stderr was: {stderr}");
}

fn epub_fixture() -> (tempfile::TempDir, std::path::PathBuf) {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("book.epub");
    let spec = EpubSpec {
        chapters: vec![
            EpubChapter::new(
                "c1",
                "ch1.xhtml",
                "Capítulo 1",
                "<h1>Capítulo 1</h1><p>Hola &amp; adiós.</p>",
            ),
            EpubChapter::new(
                "c2",
                "ch2.xhtml",
                "Capítulo 2",
                "<h1>Capítulo 2</h1><p>Segundo capítulo.</p>",
            ),
        ],
        toc: vec![
            EpubTocEntry::chapter("Capítulo 1", "ch1.xhtml"),
            EpubTocEntry::chapter("Capítulo 2", "ch2.xhtml"),
        ],
        ..EpubSpec::default()
    };
    write_epub(&path, &spec).expect("write EPUB fixture");
    (directory, path)
}

#[test]
fn inspect_prints_the_versioned_json_schema() {
    let (_directory, path) = epub_fixture();
    let output = sonovia()
        .args(["inspect", "--input", path.to_str().expect("utf-8 path")])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(0));
    assert!(
        output.stderr.is_empty(),
        "inspect must not log at the default level: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON output");
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["format"], "epub");
    assert_eq!(json["metadata"]["title"], "Libro de prueba");
    assert_eq!(json["metadata"]["authors"][0], "Ana Autora");
    assert_eq!(json["chapters"][0]["index"], 1);
    assert_eq!(json["chapters"][1]["title"], "Capítulo 2");
    assert_eq!(
        json["warnings"].as_array().expect("warnings array").len(),
        0
    );
}

#[test]
fn extract_writes_plain_text_to_stdout() {
    let (_directory, path) = epub_fixture();
    let output = sonovia()
        .args([
            "extract",
            "--input",
            path.to_str().expect("utf-8 path"),
            "--chapter",
            "2",
        ])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).expect("text output"),
        "Capítulo 2\n\nSegundo capítulo.\n"
    );
}

#[test]
fn extract_can_write_to_a_file() {
    let (directory, path) = epub_fixture();
    let target = directory.path().join("chapter.txt");
    let output = sonovia()
        .args([
            "extract",
            "--input",
            path.to_str().expect("utf-8 path"),
            "--chapter",
            "1",
            "--output",
            target.to_str().expect("utf-8 path"),
        ])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
    let text = std::fs::read_to_string(target).expect("chapter file");
    assert_eq!(text, "Capítulo 1\n\nHola & adiós.\n");
}

#[test]
fn missing_chapter_exits_with_the_document_code() {
    let (_directory, path) = epub_fixture();
    let output = sonovia()
        .args([
            "extract",
            "--input",
            path.to_str().expect("utf-8 path"),
            "--chapter",
            "9",
        ])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(8));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E_DOC_CHAPTER"), "stderr was: {stderr}");
    assert!(output.stdout.is_empty());
}

#[test]
fn unsupported_input_exits_with_the_document_code() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("notes.txt");
    std::fs::write(&path, "solo texto").expect("write fixture");

    let output = sonovia()
        .args(["inspect", "--input", path.to_str().expect("utf-8 path")])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(8));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E_DOC_FORMAT"), "stderr was: {stderr}");
    assert!(output.stdout.is_empty());
}

#[test]
fn missing_document_exits_with_the_io_code() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("absent.epub");

    let output = sonovia()
        .args(["inspect", "--input", path.to_str().expect("utf-8 path")])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(7));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E_IO"), "stderr was: {stderr}");
}

#[test]
fn render_rejects_invalid_concurrency_before_any_request() {
    let (directory, path) = epub_fixture();
    let store = directory.path().join("library.db");

    let output = sonovia()
        .args([
            "render",
            "--input",
            path.to_str().expect("utf-8 path"),
            "--chapter",
            "1",
            "--store",
            store.to_str().expect("utf-8 path"),
            "--concurrency",
            "0",
        ])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E_CONFIG"), "stderr was: {stderr}");
    assert!(
        output.stdout.is_empty(),
        "render must not print JSON on error"
    );
    assert!(
        !store.exists(),
        "invalid flags must be rejected before creating the store"
    );
}

#[test]
fn render_missing_document_exits_with_the_io_code() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("absent.epub");
    let store = directory.path().join("library.db");

    let output = sonovia()
        .args([
            "render",
            "--input",
            path.to_str().expect("utf-8 path"),
            "--chapter",
            "1",
            "--store",
            store.to_str().expect("utf-8 path"),
        ])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(7));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E_IO"), "stderr was: {stderr}");
    assert!(output.stdout.is_empty());
}

#[test]
fn assemble_missing_document_exits_with_the_io_code() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("absent.epub");
    let store = directory.path().join("library.db");

    let output = sonovia()
        .args([
            "assemble",
            "--input",
            path.to_str().expect("utf-8 path"),
            "--store",
            store.to_str().expect("utf-8 path"),
            "--output",
            directory.path().join("audio").to_str().expect("utf-8 path"),
        ])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(7));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("E_IO"), "stderr was: {stderr}");
    assert!(output.stdout.is_empty());
}

#[test]
fn progress_on_an_unrendered_book_exits_with_the_assembly_code() {
    let directory = tempfile::tempdir().expect("temp dir");
    let book = directory.path().join("book.epub");
    std::fs::write(&book, b"placeholder").expect("book");
    let store = directory.path().join("library.db");

    let output = sonovia()
        .args([
            "progress",
            "--input",
            book.to_str().expect("utf-8 path"),
            "--chapter",
            "1",
            "--store",
            store.to_str().expect("utf-8 path"),
        ])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(output.status.code(), Some(11));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("E_PROGRESS_NO_BOOK"),
        "stderr was: {stderr}"
    );
    assert!(output.stdout.is_empty());
}

fn seed_rendered_chapter(store_path: &std::path::Path, book_path: &str) {
    use sonovia_domain::{AudiobookStore, BookRecord, ChapterRecord, DocumentFormat};
    use sonovia_persistence::SqliteStore;

    let store = SqliteStore::open(store_path).expect("store");
    let book = BookRecord {
        path: book_path.to_owned(),
        format: DocumentFormat::Epub,
        title: Some("Prueba".to_owned()),
        authors: vec!["Ana".to_owned()],
        language: Some("es".to_owned()),
        publisher: None,
    };
    let book_id = store.upsert_book(&book).expect("book");
    let chapter = ChapterRecord {
        index: 1,
        parser_id: "epub:ch1".to_owned(),
        title: "Capítulo 1".to_owned(),
        level: 1,
        text: "Uno. Dos.".to_owned(),
    };
    let chapter_id = store.upsert_chapter(book_id, &chapter).expect("chapter");
    let fragments = store
        .sync_fragments(chapter_id, &["Uno.".to_owned(), "Dos.".to_owned()])
        .expect("fragments");
    // Two fragments of 20 frames each: 480 ms per fragment, 960 ms total.
    let frames_per_fragment = 20;
    let stamp = sonovia_test_support::edge_stamp();
    for fragment in fragments {
        assert!(store.claim_fragment(fragment.id, 1).expect("claim"));
        store
            .mark_validated(
                fragment.id,
                &mp3_frames(frames_per_fragment),
                Some(mp3_duration_ms(frames_per_fragment)),
                &stamp,
            )
            .expect("validate");
    }
}

#[test]
fn assemble_writes_chapters_and_a_manifest() {
    let directory = tempfile::tempdir().expect("temp dir");
    let book = directory.path().join("book.epub");
    std::fs::write(&book, b"placeholder").expect("book");
    let book_path = sonovia_application::paths::canonicalize(&book)
        .expect("canonical")
        .to_string_lossy()
        .into_owned();
    let store = directory.path().join("library.db");
    seed_rendered_chapter(&store, &book_path);
    let output_dir = directory.path().join("audio");

    let output = sonovia()
        .args([
            "assemble",
            "--input",
            book.to_str().expect("utf-8 path"),
            "--store",
            store.to_str().expect("utf-8 path"),
            "--output",
            output_dir.to_str().expect("utf-8 path"),
        ])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");

    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).expect("valid JSON");
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["chapters"][0]["file"], "chapter-0001.mp3");
    assert_eq!(json["chapters"][0]["fragments"], 2);
    assert_eq!(json["chapters"][0]["expected_ms"], 960);
    assert_eq!(json["chapters"][0]["measured_ms"], 960);
    assert_eq!(json["chapters"][0]["within_tolerance"], true);
    assert_eq!(json["skipped"].as_array().expect("skipped").len(), 0);
    assert!(output_dir.join("chapter-0001.mp3").is_file());
    assert!(output_dir.join("manifest.json").is_file());
}

#[test]
fn progress_sets_shows_and_clears_the_resume_point() {
    let directory = tempfile::tempdir().expect("temp dir");
    let book = directory.path().join("book.epub");
    std::fs::write(&book, b"placeholder").expect("book");
    let book_path = sonovia_application::paths::canonicalize(&book)
        .expect("canonical")
        .to_string_lossy()
        .into_owned();
    let store = directory.path().join("library.db");
    seed_rendered_chapter(&store, &book_path);
    let base = [
        "progress",
        "--input",
        book.to_str().expect("utf-8 path"),
        "--chapter",
        "1",
        "--store",
        store.to_str().expect("utf-8 path"),
    ];

    let set = sonovia()
        .args(base)
        .args(["--position-ms", "750"])
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");
    assert_eq!(set.status.code(), Some(0));
    let json: serde_json::Value = serde_json::from_slice(&set.stdout).expect("valid JSON");
    assert_eq!(json["action"], "set");
    assert_eq!(json["position"]["position_ms"], 750);

    let shown = sonovia()
        .args(base)
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");
    let json: serde_json::Value = serde_json::from_slice(&shown.stdout).expect("valid JSON");
    assert_eq!(json["action"], "show");
    assert_eq!(json["position"]["position_ms"], 750);

    let cleared = sonovia()
        .args(base)
        .arg("--clear")
        .stdin(Stdio::null())
        .output()
        .expect("binary runs");
    let json: serde_json::Value = serde_json::from_slice(&cleared.stdout).expect("valid JSON");
    assert_eq!(json["action"], "clear");
    assert!(json["position"].is_null());
}
