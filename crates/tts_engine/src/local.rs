//! Offline engine that runs the voice models on the CPU.
//!
//! The engine is opt-in: it is only compiled with the `local` feature and it
//! is only used after the user selects it. Nothing here falls back to Edge, so
//! a missing model is reported as an error instead of changing the voice.
//!
//! Two VITS models are supported, one per language. Loaded lazily on the first
//! synthesis, each model is dropped before the other one is created so only
//! one is in memory at a time. Model loading and generation are blocking, so
//! they run on `spawn_blocking` threads and never stall the async runtime.
//!
//! Licensing: Sonovia is GPL-3.0-or-later. `sherpa-onnx` links `espeak-ng`
//! statically, and the models add their own terms (`es_MX-claude-high` is
//! Apache-2.0 and `en_US-libritts_r-medium` is CC BY 4.0, both with
//! attribution). See `THIRD_PARTY_LICENSES.md` in the repository root.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use mp3lame_encoder::{Bitrate, Builder, FlushNoGap, MonoPcm, Quality};
use sherpa_onnx::{
    GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsModelConfig,
    OfflineTtsVitsModelConfig,
};
use sonovia_domain::{
    AudioFormat, AudioOutput, BoundaryEvent, BoundaryKind, Language, TtsEngine, TtsError,
    TtsOptions, TtsResult, VoiceId,
};

/// Sampling rate of the local VITS models.
pub const SAMPLE_RATE: u32 = 22_050;
/// Bitrate of the MP3 fragments produced by this engine.
pub const BITRATE_KBPS: u32 = 96;
/// Threads given to the model, measured as the best trade-off on the target
/// hardware: four threads barely improve on two and burn more CPU.
pub const DEFAULT_THREADS: u16 = 2;
/// Hard cap for one fragment. A 1 200-character fragment takes ~13–20 s.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(180);
/// File name of the VITS model inside each voice directory.
pub const MODEL_FILE: &str = "model.onnx";
/// File name of the token table inside each voice directory.
pub const TOKENS_FILE: &str = "tokens.txt";
/// Directory with the espeak-ng data inside each voice directory.
pub const DATA_DIR: &str = "espeak-ng-data";

const MIN_THREADS: u16 = 1;
const MAX_THREADS: u16 = 8;
const MIN_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_TIMEOUT: Duration = Duration::from_secs(600);

/// One voice and the files needed to load it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalVoice {
    /// Voice name callers must pass in [`TtsOptions::voice`].
    pub voice: VoiceId,
    /// VITS model.
    pub model: PathBuf,
    /// Token table that matches the model.
    pub tokens: PathBuf,
    /// Directory holding the espeak-ng data used by the model's frontend.
    pub data_dir: PathBuf,
}

impl LocalVoice {
    /// Builds a voice from explicit paths.
    pub fn new(
        voice: VoiceId,
        model: impl Into<PathBuf>,
        tokens: impl Into<PathBuf>,
        data_dir: impl Into<PathBuf>,
    ) -> Self {
        Self {
            voice,
            model: model.into(),
            tokens: tokens.into(),
            data_dir: data_dir.into(),
        }
    }

    /// Builds a voice from a directory with the packaged layout:
    /// `model.onnx`, `tokens.txt` and `espeak-ng-data/`.
    pub fn from_directory(voice: VoiceId, directory: impl AsRef<Path>) -> Self {
        let directory = directory.as_ref();
        Self::new(
            voice,
            directory.join(MODEL_FILE),
            directory.join(TOKENS_FILE),
            directory.join(DATA_DIR),
        )
    }

    /// Files that must exist before the model can be loaded.
    fn files(&self) -> [&Path; 3] {
        [&self.model, &self.tokens, &self.data_dir]
    }

    /// Files this voice needs but that are not on disk.
    pub fn missing_files(&self) -> Vec<PathBuf> {
        self.files()
            .into_iter()
            .filter(|path| !path.exists())
            .map(Path::to_path_buf)
            .collect()
    }
}

/// Voice names and engine limits.
///
/// The two voice names are part of the contract: the application asks for one
/// of them and any other name is rejected, so a typo cannot silently read the
/// text with the wrong voice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalConfig {
    /// Spanish voice and its model.
    pub spanish: LocalVoice,
    /// English voice and its model.
    pub english: LocalVoice,
    /// Threads used by the model.
    pub num_threads: u16,
    /// Hard cap for one synthesis call.
    pub request_timeout: Duration,
}

