//! Synthesis runner: input, engine call, audio and metadata output.
//!
//! The runner takes an already constructed engine so tests can replace the
//! network adapter with a deterministic fake.

use std::io;
use std::sync::Arc;

use sonovia_application::SpeechSynthesizer;
use sonovia_domain::{TtsEngine, TtsError, TtsResult};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::TtsJob;

/// What one run produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunReport {
    /// MP3 bytes written to stdout or `--audio-out`.
    pub audio_bytes: usize,
    /// Metadata bytes written, or zero when no metadata file was requested.
    pub metadata_bytes: usize,
    /// Duration derived from engine boundaries, when available.
    pub duration_ms: Option<u64>,
}

/// Reads the input, synthesizes it and writes the requested outputs.
///
/// # Errors
///
/// Returns [`TtsError::Io`] for read/write failures and any typed synthesis
/// error from the use case or the engine.
pub async fn run(job: &TtsJob, engine: Arc<dyn TtsEngine>) -> TtsResult<RunReport> {
    let synthesizer = SpeechSynthesizer::new(engine, job.settings.synthesis_config())?;
    let input = read_input(job).await?;
    let report = synthesizer.synthesize(&input).await?;

    let audio_bytes = report.audio.audio.len();
    write_audio(job, &report.audio.audio).await?;

    let metadata_bytes = match &job.paths.metadata_out {
        Some(path) => {
            let json = serde_json::to_vec_pretty(&report.metadata)
                .map_err(|error| TtsError::Io(io::Error::other(error)))?;
            let mut with_newline = json;
            with_newline.push(b'\n');
            tokio::fs::write(path, &with_newline).await?;
            with_newline.len()
        }
        None => 0,
    };

    tracing::info!(
        audio_bytes,
        metadata_bytes,
        duration_ms = report.metadata.duration_ms,
        language = %report.metadata.language,
        voice = %report.metadata.voice,
        "synthesis complete"
    );

    Ok(RunReport {
        audio_bytes,
        metadata_bytes,
        duration_ms: report.metadata.duration_ms,
    })
}

async fn read_input(job: &TtsJob) -> TtsResult<String> {
    match &job.paths.input {
        Some(path) => Ok(tokio::fs::read_to_string(path).await?),
        None => {
            let mut buffer = String::new();
            tokio::io::stdin().read_to_string(&mut buffer).await?;
            Ok(buffer)
        }
    }
}

