//! Tests for the model catalog and the download pipeline.
//!
//! Every test except the ignored real download uses a local HTTP server and a
//! tiny `.tar.bz2` generated on the fly, so the suite stays offline and fast.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::thread;

use bzip2::write::BzEncoder;
use bzip2::Compression;
use sha2::{Digest, Sha256};
use tempfile::TempDir;

use crate::download::{self, DownloadControl, Phase};
use crate::spec::{self, ModelSpec};
use crate::{ModelError, ModelManager, ENGLISH_VOICE, SPANISH_VOICE};

struct Server {
    url: String,
    handle: thread::JoinHandle<()>,
}

impl Server {
    fn join(self) {
        self.handle.join().expect("the test server finishes");
    }
}

fn serve(body: Vec<u8>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind a loopback port");
    let address = listener.local_addr().expect("local address");
    let url = format!("http://{address}/model.tar.bz2");
    let handle = thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        let mut reader = BufReader::new(stream.try_clone().expect("clone the socket"));
        let mut line = String::new();
        loop {
            line.clear();
            let read = reader.read_line(&mut line).unwrap_or(0);
            if read == 0 || line == "\r\n" {
                break;
            }
        }
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        // The client may cancel and close the socket early.
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(&body);
        let _ = stream.flush();
    });
    Server { url, handle }
}