impl LocalConfig {
    /// Default Spanish voice.
    pub fn spanish_voice() -> VoiceId {
        VoiceId::new("es_MX-claude-high").expect("the built-in voice name is valid")
    }

    /// Default English voice.
    pub fn english_voice() -> VoiceId {
        VoiceId::new("en_US-libritts_r-medium").expect("the built-in voice name is valid")
    }

    /// Builds the configuration for a directory that holds one subdirectory
    /// per voice, named after the voice.
    pub fn with_model_root(root: impl AsRef<Path>) -> Self {
        let root = root.as_ref();
        let spanish = Self::spanish_voice();
        let english = Self::english_voice();
        Self {
            spanish: LocalVoice::from_directory(spanish.clone(), root.join(spanish.as_str())),
            english: LocalVoice::from_directory(english.clone(), root.join(english.as_str())),
            num_threads: DEFAULT_THREADS,
            request_timeout: DEFAULT_TIMEOUT,
        }
    }

    /// Builds the configuration from two explicit voices.
    pub fn new(spanish: LocalVoice, english: LocalVoice) -> Self {
        Self {
            spanish,
            english,
            num_threads: DEFAULT_THREADS,
            request_timeout: DEFAULT_TIMEOUT,
        }
    }

    /// Validates the static configuration.
    ///
    /// # Errors
    ///
    /// Returns [`TtsError::InvalidConfig`] for an unsupported thread count, a
    /// timeout outside its safe range, repeated voices, empty paths or files
    /// that are not UTF-8, which the native library cannot open.
    pub fn validate(&self) -> TtsResult<()> {
        if !(MIN_THREADS..=MAX_THREADS).contains(&self.num_threads) {
            return Err(TtsError::InvalidConfig {
                field: "threads",
                reason: format!("must be between {MIN_THREADS} and {MAX_THREADS}"),
            });
        }
        if self.request_timeout < MIN_TIMEOUT || self.request_timeout > MAX_TIMEOUT {
            return Err(TtsError::InvalidConfig {
                field: "request_timeout",
                reason: format!("must be between {MIN_TIMEOUT:?} and {MAX_TIMEOUT:?}"),
            });
        }
        if self.spanish.voice == self.english.voice {
            return Err(TtsError::InvalidConfig {
                field: "voice",
                reason: "the Spanish and English voices must differ".to_owned(),
            });
        }
        for voice in [&self.spanish, &self.english] {
            for path in voice.files() {
                if path.as_os_str().is_empty() {
                    return Err(TtsError::InvalidConfig {
                        field: "model",
                        reason: format!("the {} voice has an empty path", voice.voice),
                    });
                }
                if path.to_str().is_none() {
                    return Err(TtsError::InvalidConfig {
                        field: "model",
                        reason: format!("the {} voice has a non UTF-8 path", voice.voice),
                    });
                }
            }
        }
        Ok(())
    }

    /// Resolves a requested voice to its model.
    fn resolve(&self, voice: &VoiceId) -> TtsResult<&LocalVoice> {
        if *voice == self.spanish.voice {
            return Ok(&self.spanish);
        }
        if *voice == self.english.voice {
            return Ok(&self.english);
        }
        Err(TtsError::InvalidConfig {
            field: "voice",
            reason: format!(
                "the offline engine has no model for {voice}; expected {} or {}",
                self.spanish.voice, self.english.voice
            ),
        })
    }

    /// Files that are missing across both voices.
    pub fn missing_files(&self) -> Vec<PathBuf> {
        let mut missing = self.spanish.missing_files();
        missing.extend(self.english.missing_files());
        missing
    }

    /// Whether every file the two voices need is on disk.
    pub fn is_available(&self) -> bool {
        self.missing_files().is_empty()
    }

    /// Fails when a voice is missing a model file, naming what is missing.
    ///
    /// The desktop checks this when the user selects the offline engine, so
    /// the switch fails before the choice is persisted; synthesis checks again
    /// because a model can disappear after the engine is built.
    ///
    /// # Errors
    ///
    /// Returns [`TtsError::LocalModelUnavailable`] for the first voice with a
    /// missing file.
    pub fn require_available(&self) -> TtsResult<()> {
        for voice in [&self.spanish, &self.english] {
            let missing = voice.missing_files();
            if missing.is_empty() {
                continue;
            }
            let first = missing.first().expect("a non-empty list has a first item");
            let reason = if missing.len() == 1 {
                format!("missing {}", first.display())
            } else {
                format!(
                    "missing {} and {} more file(s)",
                    first.display(),
                    missing.len() - 1
                )
            };
            return Err(unavailable(&voice.voice, reason));
        }
        Ok(())
    }
}

