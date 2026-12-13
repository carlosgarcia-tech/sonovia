//! Real-model tests for the offline engine.
//!
//! Ignored by default because they load the ~200 MB voice models. Point
//! `SONOVIA_LOCAL_MODELS` at a directory with this layout and run them with
//! `cargo test -p sonovia-tts --features local -- --ignored`:
//!
//! ```text
//! es_MX-claude-high/{model.onnx,tokens.txt,espeak-ng-data/}
//! en_US-libritts_r-medium/{model.onnx,tokens.txt,espeak-ng-data/}
//! ```
#![cfg(feature = "local")]

use std::path::PathBuf;
use std::time::Duration;

use sonovia_audio::Mp3Assembler;
use sonovia_domain::{
    AudioAssembler, AudioFormat, AudioFragment, BoundaryKind, TtsEngine, TtsOptions, VoiceId,
};
use sonovia_tts::{LocalConfig, LocalTtsEngine};

fn engine() -> LocalTtsEngine {
    let root = std::env::var_os("SONOVIA_LOCAL_MODELS")
        .map(PathBuf::from)
        .expect("set SONOVIA_LOCAL_MODELS to the directory that holds the voice models");
    LocalTtsEngine::new(LocalConfig::with_model_root(root)).expect("valid configuration")
}

fn options(voice: VoiceId) -> TtsOptions {
    let mut options = TtsOptions::new(voice);
    options.format = AudioFormat::Mp3Local;
    options
}

fn assert_mp3(bytes: &[u8]) {
    assert!(bytes.len() > 1_000, "the fragment is too small");
    assert_eq!(bytes[0], 0xFF, "MPEG frame sync");
    assert_eq!(bytes[1] & 0xE0, 0xE0, "MPEG frame sync");
}

#[tokio::test]
#[ignore = "needs the local voice models (set SONOVIA_LOCAL_MODELS)"]
async fn reads_both_languages_and_switches_the_loaded_model() {
    let engine = engine();
    assert!(engine.is_available());
    assert!(engine.loaded_voice().is_none(), "nothing loads eagerly");

    let spanish = engine.config().spanish.voice.clone();
    let english = engine.config().english.voice.clone();

    let text = "Hola, esto es una prueba del motor local de Sonovia.";
    let output = engine
        .synthesize(text, &options(spanish.clone()))
        .await
        .expect("spanish synthesis");
    assert_mp3(&output.audio);
    assert_eq!(output.boundaries.len(), 1);
    let boundary = &output.boundaries[0];
    assert_eq!(boundary.kind, BoundaryKind::Sentence);
    assert_eq!(boundary.offset, Duration::ZERO);
    assert_eq!(boundary.text, text);
    assert!(
        boundary.duration > Duration::from_secs(1) && boundary.duration < Duration::from_secs(30),
        "unexpected duration {:?}",
        boundary.duration
    );
    assert_eq!(engine.loaded_voice(), Some(spanish.clone()));

    let output = engine
        .synthesize(
            "This is a test of the offline engine.",
            &options(english.clone()),
        )
        .await
        .expect("english synthesis");
    assert_mp3(&output.audio);
    assert_eq!(engine.loaded_voice(), Some(english));

    let output = engine
        .synthesize(text, &options(spanish.clone()))
        .await
        .expect("second spanish synthesis");
    assert_mp3(&output.audio);
    assert_eq!(engine.loaded_voice(), Some(spanish));

    // The fragment must be a valid MP3 stream: the chapter assembler is the
    // component that will concatenate it, so its measurement is the contract.
    let directory = tempfile::tempdir().expect("temp directory");
    let path = directory.path().join("fragment.mp3");
    let assembled = Mp3Assembler::new()
        .assemble(
            &[AudioFragment {
                index: 0,
                audio: output.audio.clone(),
            }],
            &path,
        )
        .await
        .expect("assemble the local fragment");
    let expected = boundary.duration.as_millis() as u64;
    let drift = assembled.duration_ms.abs_diff(expected);
    assert!(
        drift * 20 <= expected,
        "assembled {} ms, boundary {} ms",
        assembled.duration_ms,
        expected
    );
}