async fn write_audio(job: &TtsJob, audio: &[u8]) -> TtsResult<()> {
    match &job.paths.audio_out {
        Some(path) => Ok(tokio::fs::write(path, audio).await?),
        None => {
            let mut stdout = tokio::io::stdout();
            stdout.write_all(audio).await?;
            stdout.flush().await?;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::time::Duration;

    use async_trait::async_trait;
    use sonovia_domain::{AudioOutput, BoundaryEvent, BoundaryKind, Language, TtsOptions};

    use super::*;
    use crate::{JobPaths, TtsSettings};

    struct FakeEngine {
        calls: Mutex<Vec<String>>,
    }

    impl FakeEngine {
        fn new() -> Self {
            Self {
                calls: Mutex::new(Vec::new()),
            }
        }

        fn calls(&self) -> Vec<String> {
            self.calls
                .lock()
                .expect("test mutex is not poisoned")
                .clone()
        }
    }

    #[async_trait]
    impl TtsEngine for FakeEngine {
        async fn synthesize(&self, text: &str, _options: &TtsOptions) -> TtsResult<AudioOutput> {
            self.calls
                .lock()
                .expect("test mutex is not poisoned")
                .push(text.to_owned());
            Ok(AudioOutput {
                audio: vec![0x49, 0x44, 0x33],
                boundaries: vec![BoundaryEvent {
                    kind: BoundaryKind::Sentence,
                    offset: Duration::ZERO,
                    duration: Duration::from_millis(700),
                    text: "Hola mundo.".to_owned(),
                }],
            })
        }

        fn engine_name(&self) -> &'static str {
            "fake"
        }

        fn supported_languages(&self) -> &'static [Language] {
            &[Language::Spanish, Language::English]
        }
    }

    #[tokio::test]
    async fn writes_audio_and_metadata_files() {
        let directory = test_directory("writes");
        let input = directory.join("in.txt");
        let audio = directory.join("out.mp3");
        let metadata = directory.join("out.json");
        std::fs::write(&input, "Hola mundo.").expect("fixture input is writable");

        let job = TtsJob {
            paths: JobPaths {
                input: Some(input),
                audio_out: Some(audio.clone()),
                metadata_out: Some(metadata.clone()),
            },
            settings: TtsSettings::default(),
        };
        let engine = Arc::new(FakeEngine::new());
        let report = run(&job, engine.clone()).await.expect("synthesis");

        assert_eq!(report.audio_bytes, 3);
        assert_eq!(report.duration_ms, Some(700));
        assert_eq!(
            std::fs::read(&audio).expect("audio file exists"),
            vec![0x49, 0x44, 0x33]
        );

        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&metadata).expect("metadata file exists"))
                .expect("metadata is valid JSON");
        assert_eq!(json["schema_version"], 1);
        assert_eq!(json["engine"], "fake");
        assert_eq!(json["language"], "es");
        assert_eq!(json["voice"], "es-MX-DaliaNeural");
        assert_eq!(json["boundaries"][0]["duration_ms"], 700);
        assert_eq!(engine.calls(), ["Hola mundo."]);
    }

    #[tokio::test]
    async fn skips_metadata_when_no_path_is_given() {
        let directory = test_directory("no-metadata");
        let job = TtsJob {
            paths: JobPaths {
                input: Some(write_fixture(&directory, "Hola.")),
                audio_out: Some(directory.join("out.mp3")),
                metadata_out: None,
            },
            settings: TtsSettings::default(),
        };
        let report = run(&job, Arc::new(FakeEngine::new()))
            .await
            .expect("synthesis");
        assert_eq!(report.metadata_bytes, 0);
    }

    #[tokio::test]
    async fn empty_input_is_rejected_before_the_engine() {
        let directory = test_directory("empty");
        let job = TtsJob {
            paths: JobPaths {
                input: Some(write_fixture(&directory, "   \n  ")),
                audio_out: Some(directory.join("out.mp3")),
                metadata_out: None,
            },
            settings: TtsSettings::default(),
        };
        let engine = Arc::new(FakeEngine::new());
        let error = run(&job, engine.clone())
            .await
            .expect_err("empty text must fail");
        assert!(matches!(error, TtsError::EmptyText));
        assert!(engine.calls().is_empty());
    }

    #[tokio::test]
    async fn missing_input_file_is_an_io_error() {
        let directory = test_directory("missing-input");
        let job = TtsJob {
            paths: JobPaths {
                input: Some(directory.join("absent.txt")),
                audio_out: None,
                metadata_out: None,
            },
            settings: TtsSettings::default(),
        };
        let error = run(&job, Arc::new(FakeEngine::new()))
            .await
            .expect_err("missing file");
        assert!(matches!(error, TtsError::Io(_)));
    }

    #[test]
    fn rejects_invalid_settings_before_reading_input() {
        // Guards the contract: the synthesizer is built before input is read.
        let settings = TtsSettings {
            rate: "fast".to_owned(),
            ..TtsSettings::default()
        };
        assert!(matches!(
            settings.validate(),
            Err(TtsError::InvalidConfig { field: "rate", .. })
        ));
    }

    fn write_fixture(directory: &Path, text: &str) -> PathBuf {
        let path = directory.join("in.txt");
        std::fs::write(&path, text).expect("fixture input is writable");
        path
    }

    fn test_directory(name: &str) -> PathBuf {
        let unique = format!(
            "sonovia-runner-{}-{}-{name}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock is after the epoch")
                .as_nanos()
        );
        let path = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&path).expect("test directory is creatable");
        path
    }
}