/// A loaded model. Dropped before the next one is created.
struct Model {
    engine: OfflineTts,
}

impl Model {
    fn load(voice: &LocalVoice, threads: u16) -> TtsResult<Self> {
        if let Some(path) = voice.missing_files().into_iter().next() {
            return Err(unavailable(
                &voice.voice,
                format!("missing {}", path.display()),
            ));
        }

        let config = OfflineTtsConfig {
            model: OfflineTtsModelConfig {
                vits: OfflineTtsVitsModelConfig {
                    model: Some(voice.model.display().to_string()),
                    tokens: Some(voice.tokens.display().to_string()),
                    data_dir: Some(voice.data_dir.display().to_string()),
                    noise_scale: 0.667,
                    noise_scale_w: 0.8,
                    length_scale: 1.0,
                    ..Default::default()
                },
                num_threads: i32::from(threads),
                provider: Some("cpu".to_owned()),
                debug: false,
                ..Default::default()
            },
            max_num_sentences: 1,
            ..Default::default()
        };

        let engine = OfflineTts::create(&config).ok_or_else(|| {
            unavailable(
                &voice.voice,
                format!("sherpa-onnx could not load {}", voice.model.display()),
            )
        })?;
        Ok(Self { engine })
    }
}

struct Loaded<T> {
    voice: VoiceId,
    handle: T,
}

/// Keeps one loaded model and swaps it when the requested voice changes.
struct ModelSlot<T> {
    loaded: Option<Loaded<T>>,
}

impl<T> Default for ModelSlot<T> {
    fn default() -> Self {
        Self { loaded: None }
    }
}

impl<T> ModelSlot<T> {
    /// Returns the model for `voice`, loading it with `load` when the loaded
    /// model belongs to another voice.
    ///
    /// The previous model is dropped before `load` runs, so the process never
    /// holds two models at once.
    fn get_or_load(
        &mut self,
        voice: &VoiceId,
        load: impl FnOnce() -> TtsResult<T>,
    ) -> TtsResult<&T> {
        let matches = self
            .loaded
            .as_ref()
            .is_some_and(|loaded| loaded.voice == *voice);
        if !matches {
            self.loaded = None;
            let handle = load()?;
            self.loaded = Some(Loaded {
                voice: voice.clone(),
                handle,
            });
        }
        Ok(&self
            .loaded
            .as_ref()
            .expect("the model was just stored")
            .handle)
    }

    /// Voice of the model in memory, if any.
    fn loaded_voice(&self) -> Option<&VoiceId> {
        self.loaded.as_ref().map(|loaded| &loaded.voice)
    }
}

struct Shared {
    config: LocalConfig,
    slot: Mutex<ModelSlot<Model>>,
}

/// Offline TTS engine that runs the VITS models on the CPU.
///
/// Construction validates the configuration and never touches the models: the
/// first synthesis loads the model it needs. Cloning is cheap because the
/// loaded model is shared.
#[derive(Clone)]
pub struct LocalTtsEngine {
    shared: Arc<Shared>,
}

impl LocalTtsEngine {
    /// Creates the engine.
    ///
    /// # Errors
    ///
    /// Returns [`TtsError::InvalidConfig`] when the configuration is outside
    /// its safe range. Missing models are not an error here: they are reported
    /// by [`Self::missing_files`] and by the first synthesis.
    pub fn new(config: LocalConfig) -> TtsResult<Self> {
        config.validate()?;
        Ok(Self {
            shared: Arc::new(Shared {
                config,
                slot: Mutex::new(ModelSlot::default()),
            }),
        })
    }

    /// Configuration in use.
    pub fn config(&self) -> &LocalConfig {
        &self.shared.config
    }

    /// Files the configured voices need but that are not on disk.
    pub fn missing_files(&self) -> Vec<PathBuf> {
        self.shared.config.missing_files()
    }

    /// Whether every model file is on disk.
    pub fn is_available(&self) -> bool {
        self.shared.config.is_available()
    }

    /// Voice currently loaded, if any.
    pub fn loaded_voice(&self) -> Option<VoiceId> {
        self.shared
            .slot
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .loaded_voice()
            .cloned()
    }

