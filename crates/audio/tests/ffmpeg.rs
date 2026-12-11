//! Process-boundary tests for the FFmpeg adapter.
//!
//! They use small shell scripts instead of a real codec so the suite stays
//! fast and deterministic; the actual FFmpeg run is exercised manually.

#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use sonovia_audio::FfmpegAudio;
use sonovia_domain::{AudioAssembler, AudioError, AudioFragment};

fn script(directory: &Path, name: &str, body: &str) -> std::path::PathBuf {
    let path = directory.join(name);
    std::fs::write(&path, body).expect("script written");
    let mut permissions = std::fs::metadata(&path).expect("metadata").permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&path, permissions).expect("executable");
    path
}

fn fake_tools(directory: &Path) -> FfmpegAudio {
    // The last argument is the output path; the fake writes a small payload.
    let ffmpeg = script(
        directory,
        "ffmpeg",
        "#!/bin/sh\nfor last in \"$@\"; do :; done\nprintf 'audio' > \"$last\"\n",
    );
    let ffprobe = script(directory, "ffprobe", "#!/bin/sh\nprintf '2.5\\n'\n");
    FfmpegAudio::with_binaries(ffmpeg, ffprobe)
}

fn fragments() -> Vec<AudioFragment> {
    vec![
        AudioFragment {
            index: 0,
            audio: b"first".to_vec(),
        },
        AudioFragment {
            index: 1,
            audio: b"second".to_vec(),
        },
    ]
}

#[tokio::test]
async fn assembles_fragments_and_measures_the_output() {
    let directory = tempfile::tempdir().expect("temp dir");
    let audio = fake_tools(directory.path());
    let output = directory.path().join("out/chapter-0001.mp3");

    let assembled = audio
        .assemble(&fragments(), &output)
        .await
        .expect("assembly succeeds");

    assert_eq!(assembled.bytes, 5);
    assert_eq!(assembled.duration_ms, 2_500);
    assert_eq!(
        std::fs::read(&output).expect("output exists"),
        b"audio".to_vec()
    );
}

#[tokio::test]
async fn probes_an_existing_file() {
    let directory = tempfile::tempdir().expect("temp dir");
    let audio = fake_tools(directory.path());
    let file = directory.path().join("chapter.mp3");
    std::fs::write(&file, b"audio").expect("file");

    assert_eq!(audio.probe_duration(&file).await.expect("probe"), 2_500);
}

#[tokio::test]
async fn rejects_missing_and_empty_fragments() {
    let directory = tempfile::tempdir().expect("temp dir");
    let audio = fake_tools(directory.path());
    let output = directory.path().join("chapter.mp3");

    assert!(matches!(
        audio.assemble(&[], &output).await,
        Err(AudioError::NoFragments)
    ));
    assert!(matches!(
        audio
            .assemble(
                &[AudioFragment {
                    index: 3,
                    audio: Vec::new(),
                }],
                &output,
            )
            .await,
        Err(AudioError::EmptyFragment { index: 3 })
    ));
}

#[tokio::test]
async fn reports_a_failing_process_with_its_stderr() {
    let directory = tempfile::tempdir().expect("temp dir");
    let ffmpeg = script(
        directory.path(),
        "ffmpeg",
        "#!/bin/sh\necho 'codec exploded' >&2\nexit 3\n",
    );
    let audio = FfmpegAudio::with_binaries(ffmpeg, "ffprobe");
    let output = directory.path().join("chapter.mp3");

    let error = audio
        .assemble(&fragments(), &output)
        .await
        .expect_err("process must fail");
    assert!(matches!(
        error,
        AudioError::Process {
            status: Some(3),
            ref stderr,
            ..
        } if stderr.contains("codec exploded")
    ));
}

#[tokio::test]
async fn reports_a_missing_binary() {
    let directory = tempfile::tempdir().expect("temp dir");
    let audio = FfmpegAudio::with_binaries(
        directory.path().join("no-ffmpeg"),
        directory.path().join("no-ffprobe"),
    );

    let error = audio
        .assemble(&fragments(), &directory.path().join("chapter.mp3"))
        .await
        .expect_err("missing binary must fail");
    assert!(matches!(error, AudioError::Unavailable { .. }));
}

#[tokio::test]
#[ignore = "requires ffmpeg and ffprobe on PATH"]
async fn assembles_real_mp3_fragments() {
    use std::process::Command;

    let directory = tempfile::tempdir().expect("temp dir");
    let mut fragments = Vec::new();
    for (index, name) in ["a.mp3", "b.mp3"].iter().enumerate() {
        let path = directory.path().join(name);
        let status = Command::new("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "anullsrc=r=24000:cl=mono",
                "-t",
                "0.5",
                "-c:a",
                "libmp3lame",
                "-q:a",
                "9",
            ])
            .arg(&path)
            .status()
            .expect("ffmpeg runs");
        assert!(status.success());
        fragments.push(AudioFragment {
            index,
            audio: std::fs::read(&path).expect("fragment"),
        });
    }

    let output = directory.path().join("chapter.mp3");
    let assembled = FfmpegAudio::new()
        .assemble(&fragments, &output)
        .await
        .expect("real assembly");
    assert!(assembled.bytes > 0);
    assert!(
        assembled.duration_ms.abs_diff(1_000) < 200,
        "unexpected duration: {}",
        assembled.duration_ms
    );
}
