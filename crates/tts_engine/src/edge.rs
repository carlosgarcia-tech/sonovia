use std::time::Duration;

use async_trait::async_trait;
use edge_tts_rust::{Boundary as EdgeBoundary, EdgeTtsClient, SpeakOptions};
use sonovia_domain::{
    AudioOutput, BoundaryEvent, BoundaryKind, Language, TtsEngine, TtsError, TtsOptions, TtsResult,
};
use tokio::sync::OnceCell;

use crate::EdgeConfig;

/// Edge TTS adapter.
///
/// The network client is created lazily on the first synthesis call. This keeps
/// engine construction pure, avoids opening a socket when the input is empty,
/// and lets the adapter be configured and inspected without a Tokio runtime.
pub struct EdgeTtsEngine {
    config: EdgeConfig,
    client: OnceCell<EdgeTtsClient>,
}

impl EdgeTtsEngine {
    /// Creates an adapter with validated timeouts.
    ///
    /// # Errors
    ///
    /// Returns [`TtsError::InvalidConfig`] when the timeout configuration is
    /// outside its safe range.
    pub fn new(config: EdgeConfig) -> TtsResult<Self> {
        config.validate()?;
        Ok(Self {
            config,
            client: OnceCell::new(),
        })
    }

    async fn client(&self) -> TtsResult<&EdgeTtsClient> {
        let config = self.config.clone();
        self.client
            .get_or_try_init(|| async move {
                EdgeTtsClient::builder()
                    .connect_timeout(config.connect_timeout)
                    .receive_timeout(config.receive_timeout)
                    .build()
                    .map_err(|error| TtsError::EngineUnavailable(error.to_string()))
            })
            .await
    }
}

#[async_trait]
impl TtsEngine for EdgeTtsEngine {
    async fn synthesize(&self, text: &str, options: &TtsOptions) -> TtsResult<AudioOutput> {
        let text = text.trim();
        if text.is_empty() {
            return Err(TtsError::EmptyText);
        }
        options.validate()?;

        let output_format =
            options
                .format
                .edge_output_format()
                .ok_or_else(|| TtsError::InvalidConfig {
                    field: "format",
                    reason: format!(
                        "{} is only produced by the offline engine",
                        options.format.config_name()
                    ),
                })?;

        let speak_options = SpeakOptions {
            voice: options.voice.as_str().to_owned(),
            rate: options.rate.clone(),
            volume: options.volume.clone(),
            pitch: options.pitch.clone(),
            boundary: map_boundary(options.boundary),
            output_format: output_format.to_owned(),
        };

        let client = self.client().await?;
        let result = tokio::time::timeout(
            self.config.request_timeout,
            client.synthesize(text.to_owned(), speak_options),
        )
        .await
        .map_err(|_| TtsError::Timeout(self.config.request_timeout))?
        .map_err(map_edge_error)?;

        if result.audio.is_empty() {
            return Err(TtsError::Synthesis(
                "the edge service returned no audio".to_owned(),
            ));
        }

        Ok(AudioOutput {
            audio: result.audio,
            boundaries: result
                .boundaries
                .into_iter()
                .map(map_boundary_event)
                .collect(),
        })
    }

    fn engine_name(&self) -> &'static str {
        "edge"
    }

    fn supported_languages(&self) -> &'static [Language] {
        &[Language::Spanish, Language::English]
    }
}

fn map_boundary(kind: BoundaryKind) -> EdgeBoundary {
    match kind {
        BoundaryKind::Sentence => EdgeBoundary::Sentence,
        BoundaryKind::Word => EdgeBoundary::Word,
    }
}

fn map_boundary_event(event: edge_tts_rust::BoundaryEvent) -> BoundaryEvent {
    BoundaryEvent {
        kind: match event.kind {
            EdgeBoundary::Sentence => BoundaryKind::Sentence,
            EdgeBoundary::Word => BoundaryKind::Word,
        },
        offset: ticks_to_duration(event.offset_ticks),
        duration: ticks_to_duration(event.duration_ticks),
        text: event.text,
    }
}

fn ticks_to_duration(ticks: u64) -> Duration {
    // Edge reports 100-nanosecond ticks.
    Duration::from_nanos(ticks.saturating_mul(100))
}