    fn render_blocking(&self, voice: &LocalVoice, text: &str) -> TtsResult<AudioOutput> {
        let mut slot = self
            .shared
            .slot
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let model = slot.get_or_load(&voice.voice, || {
            Model::load(voice, self.shared.config.num_threads)
        })?;

        let audio = model
            .engine
            .generate_with_config(
                text,
                &GenerationConfig::default(),
                None::<fn(&[f32], f32) -> bool>,
            )
            .ok_or_else(|| TtsError::Synthesis("sherpa-onnx did not return audio".to_owned()))?;

        let samples = audio.samples();
        let sample_rate = audio.sample_rate();
        if samples.is_empty() {
            return Err(TtsError::Synthesis(
                "the offline engine produced no samples".to_owned(),
            ));
        }
        if sample_rate <= 0 {
            return Err(TtsError::Synthesis(
                "the offline engine reported an invalid sampling rate".to_owned(),
            ));
        }
        let sample_rate = sample_rate as u32;

        Ok(AudioOutput {
            audio: encode_mp3(samples, sample_rate)?,
            // The model has no word timings. One boundary covers the fragment,
            // which is what the metadata needs to know the real duration.
            boundaries: vec![BoundaryEvent {
                kind: BoundaryKind::Sentence,
                offset: Duration::ZERO,
                duration: pcm_duration(samples.len(), sample_rate),
                text: text.to_owned(),
            }],
        })
    }
}

#[async_trait]
impl TtsEngine for LocalTtsEngine {
    async fn synthesize(&self, text: &str, options: &TtsOptions) -> TtsResult<AudioOutput> {
        let text = text.trim();
        if text.is_empty() {
            return Err(TtsError::EmptyText);
        }
        if text.contains('\0') {
            return Err(TtsError::InvalidConfig {
                field: "text",
                reason: "must not contain NUL characters".to_owned(),
            });
        }
        options.validate()?;
        if options.format != AudioFormat::Mp3Local {
            return Err(TtsError::InvalidConfig {
                field: "format",
                reason: format!(
                    "the offline engine produces {}, got {}",
                    AudioFormat::Mp3Local.config_name(),
                    options.format.config_name()
                ),
            });
        }
        ensure_neutral_prosody(options)?;

        let voice = self.shared.config.resolve(&options.voice)?.clone();
        let text = text.to_owned();
        let engine = self.clone();
        let timeout = self.shared.config.request_timeout;
        let worker = tokio::task::spawn_blocking(move || engine.render_blocking(&voice, &text));

        match tokio::time::timeout(timeout, worker).await {
            Ok(Ok(result)) => result,
            Ok(Err(error)) => Err(TtsError::Synthesis(format!(
                "the offline worker stopped: {error}"
            ))),
            Err(_) => Err(TtsError::Timeout(timeout)),
        }
    }

    fn engine_name(&self) -> &'static str {
        "local"
    }

    fn supported_languages(&self) -> &'static [Language] {
        &[Language::Spanish, Language::English]
    }
}

/// The VITS models have no prosody controls, so a non-neutral request is
/// rejected instead of quietly read at the default speed.
fn ensure_neutral_prosody(options: &TtsOptions) -> TtsResult<()> {
    for (field, value) in [
        ("rate", options.rate.as_str()),
        ("volume", options.volume.as_str()),
        ("pitch", options.pitch.as_str()),
    ] {
        let neutral = if field == "pitch" { "+0Hz" } else { "+0%" };
        if value != neutral {
            return Err(TtsError::InvalidConfig {
                field,
                reason: format!("the offline engine only supports {neutral}"),
            });
        }
    }
    Ok(())
}

fn unavailable(voice: &VoiceId, reason: String) -> TtsError {
    TtsError::LocalModelUnavailable {
        voice: voice.as_str().to_owned(),
        reason,
    }
}

