//! Process-boundary tests for the FFmpeg adapter.
//!
//! They spawn small example binaries instead of a real codec so the suite stays
//! fast, deterministic and identical on Linux and Windows. `cargo test` builds
//! those examples before running the tests; the real FFmpeg run is exercised by
//! the ignored test below.

use std::path::PathBuf;

use sonovia_audio::FfmpegAudio;
use sonovia_domain::{AudioAssembler, AudioError, AudioFragment};

/// Locates a compiled example by walking up from the test binary.
///
/// Cargo may place the test binary under `target/<profile>/deps` or under a
/// nested `build/` directory (newer Cargo layouts), so the search does not
/// assume one fixed depth. `cargo test` builds the examples before running.
fn fixture(name: &str) -> PathBuf {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let mut directory = std::env::current_exe().expect("test binary path");
    while directory.pop() {
        let candidate = directory.join("examples").join(&file);
        if candidate.is_file() {
            return candidate;
        }
    }
    panic!("example {file} is missing; run `cargo test` so Cargo builds the fixtures")
}

fn fake_tools() -> FfmpegAudio {
    FfmpegAudio::with_binaries(fixture("fake_ffmpeg"), fixture("fake_ffprobe"))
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
    let audio = fake_tools();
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
    let audio = fake_tools();
    let file = directory.path().join("chapter.mp3");
    std::fs::write(&file, b"audio").expect("file");

    assert_eq!(audio.probe_duration(&file).await.expect("probe"), 2_500);
}

#[tokio::test]
async fn rejects_missing_and_empty_fragments() {
    let directory = tempfile::tempdir().expect("temp dir");
    let audio = fake_tools();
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
    let audio = FfmpegAudio::with_binaries(fixture("fake_ffmpeg_failing"), fixture("fake_ffprobe"));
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
