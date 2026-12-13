//! Configuration loading with explicit precedence:
//! CLI flags > `SONOVIA_*` environment variables > `sonovia.toml` > defaults.
//!
//! Every layer produces the same [`CliOverrides`] shape and a single
//! [`apply`] function mutates the settings. That keeps precedence obvious and
//! avoids three copies of the same parsing code.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use sonovia_application::{LanguageChoice, SynthesisConfig};
use sonovia_domain::{
    AudioFormat, BoundaryKind, EngineChoice, TextProfile, TtsError, TtsResult, VoiceId,
};
use sonovia_tts::{EdgeConfig, RetryConfig};

/// File read from the working directory when `--config` is not provided.
pub const DEFAULT_CONFIG_FILE: &str = "sonovia.toml";

/// Fully resolved settings for one synthesis run.
#[derive(Debug, Clone, PartialEq)]
pub struct TtsSettings {
    /// Engine that will synthesize the audio.
    pub engine: EngineChoice,
    /// Directory that holds the offline voices, when the engine is local.
    pub local_models: Option<PathBuf>,
    /// Normalization profile.
    pub profile: TextProfile,
    /// Automatic or forced language.
    pub language: LanguageChoice,
    /// Voice for Spanish text.
    pub spanish_voice: VoiceId,
    /// Voice for English text.
    pub english_voice: VoiceId,
    /// MP3 quality profile.
    pub format: AudioFormat,
    /// Edge prosody rate, for example `+0%`.
    pub rate: String,
    /// Edge prosody pitch, for example `+0Hz`.
    pub pitch: String,
    /// Edge prosody volume, for example `+0%`.
    pub volume: String,
    /// Boundary granularity requested from the engine.
    pub boundary: BoundaryKind,
    /// TCP/TLS connection timeout.
    pub connect_timeout: Duration,
    /// Per-message receive timeout.
    pub receive_timeout: Duration,
    /// Hard cap for one synthesis request.
    pub request_timeout: Duration,
    /// Retries after the first failed attempt.
    pub retries: u32,
    /// Delay before the first retry.
    pub retry_delay: Duration,
    /// English-word ratio above which the English voice is used.
    pub english_ratio_threshold: f64,
    /// Hard limit for normalized input characters.
    pub max_text_chars: usize,
}

impl Default for TtsSettings {
    fn default() -> Self {
        Self {
            engine: EngineChoice::Edge,
            local_models: None,
            profile: TextProfile::Book,
            language: LanguageChoice::Auto,
            spanish_voice: VoiceId::spanish_default(),
            english_voice: VoiceId::english_default(),
            format: AudioFormat::default(),
            rate: "+0%".to_owned(),
            pitch: "+0Hz".to_owned(),
            volume: "+0%".to_owned(),
            boundary: BoundaryKind::Sentence,
            connect_timeout: Duration::from_secs(10),
            receive_timeout: Duration::from_secs(60),
            request_timeout: Duration::from_secs(120),
            retries: 2,
            retry_delay: Duration::from_millis(500),
            english_ratio_threshold: 0.5,
            max_text_chars: 200_000,
        }
    }
}

impl TtsSettings {
    /// Validates every setting before any network request.
    ///
    /// # Errors
    ///
    /// Returns [`TtsError::InvalidConfig`] for out-of-range or malformed values.
    pub fn validate(&self) -> TtsResult<()> {
        self.synthesis_config().validate()?;
        self.edge_config().validate()?;
        self.retry_config().validate()
    }

    /// Builds the application-level configuration.
    pub fn synthesis_config(&self) -> SynthesisConfig {
        SynthesisConfig {
            engine: self.engine,
            profile: self.profile,
            language: self.language,
            spanish_voice: self.spanish_voice.clone(),
            english_voice: self.english_voice.clone(),
            format: self.format,
            rate: self.rate.clone(),
            pitch: self.pitch.clone(),
            volume: self.volume.clone(),
            boundary: self.boundary,
            english_ratio_threshold: self.english_ratio_threshold,
            max_text_chars: self.max_text_chars,
        }
    }

    /// Builds the Edge adapter timeouts.
    pub fn edge_config(&self) -> EdgeConfig {
        EdgeConfig {
            connect_timeout: self.connect_timeout,
            receive_timeout: self.receive_timeout,
            request_timeout: self.request_timeout,
        }
    }