/// Encodes mono PCM samples as a constant-bitrate MP3 fragment.
///
/// Returns an error instead of an empty file when there is nothing to encode,
/// so a silent model failure cannot be stored as valid audio.
fn encode_mp3(samples: &[f32], sample_rate: u32) -> TtsResult<Vec<u8>> {
    if samples.is_empty() {
        return Err(TtsError::Synthesis(
            "cannot encode an empty audio buffer".to_owned(),
        ));
    }
    if sample_rate == 0 {
        return Err(TtsError::Synthesis(
            "cannot encode audio with a zero sampling rate".to_owned(),
        ));
    }

    let mut encoder = Builder::new()
        .ok_or_else(|| lame("creating the encoder"))?
        .with_num_channels(1)
        .map_err(|error| lame(format!("{error:?}")))?
        .with_sample_rate(sample_rate)
        .map_err(|error| lame(format!("{error:?}")))?
        .with_brate(Bitrate::Kbps96)
        .map_err(|error| lame(format!("{error:?}")))?
        .with_quality(Quality::Best)
        .map_err(|error| lame(format!("{error:?}")))?
        .with_to_write_vbr_tag(false)
        .map_err(|error| lame(format!("{error:?}")))?
        .build()
        .map_err(|error| lame(format!("{error:?}")))?;

    let mut output = Vec::with_capacity(mp3lame_encoder::max_required_buffer_size(samples.len()));
    encoder
        .encode_to_vec(MonoPcm(samples), &mut output)
        .map_err(|error| lame(format!("{error:?}")))?;
    encoder
        .flush_to_vec::<FlushNoGap>(&mut output)
        .map_err(|error| lame(format!("{error:?}")))?;

    if output.is_empty() {
        return Err(TtsError::Synthesis(
            "the MP3 encoder produced no data".to_owned(),
        ));
    }
    Ok(output)
}

fn lame(context: impl std::fmt::Display) -> TtsError {
    TtsError::Synthesis(format!("the MP3 encoder failed: {context}"))
}

