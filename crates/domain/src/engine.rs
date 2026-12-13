use std::fmt;

use async_trait::async_trait;

use crate::{AudioFormat, AudioOutput, BoundaryKind, Language, TtsError, TtsResult};

/// Voice name understood by the configured engine, for example
/// `es-MX-DaliaNeural` for Edge or `es_MX-claude-high` for the offline engine.
///
/// The value is trimmed and validated at construction time so an empty or
/// control-character voice cannot reach an engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceId(String);

impl VoiceId {
    /// Built-in Spanish narration voice.
    pub fn spanish_default() -> Self {
        Self("es-MX-DaliaNeural".to_owned())
    }

    /// Built-in English narration voice.
    pub fn english_default() -> Self {
        Self("en-US-AvaMultilingualNeural".to_owned())
    }

    /// Offline Spanish voice, the only one the local engine can load.
    pub fn spanish_local() -> Self {
        Self("es_MX-claude-high".to_owned())
    }

    /// Offline English voice, the only one the local engine can load.
    pub fn english_local() -> Self {
        Self("en_US-libritts_r-medium".to_owned())
    }

    /// Validates and stores a voice name.
    ///
    /// # Errors
    ///
    /// Returns [`TtsError::InvalidConfig`] when the value is empty, longer than
    /// 200 characters or contains control characters.
    pub fn new(value: impl Into<String>) -> TtsResult<Self> {
        let trimmed = value.into().trim().to_owned();
        if trimmed.is_empty() {
            return Err(TtsError::InvalidConfig {
                field: "voice",
                reason: "must not be empty".to_owned(),
            });
        }
        if trimmed.chars().count() > 200 {
            return Err(TtsError::InvalidConfig {
                field: "voice",
                reason: "must not exceed 200 characters".to_owned(),
            });
        }
        if trimmed.chars().any(char::is_control) {
            return Err(TtsError::InvalidConfig {
                field: "voice",
                reason: "must not contain control characters".to_owned(),
            });
        }
        Ok(Self(trimmed))
    }

    /// Returns the stored voice name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for VoiceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Engine that produces the audio.
///
/// The choice is manual and sticky: Edge stays the default and the local
/// engine is only used after the user selects it. Nothing in the pipeline
/// switches engines on its own, so a network failure never silently changes
/// the voice the user asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EngineChoice {
    /// Online Edge engine, the historical default.
    #[default]
    Edge,
    /// Offline engine that runs on the CPU.
    Local,
}

impl EngineChoice {
    /// Stable name used in configuration, settings and metadata.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Edge => "edge",
            Self::Local => "local",
        }
    }

    /// Parses a stored or configured value.
    ///
    /// Matching ignores surrounding whitespace and case so a hand-edited
    /// configuration file behaves like the selector. Returns `None` for any
    /// other value; callers decide whether that is bad configuration or a
    /// corrupt stored setting.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "edge" => Some(Self::Edge),
            "local" => Some(Self::Local),
            _ => None,
        }
    }
}

/// One synthesis request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TtsOptions {
    /// Voice that reads the text.
    pub voice: VoiceId,
    /// MP3 quality profile.
    pub format: AudioFormat,
    /// Edge prosody rate, for example `+0%`.
    pub rate: String,
    /// Edge prosody volume, for example `+0%`.
    pub volume: String,
    /// Edge prosody pitch, for example `+0Hz`.
    pub pitch: String,
    /// Boundary granularity requested from the engine.
    pub boundary: BoundaryKind,
}

impl TtsOptions {
    /// Creates options with neutral prosody and sentence boundaries.
    pub fn new(voice: VoiceId) -> Self {
        Self {
            voice,
            format: AudioFormat::default(),
            rate: "+0%".to_owned(),
            volume: "+0%".to_owned(),
            pitch: "+0Hz".to_owned(),
            boundary: BoundaryKind::Sentence,
        }
    }

    /// Validates the prosody strings before they reach an engine.
    ///
    /// # Errors
    ///
    /// Returns [`TtsError::InvalidConfig`] for malformed rate, volume or pitch.
    pub fn validate(&self) -> TtsResult<()> {
        validate_percentage("rate", &self.rate)?;
        validate_percentage("volume", &self.volume)?;
        validate_pitch(&self.pitch)
    }
}

/// Agent that turns text into audio.
///
/// Implementations own their transport details (WebSocket, local model,
/// process) and map failures to [`TtsError`].
#[async_trait]
pub trait TtsEngine: Send + Sync {
    /// Synthesizes `text` with the given options.
    ///
    /// # Errors
    ///
    /// Returns a typed [`TtsError`] when the text is empty, the configuration is
    /// invalid, the engine is unavailable, the network fails, the request times
    /// out or no audio is produced.
    async fn synthesize(&self, text: &str, options: &TtsOptions) -> TtsResult<AudioOutput>;

