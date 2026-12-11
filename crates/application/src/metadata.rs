use serde::{Deserialize, Serialize};
use sonovia_domain::{AudioOutput, Language};

use crate::SynthesisConfig;

/// Version of the metadata JSON contract.
pub const METADATA_SCHEMA_VERSION: u32 = 1;

/// JSON metadata emitted next to one audio output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SynthesisMetadata {
    /// Schema version, so consumers can evolve safely.
    pub schema_version: u32,
    /// Engine that produced the audio (`edge`, `piper`, ...).
    pub engine: String,
    /// Text profile used for normalization.
    pub profile: String,
    /// Language finally used for the voice.
    pub language: String,
    /// Voice short name.
    pub voice: String,
    /// Short audio profile name (`mp3-24k-96k`, ...).
    pub format: String,
    /// Audio size in bytes.
    pub audio_bytes: usize,
    /// Duration derived from the last boundary, when available.
    pub duration_ms: Option<u64>,
    /// Sentence or word boundaries, relative to the audio start.
    pub boundaries: Vec<BoundaryMetadata>,
}

/// One boundary in the metadata contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundaryMetadata {
    /// `sentence` or `word`.
    pub kind: String,
    /// Offset from the start of the audio, in milliseconds.
    pub offset_ms: u64,
    /// Unit duration in milliseconds.
    pub duration_ms: u64,
    /// Text covered by the boundary.
    pub text: String,
}

impl SynthesisMetadata {
    /// Builds the metadata contract from an engine output.
    pub fn from_output(
        engine: &str,
        config: &SynthesisConfig,
        language: Language,
        voice: &str,
        output: &AudioOutput,
    ) -> Self {
        let boundaries: Vec<BoundaryMetadata> = output
            .boundaries
            .iter()
            .map(|boundary| BoundaryMetadata {
                kind: boundary.kind.as_str().to_owned(),
                offset_ms: boundary.offset.as_millis() as u64,
                duration_ms: boundary.duration.as_millis() as u64,
                text: boundary.text.clone(),
            })
            .collect();
        let duration_ms = boundaries
            .iter()
            .map(|boundary| boundary.offset_ms + boundary.duration_ms)
            .max();

        Self {
            schema_version: METADATA_SCHEMA_VERSION,
            engine: engine.to_owned(),
            profile: config.profile.as_str().to_owned(),
            language: language.code().to_owned(),
            voice: voice.to_owned(),
            format: config.format.config_name().to_owned(),
            audio_bytes: output.audio.len(),
            duration_ms,
            boundaries,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use sonovia_domain::{BoundaryEvent, BoundaryKind};

    use super::*;

    fn output() -> AudioOutput {
        AudioOutput {
            audio: vec![0; 120],
            boundaries: vec![
                BoundaryEvent {
                    kind: BoundaryKind::Sentence,
                    offset: Duration::ZERO,
                    duration: Duration::from_millis(500),
                    text: "Uno.".to_owned(),
                },
                BoundaryEvent {
                    kind: BoundaryKind::Sentence,
                    offset: Duration::from_millis(600),
                    duration: Duration::from_millis(900),
                    text: "Dos.".to_owned(),
                },
            ],
        }
    }

    #[test]
    fn builds_metadata_from_output() {
        let config = SynthesisConfig::default();
        let metadata = SynthesisMetadata::from_output(
            "fake",
            &config,
            Language::Spanish,
            "es-MX-DaliaNeural",
            &output(),
        );

        assert_eq!(metadata.schema_version, METADATA_SCHEMA_VERSION);
        assert_eq!(metadata.engine, "fake");
        assert_eq!(metadata.profile, "book");
        assert_eq!(metadata.language, "es");
        assert_eq!(metadata.voice, "es-MX-DaliaNeural");
        assert_eq!(metadata.format, "mp3-24k-96k");
        assert_eq!(metadata.audio_bytes, 120);
        assert_eq!(metadata.duration_ms, Some(1_500));
        assert_eq!(metadata.boundaries.len(), 2);
        assert_eq!(metadata.boundaries[1].kind, "sentence");
        assert_eq!(metadata.boundaries[1].offset_ms, 600);
    }

    #[test]
    fn missing_boundaries_leave_duration_unknown() {
        let config = SynthesisConfig::default();
        let metadata = SynthesisMetadata::from_output(
            "fake",
            &config,
            Language::English,
            "en-US-AvaMultilingualNeural",
            &AudioOutput {
                audio: vec![1, 2, 3],
                boundaries: vec![],
            },
        );
        assert_eq!(metadata.duration_ms, None);
        assert!(metadata.boundaries.is_empty());
    }

    #[test]
    fn serializes_with_the_documented_field_names() {
        let config = SynthesisConfig::default();
        let metadata = SynthesisMetadata::from_output(
            "fake",
            &config,
            Language::Spanish,
            "es-MX-DaliaNeural",
            &output(),
        );
        let json = serde_json::to_value(&metadata).expect("metadata serializes");
        assert_eq!(json["schema_version"], 1);
        assert_eq!(json["language"], "es");
        assert_eq!(json["boundaries"][0]["kind"], "sentence");
        assert_eq!(json["boundaries"][0]["offset_ms"], 0);
    }
}