fn fixture(with_espeak: bool) -> Vec<u8> {
    let source = tempfile::tempdir().expect("temp source");
    fs::write(source.path().join("voice.onnx"), vec![7_u8; 4096]).expect("model");
    fs::write(source.path().join("tokens.txt"), b"a 0\n").expect("tokens");
    if with_espeak {
        let data = source.path().join("espeak-ng-data");
        fs::create_dir_all(&data).expect("espeak dir");
        fs::write(data.join("phontab"), b"phonemes").expect("phonemes");
    }
    let encoder = BzEncoder::new(Vec::new(), Compression::best());
    let mut builder = tar::Builder::new(encoder);
    builder
        .append_dir_all("vits-piper-test", source.path())
        .expect("append fixture");
    let encoder = builder.into_inner().expect("finish tar");
    encoder.finish().expect("finish bzip2")
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn model_spec(voice: &str, url: String, bytes: u64, sha256: String) -> ModelSpec {
    ModelSpec {
        voice: voice.to_owned(),
        url,
        bytes,
        sha256,
        archive_dir: "vits-piper-test".to_owned(),
        model_file: "voice.onnx".to_owned(),
    }
}

fn write_voice(root: &Path, voice: &str) {
    let directory = root.join(voice);
    fs::create_dir_all(directory.join("espeak-ng-data")).expect("voice directory");
    fs::write(directory.join("model.onnx"), b"model").expect("model");
    fs::write(directory.join("tokens.txt"), b"tokens").expect("tokens");
    fs::write(directory.join("espeak-ng-data").join("phontab"), b"data").expect("data");
}

#[test]
fn status_tracks_the_files_the_engine_opens() {
    let directory = TempDir::new().expect("temp dir");
    let manager = ModelManager::new(directory.path());
    let missing = manager.status();
    assert!(!missing.installed);
    assert_eq!(missing.missing.len(), 2);
    assert_eq!(missing.required_bytes, missing.total_bytes);

    write_voice(directory.path(), SPANISH_VOICE);
    let partial = manager.status();
    assert!(!partial.installed);
    assert_eq!(partial.missing, vec![ENGLISH_VOICE.to_owned()]);
    assert_eq!(partial.required_bytes, 82_038_311);

    // An empty model is a truncated download and must not count as installed.
    fs::write(directory.path().join(SPANISH_VOICE).join("model.onnx"), b"").expect("truncate");
    let truncated = manager.status();
    assert_eq!(truncated.missing.len(), 2);
}

#[test]
fn downloads_verifies_and_installs_one_voice() {
    let archive = fixture(true);
    let server = serve(archive.clone());
    let directory = TempDir::new().expect("temp dir");
    let spec = model_spec(
        "test-voice",
        server.url.clone(),
        archive.len() as u64,
        digest(&archive),
    );
    let control = DownloadControl::new();
    let mut phases = Vec::new();

    download::run(directory.path(), &[spec], &control, &mut |progress| {
        phases.push(progress.phase);
    })
    .expect("download and install");
    server.join();

    let installed = directory.path().join("test-voice");
    assert!(installed.join("model.onnx").is_file());
    assert!(installed.join("tokens.txt").is_file());
    assert!(installed.join("espeak-ng-data/phontab").is_file());
    assert!(
        !installed.join("voice.onnx").exists(),
        "renamed to model.onnx"
    );
    assert!(
        !directory.path().join(download::DOWNLOAD_DIR).exists(),
        "the staging directory is removed"
    );
    assert!(phases.contains(&Phase::Verifying));
    assert!(phases.contains(&Phase::Extracting));
    assert!(phases.contains(&Phase::Installing));
    assert_eq!(phases.last(), Some(&Phase::Completed));
}

#[test]
fn a_checksum_mismatch_leaves_no_partial_voice() {
    let archive = fixture(true);
    let server = serve(archive.clone());
    let directory = TempDir::new().expect("temp dir");
    let spec = model_spec(
        "test-voice",
        server.url.clone(),
        archive.len() as u64,
        "00".repeat(32),
    );
    let control = DownloadControl::new();

    let error = download::run(directory.path(), &[spec], &control, &mut |_| {})
        .expect_err("the digest does not match");
    server.join();

    assert_eq!(error.code(), "E_MODEL_CHECKSUM");
    assert!(!directory.path().join("test-voice").exists());
    assert!(!directory.path().join(download::DOWNLOAD_DIR).exists());
}

#[test]
fn cancelling_during_the_download_cleans_up() {
    let body = vec![1_u8; 2 * 1024 * 1024];
    let server = serve(body.clone());
    let directory = TempDir::new().expect("temp dir");
    let spec = model_spec(
        "test-voice",
        server.url.clone(),
        body.len() as u64,
        digest(&body),
    );
    let control = DownloadControl::new();

    let error = download::run(directory.path(), &[spec], &control, &mut |progress| {
        if progress.phase == Phase::Downloading && progress.downloaded > 0 {
            control.cancel();
        }
    })
    .expect_err("the callback cancelled the run");
    server.join();

    assert!(matches!(error, ModelError::Cancelled));
    assert_eq!(error.code(), "E_MODEL_CANCELLED");
    assert!(!directory.path().join("test-voice").exists());
    assert!(!directory.path().join(download::DOWNLOAD_DIR).exists());
}

#[test]
fn the_english_voice_reuses_the_shared_phonemizer_data() {
    let spanish_archive = fixture(true);
    let english_archive = fixture(false);
    let spanish_server = serve(spanish_archive.clone());
    let english_server = serve(english_archive.clone());
    let directory = TempDir::new().expect("temp dir");
    let specs = [
        model_spec(
            SPANISH_VOICE,
            spanish_server.url.clone(),
            spanish_archive.len() as u64,
            digest(&spanish_archive),
        ),
        model_spec(
            ENGLISH_VOICE,
            english_server.url.clone(),
            english_archive.len() as u64,
            digest(&english_archive),
        ),
    ];
    let control = DownloadControl::new();

    download::run(directory.path(), &specs, &control, &mut |_| {}).expect("install both");
    spanish_server.join();
    english_server.join();

    let english = directory.path().join(ENGLISH_VOICE);
    assert!(english.join("espeak-ng-data/phontab").is_file());
    assert!(!english.join("espeak-ng-data/espeak-ng-data").exists());
    assert!(directory
        .path()
        .join(SPANISH_VOICE)
        .join("model.onnx")
        .is_file());
}

#[test]
fn reinstalling_does_not_nest_the_phonemizer_directory() {
    let spanish_archive = fixture(true);
    let english_archive = fixture(false);
    let first_spanish = serve(spanish_archive.clone());
    let first_english = serve(english_archive.clone());
    let directory = TempDir::new().expect("temp dir");
    let control = DownloadControl::new();
    let specs = [
        model_spec(
            SPANISH_VOICE,
            first_spanish.url.clone(),
            spanish_archive.len() as u64,
            digest(&spanish_archive),
        ),
        model_spec(
            ENGLISH_VOICE,
            first_english.url.clone(),
            english_archive.len() as u64,
            digest(&english_archive),
        ),
    ];
    download::run(directory.path(), &specs, &control, &mut |_| {}).expect("first install");
    first_spanish.join();
    first_english.join();

    let second_english = serve(english_archive.clone());
    let english_spec = model_spec(
        ENGLISH_VOICE,
        second_english.url.clone(),
        english_archive.len() as u64,
        digest(&english_archive),
    );
    download::run(directory.path(), &[english_spec], &control, &mut |_| {})
        .expect("second install");
    second_english.join();

    let data = directory.path().join(ENGLISH_VOICE).join("espeak-ng-data");
    assert!(data.join("phontab").is_file());
    assert!(!data.join("espeak-ng-data").exists(), "no nested copy");
}

#[test]
fn an_archive_without_phonemizer_data_is_rejected() {
    let archive = fixture(false);
    let server = serve(archive.clone());
    let directory = TempDir::new().expect("temp dir");
    let spec = model_spec(
        "test-voice",
        server.url.clone(),
        archive.len() as u64,
        digest(&archive),
    );
    let control = DownloadControl::new();

    let error = download::run(directory.path(), &[spec], &control, &mut |_| {})
        .expect_err("there is no donor voice");
    server.join();

    assert_eq!(error.code(), "E_MODEL_ARCHIVE");
    assert!(!directory.path().join("test-voice").exists());
}

#[test]
fn the_catalog_uses_the_expected_voices_and_sizes() {
    let specs = crate::catalog();
    assert_eq!(specs[0].voice, SPANISH_VOICE);
    assert_eq!(specs[1].voice, ENGLISH_VOICE);
    assert_eq!(specs[0].bytes, 67_207_890);
    assert_eq!(specs[1].bytes, 82_038_311);
    let status = spec::status(Path::new("/nonexistent/sonovia-models"));
    assert_eq!(
        status.required_bytes,
        specs.iter().map(|spec| spec.bytes).sum::<u64>()
    );
}

/// Downloads both real archives and checks the pinned digests.
///
/// Run it manually with network access:
/// `cargo test -p sonovia-models -- --ignored`.
#[test]
#[ignore = "downloads about 150 MB from GitHub"]
fn installs_the_real_models() {
    let directory = TempDir::new().expect("temp dir");
    let manager = ModelManager::new(directory.path());
    let control = DownloadControl::new();
    let mut completed = 0;

    manager
        .download_missing(&control, |progress| {
            if progress.phase == Phase::Completed {
                completed += 1;
            }
        })
        .expect("download the real models");

    assert_eq!(completed, 2);
    assert!(manager.status().installed);
}