/// Duration of `samples` PCM samples, rounded down to whole nanoseconds.
fn pcm_duration(samples: usize, sample_rate: u32) -> Duration {
    if sample_rate == 0 {
        return Duration::ZERO;
    }
    Duration::from_nanos((samples as u64).saturating_mul(1_000_000_000) / u64::from(sample_rate))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn voice(name: &str) -> VoiceId {
        VoiceId::new(name).expect("valid voice name")
    }

    fn config(root: &str) -> LocalConfig {
        LocalConfig::with_model_root(root)
    }

    fn local_options(voice: VoiceId) -> TtsOptions {
        let mut options = TtsOptions::new(voice);
        options.format = AudioFormat::Mp3Local;
        options
    }
    fn missing_root() -> &'static str {
        // A path that cannot exist keeps these tests independent of the host.
        "/nonexistent/sonovia-local-models"
    }

    #[test]
    fn defaults_are_safe() {
        config("/models").validate().expect("valid defaults");
        assert_eq!(config("/models").num_threads, 2);
        assert_eq!(config("/models").request_timeout, DEFAULT_TIMEOUT);
        assert_eq!(
            config("/models").spanish.voice.as_str(),
            "es_MX-claude-high"
        );
        assert_eq!(
            config("/models").english.voice.as_str(),
            "en_US-libritts_r-medium"
        );
    }

    #[test]
    fn rejects_unsafe_configuration() {
        let mut invalid = config("/models");
        invalid.num_threads = 0;
        assert!(matches!(
            invalid.validate(),
            Err(TtsError::InvalidConfig {
                field: "threads",
                ..
            })
        ));

        let mut invalid = config("/models");
        invalid.num_threads = 9;
        assert!(invalid.validate().is_err());

        let mut invalid = config("/models");
        invalid.request_timeout = Duration::from_secs(1);
        assert!(matches!(
            invalid.validate(),
            Err(TtsError::InvalidConfig {
                field: "request_timeout",
                ..
            })
        ));

        let mut invalid = config("/models");
        invalid.english.voice = invalid.spanish.voice.clone();
        assert!(matches!(
            invalid.validate(),
            Err(TtsError::InvalidConfig { field: "voice", .. })
        ));

        let mut invalid = config("/models");
        invalid.spanish.tokens = PathBuf::new();
        assert!(matches!(
            invalid.validate(),
            Err(TtsError::InvalidConfig { field: "model", .. })
        ));
    }

    #[test]
    fn reports_missing_model_files() {
        let config = config(missing_root());
        assert!(!config.is_available());
        assert_eq!(config.missing_files().len(), 6);
        assert!(!LocalTtsEngine::new(config)
            .expect("valid config")
            .is_available());
    }

    #[test]
    fn require_available_names_the_first_missing_voice_file() {
        let error = config(missing_root())
            .require_available()
            .expect_err("no models on disk");
        assert_eq!(error.code(), "E_LOCAL_MODEL");
        match error {
            TtsError::LocalModelUnavailable { voice, reason } => {
                assert_eq!(voice, "es_MX-claude-high");
                assert!(reason.contains("model.onnx"), "{reason}");
                assert!(reason.contains("2 more file(s)"), "{reason}");
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn require_available_accepts_a_complete_voice_layout() {
        let directory = tempfile::tempdir().expect("temp dir");
        for name in ["es_MX-claude-high", "en_US-libritts_r-medium"] {
            let voice_dir = directory.path().join(name);
            std::fs::create_dir_all(voice_dir.join("espeak-ng-data")).expect("data dir");
            std::fs::write(voice_dir.join("model.onnx"), b"model").expect("model");
            std::fs::write(voice_dir.join("tokens.txt"), b"tokens").expect("tokens");
        }

        LocalConfig::with_model_root(directory.path())
            .require_available()
            .expect("every file exists");
    }

    #[test]
    fn resolves_the_two_configured_voices() {
        let config = config("/models");
        assert_eq!(
            config
                .resolve(&config.spanish.voice)
                .expect("spanish")
                .voice,
            config.spanish.voice
        );
        assert_eq!(
            config
                .resolve(&config.english.voice)
                .expect("english")
                .voice,
            config.english.voice
        );
        assert!(config.resolve(&voice("es-MX-DaliaNeural")).is_err());
    }

    #[test]
    fn slot_loads_lazily_and_once_per_voice() {
        let mut slot = ModelSlot::<u8>::default();
        let loads = Cell::new(0);
        let load = |value| {
            loads.set(loads.get() + 1);
            Ok(value)
        };

        assert!(slot.loaded_voice().is_none());
        assert_eq!(
            slot.get_or_load(&voice("es"), || load(1))
                .copied()
                .expect("first load"),
            1
        );
        assert_eq!(
            slot.get_or_load(&voice("es"), || load(2))
                .copied()
                .expect("second load"),
            1,
            "the second call returns the model loaded by the first one"
        );
        assert_eq!(loads.get(), 1, "the loaded model is reused");
        assert_eq!(slot.loaded_voice(), Some(&voice("es")));
    }

    #[test]
    fn slot_releases_the_previous_model_before_loading_the_next() {
        struct Probe {
            live: Arc<AtomicUsize>,
        }
        impl Drop for Probe {
            fn drop(&mut self) {
                self.live.fetch_sub(1, Ordering::SeqCst);
            }
        }

        let live = Arc::new(AtomicUsize::new(0));
        let mut slot = ModelSlot::<Probe>::default();
        let load = |live: &Arc<AtomicUsize>| {
            assert_eq!(
                live.load(Ordering::SeqCst),
                0,
                "the previous model must be dropped first"
            );
            live.fetch_add(1, Ordering::SeqCst);
            Ok(Probe { live: live.clone() })
        };

        slot.get_or_load(&voice("es"), || load(&live))
            .expect("spanish model");
        assert_eq!(live.load(Ordering::SeqCst), 1);
        slot.get_or_load(&voice("en"), || load(&live))
            .expect("english model");
        assert_eq!(live.load(Ordering::SeqCst), 1);
        assert_eq!(slot.loaded_voice(), Some(&voice("en")));
    }

    #[test]
    fn slot_stays_empty_when_loading_fails() {
        let mut slot = ModelSlot::<u8>::default();
        let error = slot
            .get_or_load(&voice("es"), || Err(TtsError::Synthesis("boom".to_owned())))
            .expect_err("the load fails");
        assert!(matches!(error, TtsError::Synthesis(_)));
        assert!(slot.loaded_voice().is_none());
    }

    #[tokio::test]
    async fn rejects_an_unknown_voice_without_loading_anything() {
        let engine = LocalTtsEngine::new(config(missing_root())).expect("valid config");
        let error = engine
            .synthesize("Hola.", &local_options(voice("es-MX-DaliaNeural")))
            .await
            .expect_err("unknown voice");
        assert!(matches!(
            error,
            TtsError::InvalidConfig { field: "voice", .. }
        ));
        assert!(engine.loaded_voice().is_none());
    }

    #[tokio::test]
    async fn missing_models_have_their_own_error_code() {
        let engine = LocalTtsEngine::new(config(missing_root())).expect("valid config");
        let spanish = engine.config().spanish.voice.clone();
        let error = engine
            .synthesize("Hola.", &local_options(spanish))
            .await
            .expect_err("missing model");
        assert_eq!(error.code(), "E_LOCAL_MODEL");
        assert!(matches!(error, TtsError::LocalModelUnavailable { .. }));
        assert!(engine.loaded_voice().is_none());
    }

    #[tokio::test]
    async fn rejects_empty_text_and_nul_bytes() {
        let engine = LocalTtsEngine::new(config(missing_root())).expect("valid config");
        let options = local_options(engine.config().spanish.voice.clone());
        assert!(matches!(
            engine.synthesize("   ", &options).await,
            Err(TtsError::EmptyText)
        ));
        assert!(matches!(
            engine.synthesize("Hola\0mundo", &options).await,
            Err(TtsError::InvalidConfig { field: "text", .. })
        ));
        assert!(engine.loaded_voice().is_none());
    }

    #[tokio::test]
    async fn rejects_formats_the_offline_engine_cannot_produce() {
        let engine = LocalTtsEngine::new(config(missing_root())).expect("valid config");
        let mut options = local_options(engine.config().spanish.voice.clone());
        options.format = AudioFormat::Mp3Balanced;
        assert!(matches!(
            engine.synthesize("Hola.", &options).await,
            Err(TtsError::InvalidConfig {
                field: "format",
                ..
            })
        ));
    }

    #[tokio::test]
    async fn rejects_prosody_it_cannot_honour() {
        let engine = LocalTtsEngine::new(config(missing_root())).expect("valid config");
        let mut options = local_options(engine.config().spanish.voice.clone());
        options.rate = "+50%".to_owned();
        assert!(matches!(
            engine.synthesize("Hola.", &options).await,
            Err(TtsError::InvalidConfig { field: "rate", .. })
        ));

        let mut options = local_options(engine.config().spanish.voice.clone());
        options.pitch = "+10Hz".to_owned();
        assert!(matches!(
            engine.synthesize("Hola.", &options).await,
            Err(TtsError::InvalidConfig { field: "pitch", .. })
        ));
    }

    #[test]
    fn exposes_engine_metadata() {
        let engine = LocalTtsEngine::new(config("/models")).expect("valid config");
        assert_eq!(engine.engine_name(), "local");
        assert_eq!(
            engine.supported_languages(),
            [Language::Spanish, Language::English]
        );
    }

    #[test]
    fn encoder_rejects_an_empty_buffer() {
        assert!(matches!(
            encode_mp3(&[], SAMPLE_RATE),
            Err(TtsError::Synthesis(_))
        ));
        assert!(matches!(encode_mp3(&[0.0], 0), Err(TtsError::Synthesis(_))));
    }

    #[test]
    fn encoder_writes_a_constant_bitrate_mpeg2_mono_stream() {
        let samples: Vec<f32> = (0..SAMPLE_RATE)
            .map(|index| {
                let seconds = index as f32 / SAMPLE_RATE as f32;
                (2.0 * std::f32::consts::PI * 440.0 * seconds).sin() * 0.2
            })
            .collect();
        let mp3 = encode_mp3(&samples, SAMPLE_RATE).expect("encode");

        assert_eq!(mp3[0], 0xFF);
        assert_eq!(mp3[1] & 0xE0, 0xE0, "MPEG frame sync");
        assert_eq!((mp3[1] >> 3) & 0b11, 0b10, "MPEG-2");
        assert_eq!((mp3[1] >> 1) & 0b11, 0b01, "layer III");
        assert_eq!((mp3[2] >> 4) & 0b1111, 10, "96 kbps in the MPEG-2 table");
        assert_eq!((mp3[2] >> 2) & 0b11, 0, "22 050 Hz");
        assert_eq!(mp3[3] >> 6, 0b11, "mono");
        assert_eq!(mp3.len(), 11_598, "one second at 96 kbps");
    }

    #[test]
    fn pcm_duration_uses_the_sample_count() {
        assert_eq!(
            pcm_duration(SAMPLE_RATE as usize, SAMPLE_RATE),
            Duration::from_secs(1)
        );
        assert_eq!(
            pcm_duration((SAMPLE_RATE / 2) as usize, SAMPLE_RATE),
            Duration::from_millis(500)
        );
        assert_eq!(
            pcm_duration(1, SAMPLE_RATE),
            Duration::from_nanos(45_351),
            "one sample at 22 050 Hz"
        );
        assert_eq!(pcm_duration(10, 0), Duration::ZERO);
    }
}