    /// Builds the retry policy. The backoff cap is four times the initial
    /// delay, which keeps a small configured delay from growing unbounded.
    pub fn retry_config(&self) -> RetryConfig {
        RetryConfig {
            max_retries: self.retries,
            initial_delay: self.retry_delay,
            max_delay: self.retry_delay.saturating_mul(4),
        }
    }
}

/// Input and output paths for one run. `None` means stdin or stdout.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JobPaths {
    /// Text file to read. `None` reads standard input.
    pub input: Option<PathBuf>,
    /// Audio file to write. `None` writes to standard output.
    pub audio_out: Option<PathBuf>,
    /// Metadata JSON file to write. `None` skips metadata output.
    pub metadata_out: Option<PathBuf>,
}

/// A resolved synthesis job.
#[derive(Debug, Clone, PartialEq)]
pub struct TtsJob {
    /// Where to read and write.
    pub paths: JobPaths,
    /// Validated synthesis settings.
    pub settings: TtsSettings,
}

/// Uniform override shape shared by the CLI, the environment and the TOML file.
///
/// Numeric fields are already parsed, so applying a layer cannot fail on type
/// conversion; only semantic validation happens afterwards.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CliOverrides {
    /// Engine name: `edge` or `local`.
    pub engine: Option<String>,
    /// Directory that holds the offline voices.
    pub local_models: Option<PathBuf>,
    /// Text profile name.
    pub profile: Option<String>,
    /// Language choice name.
    pub language: Option<String>,
    /// Spanish voice name.
    pub spanish_voice: Option<String>,
    /// English voice name.
    pub english_voice: Option<String>,
    /// Audio format name.
    pub format: Option<String>,
    /// Prosody rate.
    pub rate: Option<String>,
    /// Prosody pitch.
    pub pitch: Option<String>,
    /// Prosody volume.
    pub volume: Option<String>,
    /// Boundary granularity.
    pub boundary: Option<String>,
    /// Connection timeout in milliseconds.
    pub connect_timeout_ms: Option<u64>,
    /// Receive timeout in milliseconds.
    pub receive_timeout_ms: Option<u64>,
    /// Request timeout in milliseconds.
    pub request_timeout_ms: Option<u64>,
    /// Retry count.
    pub retries: Option<u32>,
    /// First retry delay in milliseconds.
    pub retry_delay_ms: Option<u64>,
    /// English ratio threshold.
    pub english_ratio_threshold: Option<f64>,
    /// Maximum normalized characters.
    pub max_text_chars: Option<usize>,
}

/// Resolves configuration using the process environment.
///
/// # Errors
///
/// Returns [`TtsError::InvalidConfig`] when the file, the environment or the
/// overrides contain an invalid value, and [`TtsError::Io`] when an explicit
/// config file cannot be read.
pub fn resolve(cli: CliOverrides, config_path: Option<PathBuf>) -> TtsResult<TtsSettings> {
    resolve_with_env(cli, config_path, |name| env::var(name).ok())
}

/// Resolves configuration with an injectable environment lookup.
///
/// This exists so tests can exercise precedence without mutating process-wide
/// variables, which would race with parallel tests.
///
/// # Errors
///
/// Same as [`resolve`].
pub fn resolve_with_env<F>(
    cli: CliOverrides,
    config_path: Option<PathBuf>,
    env_lookup: F,
) -> TtsResult<TtsSettings>
where
    F: Fn(&str) -> Option<String>,
{
    let mut settings = TtsSettings::default();

    if let Some(path) = config_path {
        let file = read_file_overrides(&path)?;
        apply(&mut settings, file)?;
    }

    let from_env = env_overrides(env_lookup)?;
    apply(&mut settings, from_env)?;
    apply(&mut settings, cli)?;

    settings.validate()?;
    Ok(settings)
}

