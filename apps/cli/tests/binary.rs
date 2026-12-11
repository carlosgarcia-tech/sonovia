//! Offline checks of the real binary contract: exit codes and stream safety.

use std::process::{Command, Stdio};

use sonovia_test_support::{write_epub, EpubChapter, EpubSpec, EpubTocEntry};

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