    /// Stable engine identifier used in logs and metadata.
    fn engine_name(&self) -> &'static str;

    /// Languages this engine can read with the configured voices.
    fn supported_languages(&self) -> &'static [Language];
}

fn validate_percentage(field: &'static str, value: &str) -> TtsResult<()> {
    let bytes = value.as_bytes();
    let valid = bytes.len() >= 3
        && matches!(bytes[0], b'+' | b'-')
        && bytes[bytes.len() - 1] == b'%'
        && value[1..value.len() - 1]
            .chars()
            .all(|character| character.is_ascii_digit());
    if valid {
        return Ok(());
    }
    Err(TtsError::InvalidConfig {
        field,
        reason: format!("expected a signed percentage such as +0%, got {value:?}"),
    })
}

fn validate_pitch(value: &str) -> TtsResult<()> {
    let bytes = value.as_bytes();
    let valid = bytes.len() >= 4
        && matches!(bytes[0], b'+' | b'-')
        && value.ends_with("Hz")
        && value[1..value.len() - 2]
            .chars()
            .all(|character| character.is_ascii_digit());
    if valid {
        return Ok(());
    }
    Err(TtsError::InvalidConfig {
        field: "pitch",
        reason: format!("expected a signed pitch such as +0Hz, got {value:?}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edge_is_the_default_engine() {
        assert_eq!(EngineChoice::default(), EngineChoice::Edge);
    }

    #[test]
    fn engine_names_round_trip() {
        for choice in [EngineChoice::Edge, EngineChoice::Local] {
            assert_eq!(EngineChoice::parse(choice.as_str()), Some(choice));
        }
        assert_eq!(EngineChoice::as_str(EngineChoice::Edge), "edge");
        assert_eq!(EngineChoice::as_str(EngineChoice::Local), "local");
    }

    #[test]
    fn parses_engine_ignoring_case_and_padding() {
        assert_eq!(EngineChoice::parse("  LOCAL \n"), Some(EngineChoice::Local));
        assert_eq!(EngineChoice::parse("Edge"), Some(EngineChoice::Edge));
    }

    #[test]
    fn rejects_unknown_engines() {
        assert_eq!(EngineChoice::parse(""), None);
        assert_eq!(EngineChoice::parse("online"), None);
        assert_eq!(EngineChoice::parse("edge-local"), None);
    }

    #[test]
    fn trims_and_accepts_short_voice_names() {
        let voice = VoiceId::new("  es-MX-DaliaNeural  ").expect("valid voice");
        assert_eq!(voice.as_str(), "es-MX-DaliaNeural");
    }

    #[test]
    fn rejects_empty_and_control_voice_names() {
        assert!(matches!(
            VoiceId::new("   "),
            Err(TtsError::InvalidConfig { field: "voice", .. })
        ));
        assert!(matches!(
            VoiceId::new("voice\nname"),
            Err(TtsError::InvalidConfig { field: "voice", .. })
        ));
    }

    #[test]
    fn rejects_voice_names_that_are_too_long() {
        let too_long = "a".repeat(201);
        assert!(matches!(
            VoiceId::new(too_long),
            Err(TtsError::InvalidConfig { field: "voice", .. })
        ));
    }

    #[test]
    fn default_options_are_neutral() {
        let options = TtsOptions::new(VoiceId::spanish_default());
        assert_eq!(options.format, AudioFormat::Mp3Balanced);
        assert_eq!(options.rate, "+0%");
        assert_eq!(options.pitch, "+0Hz");
        assert_eq!(options.boundary, BoundaryKind::Sentence);
    }

    #[test]
    fn validates_prosody_strings() {
        let mut options = TtsOptions::new(VoiceId::spanish_default());
        options.validate().expect("neutral prosody is valid");

        options.rate = "fast".to_owned();
        assert!(matches!(
            options.validate(),
            Err(TtsError::InvalidConfig { field: "rate", .. })
        ));

        options.rate = "+10%".to_owned();
        options.volume = "10".to_owned();
        assert!(matches!(
            options.validate(),
            Err(TtsError::InvalidConfig {
                field: "volume",
                ..
            })
        ));

        options.volume = "-5%".to_owned();
        options.pitch = "+0".to_owned();
        assert!(matches!(
            options.validate(),
            Err(TtsError::InvalidConfig { field: "pitch", .. })
        ));

        options.pitch = "-20Hz".to_owned();
        options.validate().expect("negative pitch is valid");
    }
}