fn map_edge_error(error: edge_tts_rust::Error) -> TtsError {
    use edge_tts_rust::Error as EdgeError;
    match error {
        EdgeError::InvalidVoice(value) => invalid("voice", value),
        EdgeError::InvalidRate(value) => invalid("rate", value),
        EdgeError::InvalidVolume(value) => invalid("volume", value),
        EdgeError::InvalidPitch(value) => invalid("pitch", value),
        EdgeError::InvalidOutputFormat(value) => invalid("format", value),
        EdgeError::Http(error) => TtsError::Network(error.to_string()),
        EdgeError::WebSocket(error) => TtsError::Network(error.to_string()),
        EdgeError::NoAudioReceived => {
            TtsError::Synthesis("the edge service returned no audio".to_owned())
        }
        EdgeError::Io(error) => TtsError::Io(error),
        other => TtsError::Synthesis(other.to_string()),
    }
}

fn invalid(field: &'static str, value: String) -> TtsError {
    TtsError::InvalidConfig {
        field,
        reason: value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonovia_domain::VoiceId;

    #[test]
    fn converts_ticks_to_duration() {
        assert_eq!(ticks_to_duration(10_000_000), Duration::from_secs(1));
        assert_eq!(ticks_to_duration(0), Duration::ZERO);
    }

    #[test]
    fn maps_configuration_errors() {
        let error = map_edge_error(edge_tts_rust::Error::InvalidVoice("bad".to_owned()));
        assert!(matches!(
            error,
            TtsError::InvalidConfig { field: "voice", .. }
        ));
    }

    #[test]
    fn maps_no_audio_to_synthesis_error() {
        let error = map_edge_error(edge_tts_rust::Error::NoAudioReceived);
        assert!(matches!(error, TtsError::Synthesis(_)));
    }

    #[test]
    fn engine_construction_validates_config() {
        let config = EdgeConfig {
            request_timeout: Duration::ZERO,
            ..EdgeConfig::default()
        };
        assert!(matches!(
            EdgeTtsEngine::new(config),
            Err(TtsError::InvalidConfig {
                field: "request_timeout",
                ..
            })
        ));
    }

    #[test]
    fn exposes_engine_metadata() {
        let engine = EdgeTtsEngine::new(EdgeConfig::default()).expect("valid config");
        assert_eq!(engine.engine_name(), "edge");
        assert_eq!(
            engine.supported_languages(),
            [Language::Spanish, Language::English]
        );
    }

    #[tokio::test]
    async fn empty_text_fails_before_creating_the_client() {
        let engine = EdgeTtsEngine::new(EdgeConfig::default()).expect("valid config");
        let options = TtsOptions::new(VoiceId::spanish_default());
        let error = engine
            .synthesize("   ", &options)
            .await
            .expect_err("empty text must fail");
        assert!(matches!(error, TtsError::EmptyText));
    }

    #[tokio::test]
    async fn rejects_the_offline_only_format_before_reaching_the_network() {
        let engine = EdgeTtsEngine::new(EdgeConfig::default()).expect("valid config");
        let mut options = TtsOptions::new(VoiceId::spanish_default());
        options.format = sonovia_domain::AudioFormat::Mp3Local;
        let error = engine
            .synthesize("Hola.", &options)
            .await
            .expect_err("edge cannot produce the local profile");
        assert!(matches!(
            error,
            TtsError::InvalidConfig {
                field: "format",
                ..
            }
        ));
    }

    /// Network test. Run explicitly with:
    /// `cargo test -p sonovia-tts -- --ignored`.
    #[tokio::test]
    #[ignore = "requires network access to the public Edge TTS endpoint"]
    async fn synthesizes_a_short_spanish_text() {
        let engine = EdgeTtsEngine::new(EdgeConfig::default()).expect("valid config");
        let options = TtsOptions::new(VoiceId::spanish_default());
        let output = engine
            .synthesize("Hola, esto es una prueba de Sonovia.", &options)
            .await
            .expect("edge synthesis");
        assert!(!output.audio.is_empty());
        assert!(!output.boundaries.is_empty());
    }
}