/// Resolves `--config`. An explicit path must exist; otherwise
/// `sonovia.toml` is used only when present in the working directory.
///
/// # Errors
///
/// Returns [`TtsError::InvalidConfig`] when an explicit file does not exist.
pub fn discover_config(explicit: Option<PathBuf>) -> TtsResult<Option<PathBuf>> {
    if let Some(path) = explicit {
        if !path.is_file() {
            return Err(TtsError::InvalidConfig {
                field: "config",
                reason: format!("file not found: {}", path.display()),
            });
        }
        return Ok(Some(path));
    }
    let default = PathBuf::from(DEFAULT_CONFIG_FILE);
    Ok(default.is_file().then_some(default))
}

fn apply(settings: &mut TtsSettings, overrides: CliOverrides) -> TtsResult<()> {
    if let Some(value) = overrides.engine {
        let engine = EngineChoice::parse(&value).ok_or_else(|| invalid("engine", &value))?;
        apply_engine_preset(settings, engine);
    }
    if let Some(value) = overrides.local_models {
        settings.local_models = Some(value);
    }
    if let Some(value) = overrides.profile {
        settings.profile = TextProfile::parse(&value).ok_or_else(|| invalid("profile", &value))?;
    }
    if let Some(value) = overrides.language {
        settings.language =
            LanguageChoice::parse(&value).ok_or_else(|| invalid("language", &value))?;
    }
    if let Some(value) = overrides.spanish_voice {
        settings.spanish_voice = parse_voice("voice_es", &value)?;
    }
    if let Some(value) = overrides.english_voice {
        settings.english_voice = parse_voice("voice_en", &value)?;
    }
    if let Some(value) = overrides.format {
        settings.format = AudioFormat::parse(&value).ok_or_else(|| invalid("format", &value))?;
    }
    if let Some(value) = overrides.rate {
        settings.rate = value;
    }
    if let Some(value) = overrides.pitch {
        settings.pitch = value;
    }
    if let Some(value) = overrides.volume {
        settings.volume = value;
    }
    if let Some(value) = overrides.boundary {
        settings.boundary = parse_boundary(&value)?;
    }
    if let Some(value) = overrides.connect_timeout_ms {
        settings.connect_timeout = Duration::from_millis(value);
    }
    if let Some(value) = overrides.receive_timeout_ms {
        settings.receive_timeout = Duration::from_millis(value);
    }
    if let Some(value) = overrides.request_timeout_ms {
        settings.request_timeout = Duration::from_millis(value);
    }
    if let Some(value) = overrides.retries {
        settings.retries = value;
    }
    if let Some(value) = overrides.retry_delay_ms {
        settings.retry_delay = Duration::from_millis(value);
    }
    if let Some(value) = overrides.english_ratio_threshold {
        settings.english_ratio_threshold = value;
    }
    if let Some(value) = overrides.max_text_chars {
        settings.max_text_chars = value;
    }
    Ok(())
}

/// Selects an engine and restores the settings that engine dictates.
///
/// Voices, audio profile and prosody belong to the engine, so switching
/// engines resets them before the same configuration layer applies its own
/// explicit values. A later layer that sets only `voice_es` keeps the voice,
/// and validation reports it when the engine cannot read it.
fn apply_engine_preset(settings: &mut TtsSettings, engine: EngineChoice) {
    let preset = match engine {
        EngineChoice::Edge => SynthesisConfig::default(),
        EngineChoice::Local => SynthesisConfig::offline(),
    };
    settings.engine = engine;
    settings.spanish_voice = preset.spanish_voice;
    settings.english_voice = preset.english_voice;
    settings.format = preset.format;
    settings.rate = preset.rate;
    settings.pitch = preset.pitch;
    settings.volume = preset.volume;
}

fn parse_voice(field: &'static str, value: &str) -> TtsResult<VoiceId> {
    VoiceId::new(value).map_err(|error| TtsError::InvalidConfig {
        field,
        reason: error.to_string(),
    })
}

fn parse_boundary(value: &str) -> TtsResult<BoundaryKind> {
    match value.trim().to_ascii_lowercase().as_str() {
        "sentence" => Ok(BoundaryKind::Sentence),
        "word" => Ok(BoundaryKind::Word),
        _ => Err(invalid("boundary", value)),
    }
}

