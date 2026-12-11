//! Offline checks of the real binary contract: exit codes and stream safety.

use std::process::{Command, Stdio};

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