fn invalid(field: &'static str, value: &str) -> TtsError {
    TtsError::InvalidConfig {
        field,
        reason: format!("unsupported value {value:?}"),
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileConfig {
    #[serde(default)]
    tts: TtsSection,
    #[serde(default)]
    text: TextSection,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct TtsSection {
    engine: Option<String>,
    local_models: Option<PathBuf>,
    voice_es: Option<String>,
    voice_en: Option<String>,
    format: Option<String>,
    rate: Option<String>,
    pitch: Option<String>,
    volume: Option<String>,
    boundary: Option<String>,
    connect_timeout_ms: Option<u64>,
    receive_timeout_ms: Option<u64>,
    request_timeout_ms: Option<u64>,
    retries: Option<u32>,
    retry_delay_ms: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct TextSection {
    profile: Option<String>,
    language: Option<String>,
    english_ratio_threshold: Option<f64>,
    max_text_chars: Option<usize>,
}

fn read_file_overrides(path: &Path) -> TtsResult<CliOverrides> {
    let raw = fs::read_to_string(path)?;
    let file: FileConfig = toml::from_str(&raw).map_err(|error| TtsError::InvalidConfig {
        field: "config",
        reason: format!("{}: {error}", path.display()),
    })?;
    Ok(CliOverrides {
        engine: file.tts.engine,
        local_models: file.tts.local_models,
        profile: file.text.profile,
        language: file.text.language,
        spanish_voice: file.tts.voice_es,
        english_voice: file.tts.voice_en,
        format: file.tts.format,
        rate: file.tts.rate,
        pitch: file.tts.pitch,
        volume: file.tts.volume,
        boundary: file.tts.boundary,
        connect_timeout_ms: file.tts.connect_timeout_ms,
        receive_timeout_ms: file.tts.receive_timeout_ms,
        request_timeout_ms: file.tts.request_timeout_ms,
        retries: file.tts.retries,
        retry_delay_ms: file.tts.retry_delay_ms,
        english_ratio_threshold: file.text.english_ratio_threshold,
        max_text_chars: file.text.max_text_chars,
    })
}

fn env_overrides<F>(lookup: F) -> TtsResult<CliOverrides>
where
    F: Fn(&str) -> Option<String>,
{
    Ok(CliOverrides {
        engine: lookup("SONOVIA_TTS_ENGINE"),
        local_models: lookup("SONOVIA_LOCAL_MODELS").map(PathBuf::from),
        profile: lookup("SONOVIA_TEXT_PROFILE"),
        language: lookup("SONOVIA_TEXT_LANGUAGE"),
        spanish_voice: lookup("SONOVIA_TTS_VOICE_ES"),
        english_voice: lookup("SONOVIA_TTS_VOICE_EN"),
        format: lookup("SONOVIA_TTS_FORMAT"),
        rate: lookup("SONOVIA_TTS_RATE"),
        pitch: lookup("SONOVIA_TTS_PITCH"),
        volume: lookup("SONOVIA_TTS_VOLUME"),
        boundary: lookup("SONOVIA_TTS_BOUNDARY"),
        connect_timeout_ms: parse_env(&lookup, "SONOVIA_TTS_CONNECT_TIMEOUT_MS")?,
        receive_timeout_ms: parse_env(&lookup, "SONOVIA_TTS_RECEIVE_TIMEOUT_MS")?,
        request_timeout_ms: parse_env(&lookup, "SONOVIA_TTS_REQUEST_TIMEOUT_MS")?,
        retries: parse_env(&lookup, "SONOVIA_TTS_RETRIES")?,
        retry_delay_ms: parse_env(&lookup, "SONOVIA_TTS_RETRY_DELAY_MS")?,
        english_ratio_threshold: parse_env(&lookup, "SONOVIA_TEXT_ENGLISH_RATIO_THRESHOLD")?,
        max_text_chars: parse_env(&lookup, "SONOVIA_TEXT_MAX_CHARS")?,
    })
}

fn parse_env<T, F>(lookup: &F, name: &'static str) -> TtsResult<Option<T>>
where
    T: std::str::FromStr,
    F: Fn(&str) -> Option<String>,
{
    let Some(raw) = lookup(name) else {
        return Ok(None);
    };
    raw.trim()
        .parse::<T>()
        .map(Some)
        .map_err(|_| TtsError::InvalidConfig {
            field: env_field(name),
            reason: format!("{name}={raw:?} is not a valid value"),
        })
}

fn env_field(name: &'static str) -> &'static str {
    match name {
        "SONOVIA_TTS_CONNECT_TIMEOUT_MS" => "connect_timeout",
        "SONOVIA_TTS_RECEIVE_TIMEOUT_MS" => "receive_timeout",
        "SONOVIA_TTS_REQUEST_TIMEOUT_MS" => "request_timeout",
        "SONOVIA_TTS_RETRIES" => "retries",
        "SONOVIA_TTS_RETRY_DELAY_MS" => "retry_delay",
        "SONOVIA_TEXT_ENGLISH_RATIO_THRESHOLD" => "english_ratio_threshold",
        "SONOVIA_TEXT_MAX_CHARS" => "max_text_chars",
        _ => "config",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_documentation() {
        let settings = resolve_with_env(CliOverrides::default(), None, |_| None)
            .expect("defaults must be valid");
        assert_eq!(settings.engine, EngineChoice::Edge);
        assert_eq!(settings.local_models, None);
        assert_eq!(settings.profile, TextProfile::Book);
        assert_eq!(settings.language, LanguageChoice::Auto);
        assert_eq!(settings.spanish_voice.as_str(), "es-MX-DaliaNeural");
        assert_eq!(
            settings.english_voice.as_str(),
            "en-US-AvaMultilingualNeural"
        );
        assert_eq!(settings.format, AudioFormat::Mp3Balanced);
        assert_eq!(settings.boundary, BoundaryKind::Sentence);
        assert_eq!(settings.request_timeout, Duration::from_secs(120));
        assert_eq!(settings.retries, 2);
        assert_eq!(settings.max_text_chars, 200_000);
    }

    #[test]
    fn cli_beats_env_beats_file() {
        let directory = test_directory("precedence");
        let path = directory.join("sonovia.toml");
        fs::write(
            &path,
            "[tts]\nrate = \"-10%\"\nformat = \"mp3-24k-48k\"\n[text]\nprofile = \"technical\"\n",
        )
        .expect("fixture config is writable");

        let environment = |name: &str| match name {
            "SONOVIA_TTS_RATE" => Some("+5%".to_owned()),
            "SONOVIA_TTS_FORMAT" => Some("mp3-48k-96k".to_owned()),
            _ => None,
        };
        let cli = CliOverrides {
            format: Some("mp3-48k-192k".to_owned()),
            ..CliOverrides::default()
        };

        let settings = resolve_with_env(cli, Some(path), environment).expect("layers are valid");
        assert_eq!(settings.rate, "+5%", "environment beats the file");
        assert_eq!(
            settings.format,
            AudioFormat::Mp3Studio,
            "CLI beats the environment"
        );
        assert_eq!(
            settings.profile,
            TextProfile::Technical,
            "the file is used when nothing overrides it"
        );
    }

    #[test]
    fn rejects_unknown_config_keys() {
        let directory = test_directory("unknown-key");
        let path = directory.join("sonovia.toml");
        fs::write(&path, "[tts]\nformatt = \"mp3-24k-96k\"\n").expect("fixture config is writable");
        let error = resolve_with_env(CliOverrides::default(), Some(path), |_| None)
            .expect_err("unknown key");
        assert!(matches!(
            error,
            TtsError::InvalidConfig {
                field: "config",
                ..
            }
        ));
    }

    #[test]
    fn rejects_unknown_profile_from_cli() {
        let cli = CliOverrides {
            profile: Some("chat".to_owned()),
            ..CliOverrides::default()
        };
        let error = resolve_with_env(cli, None, |_| None).expect_err("unknown profile");
        assert!(matches!(
            error,
            TtsError::InvalidConfig {
                field: "profile",
                ..
            }
        ));
    }

    #[test]
    fn rejects_malformed_environment_number() {
        let environment = |name: &str| match name {
            "SONOVIA_TTS_RETRIES" => Some("many".to_owned()),
            _ => None,
        };
        let error = resolve_with_env(CliOverrides::default(), None, environment)
            .expect_err("bad retries must fail");
        assert!(matches!(
            error,
            TtsError::InvalidConfig {
                field: "retries",
                ..
            }
        ));
    }

    #[test]
    fn rejects_invalid_prosody_after_layering() {
        let cli = CliOverrides {
            rate: Some("fast".to_owned()),
            ..CliOverrides::default()
        };
        let error = resolve_with_env(cli, None, |_| None).expect_err("bad rate");
        assert!(matches!(
            error,
            TtsError::InvalidConfig { field: "rate", .. }
        ));
    }

    #[test]
    fn explicit_missing_config_is_a_config_error() {
        let path = test_directory("missing").join("absent.toml");
        let error = discover_config(Some(path)).expect_err("missing file");
        assert!(matches!(
            error,
            TtsError::InvalidConfig {
                field: "config",
                ..
            }
        ));
    }

    #[test]
    fn retry_mapping_caps_the_backoff() {
        let settings = TtsSettings {
            retries: 3,
            retry_delay: Duration::from_millis(250),
            ..TtsSettings::default()
        };
        let retry = settings.retry_config();
        assert_eq!(retry.max_retries, 3);
        assert_eq!(retry.initial_delay, Duration::from_millis(250));
        assert_eq!(retry.max_delay, Duration::from_secs(1));
    }

    #[test]
    fn the_offline_engine_brings_its_own_voices_and_format() {
        let settings = resolve_with_env(
            CliOverrides {
                engine: Some("local".to_owned()),
                ..CliOverrides::default()
            },
            None,
            |_| None,
        )
        .expect("the local preset is valid");

        assert_eq!(settings.engine, EngineChoice::Local);
        assert_eq!(settings.spanish_voice, VoiceId::spanish_local());
        assert_eq!(settings.english_voice, VoiceId::english_local());
        assert_eq!(settings.format, AudioFormat::Mp3Local);
        assert_eq!(settings.rate, "+0%");
        assert_eq!(
            settings.synthesis_config().engine,
            EngineChoice::Local,
            "the application layer sees the same engine"
        );
    }

    #[test]
    fn switching_back_to_edge_restores_the_edge_defaults() {
        let directory = test_directory("engine-switch");
        let path = directory.join("sonovia.toml");
        fs::write(&path, "[tts]\nengine = \"local\"\n").expect("fixture config is writable");

        let settings = resolve_with_env(
            CliOverrides {
                engine: Some("edge".to_owned()),
                ..CliOverrides::default()
            },
            Some(path),
            |_| None,
        )
        .expect("the edge preset is valid");

        assert_eq!(settings.engine, EngineChoice::Edge);
        assert_eq!(settings.spanish_voice, VoiceId::spanish_default());
        assert_eq!(settings.format, AudioFormat::Mp3Balanced);
    }

    #[test]
    fn an_explicit_voice_that_the_offline_engine_cannot_read_is_rejected() {
        let error = resolve_with_env(
            CliOverrides {
                engine: Some("local".to_owned()),
                spanish_voice: Some("es-MX-DaliaNeural".to_owned()),
                ..CliOverrides::default()
            },
            None,
            |_| None,
        )
        .expect_err("the offline engine cannot load an Edge voice");

        assert!(matches!(
            error,
            TtsError::InvalidConfig {
                field: "voice_es",
                ..
            }
        ));
    }

    #[test]
    fn the_model_directory_comes_from_the_environment() {
        let settings = resolve_with_env(
            CliOverrides {
                engine: Some("local".to_owned()),
                ..CliOverrides::default()
            },
            None,
            |name| (name == "SONOVIA_LOCAL_MODELS").then(|| "/models".to_owned()),
        )
        .expect("the local preset is valid");
        assert_eq!(settings.local_models, Some(PathBuf::from("/models")));
    }

    #[test]
    fn an_unknown_engine_is_a_configuration_error() {
        let error = resolve_with_env(
            CliOverrides {
                engine: Some("magic".to_owned()),
                ..CliOverrides::default()
            },
            None,
            |_| None,
        )
        .expect_err("unknown engine");
        assert!(matches!(
            error,
            TtsError::InvalidConfig {
                field: "engine",
                ..
            }
        ));
    }

    fn test_directory(name: &str) -> PathBuf {
        let unique = format!(
            "sonovia-cli-{}-{}-{name}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock is after the epoch")
                .as_nanos()
        );
        let path = std::env::temp_dir().join(unique);
        fs::create_dir_all(&path).expect("test directory is creatable");
        path
    }
}
