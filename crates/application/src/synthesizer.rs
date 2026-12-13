use std::sync::Arc;

use sonovia_domain::{
    AudioOutput, EngineChoice, Language, RenderProfile, TextProfile, TtsEngine, TtsError,
    TtsResult, VoiceId,
};
use sonovia_text::{
    detect_language_with_threshold, normalizer_for, to_english_voice_text, to_latin_spanglish,
    RespellMode, TextNormalizer,
};

use crate::{SynthesisConfig, SynthesisMetadata};

/// Result of one synthesis request.
#[derive(Debug, Clone, PartialEq)]
pub struct SynthesisReport {
    /// Audio and boundaries.
    pub audio: AudioOutput,
    /// Metadata that describes the audio.
    pub metadata: SynthesisMetadata,
    /// Language actually used, after detection and overrides.
    pub language: Language,
    /// Voice actually used, including the English-to-Spanish fallback.
    pub voice: VoiceId,
}

/// Orchestrates normalization, language detection, voice selection, phonetic
/// respelling and one engine call.
pub struct SpeechSynthesizer {
    engine: Arc<dyn TtsEngine>,
    config: SynthesisConfig,
    normalizer: Box<dyn TextNormalizer>,
}

impl SpeechSynthesizer {
    /// Creates the use case with a validated configuration.
    ///
    /// # Errors
    ///
    /// Returns [`TtsError::InvalidConfig`] when the configuration is invalid.
    pub fn new(engine: Arc<dyn TtsEngine>, config: SynthesisConfig) -> TtsResult<Self> {
        config.validate()?;
        let normalizer = normalizer_for(config.profile);
        Ok(Self {
            engine,
            config,
            normalizer,
        })
    }

    /// Synthesizes raw text into audio plus metadata.
    ///
    /// # Errors
    ///
    /// Returns [`TtsError::EmptyText`] when normalization removes every readable
    /// character, [`TtsError::InvalidConfig`] when the text exceeds
    /// `max_text_chars`, and any engine error.
    pub async fn synthesize(&self, raw: &str) -> TtsResult<SynthesisReport> {
        let text = self.normalizer.normalize(raw);
        let char_count = text.chars().count();
        if char_count == 0 {
            return Err(TtsError::EmptyText);
        }
        if char_count > self.config.max_text_chars {
            return Err(TtsError::InvalidConfig {
                field: "max_text_chars",
                reason: format!(
                    "normalized text has {char_count} characters, limit is {}",
                    self.config.max_text_chars
                ),
            });
        }

        let language = self.language_of(&text);
        let (output, used_language, used_voice) =
            self.synthesize_for_language(&text, language).await?;
        let metadata = SynthesisMetadata::from_output(
            self.engine.engine_name(),
            &self.config,
            used_language,
            used_voice.as_str(),
            &output,
        );
        Ok(SynthesisReport {
            audio: output,
            metadata,
            language: used_language,
            voice: used_voice,
        })
    }

    /// Language this text will use, after normalization, detection and any
    /// forced choice.
    ///
    /// The renderer uses it to group fragments by voice before synthesizing,
    /// so the offline engine loads each model at most once per chapter.
    pub fn detect_language(&self, raw: &str) -> Language {
        self.language_of(&self.normalizer.normalize(raw))
    }

    /// Engine the caller selected.
    pub fn engine_choice(&self) -> EngineChoice {
        self.config.engine
    }

    /// Engine and voices this synthesizer binds a chapter to.
    pub fn render_profile(&self) -> RenderProfile {
        RenderProfile::new(
            self.config.engine,
            self.config.spanish_voice.clone(),
            self.config.english_voice.clone(),
        )
    }

    fn language_of(&self, normalized: &str) -> Language {
        let detected =
            detect_language_with_threshold(normalized, self.config.english_ratio_threshold);
        self.config.language.resolve(detected.language)
    }

    async fn synthesize_for_language(
        &self,
        text: &str,
        language: Language,
    ) -> TtsResult<(AudioOutput, Language, VoiceId)> {
        match language {
            Language::Spanish => self.synthesize_spanish(text).await,
            Language::English => self.synthesize_english(text).await,
        }
    }

    async fn synthesize_spanish(&self, text: &str) -> TtsResult<(AudioOutput, Language, VoiceId)> {
        let voice = self.config.spanish_voice.clone();
        let options = self.config.options_for(voice.clone());
        let spoken = to_latin_spanglish(text, respell_mode(self.config.profile));
        let output = self.engine.synthesize(&spoken, &options).await?;
        Ok((output, Language::Spanish, voice))
    }

    async fn synthesize_english(&self, text: &str) -> TtsResult<(AudioOutput, Language, VoiceId)> {
        let voice = self.config.english_voice.clone();
        let options = self.config.options_for(voice.clone());
        let spoken = to_english_voice_text(text);
        match self.engine.synthesize(&spoken, &options).await {
            Ok(output) => Ok((output, Language::English, voice)),
            Err(error) => {
                tracing::warn!(
                    code = error.code(),
                    error = %error,
                    "English voice failed; falling back to the Spanish voice"
                );
                self.synthesize_spanish(text).await
            }
        }
    }
}

fn respell_mode(profile: TextProfile) -> RespellMode {
    match profile {
        TextProfile::Book => RespellMode::Full,
        TextProfile::Technical => RespellMode::LexiconOnly,
    }
}

#[cfg(test)]
mod tests {
    use sonovia_domain::{
        AudioFormat, BoundaryKind, EngineChoice, Language, RenderProfile, VoiceId,
    };
    use sonovia_test_support::FakeTtsEngine;

    use super::*;

    fn build(
        config: SynthesisConfig,
        fail_english: bool,
    ) -> (Arc<FakeTtsEngine>, SpeechSynthesizer) {
        let engine = Arc::new(if fail_english {
            FakeTtsEngine::failing_english()
        } else {
            FakeTtsEngine::new()
        });
        let synthesizer = SpeechSynthesizer::new(engine.clone(), config)
            .expect("test configuration must be valid");
        (engine, synthesizer)
    }

    #[tokio::test]
    async fn spanish_text_uses_the_spanish_voice_and_respelling() {
        let (engine, synthesizer) = build(SynthesisConfig::default(), false);
        let report = synthesizer
            .synthesize("Hola, ¿cómo estás?")
            .await
            .expect("synthesis");

        let calls = engine.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].voice, "es-MX-DaliaNeural");
        assert_eq!(calls[0].text, "Hola, ¿cómo estás?");
        assert_eq!(report.metadata.language, "es");
        assert_eq!(report.metadata.voice, "es-MX-DaliaNeural");
        assert_eq!(report.metadata.engine, "fake");
    }

    #[tokio::test]
    async fn spanish_voice_respells_english_slang() {
        let (engine, synthesizer) = build(SynthesisConfig::default(), false);
        synthesizer
            .synthesize("Hola cool")
            .await
            .expect("synthesis");
        assert_eq!(engine.calls()[0].text, "Hola cul");
    }

    #[tokio::test]
    async fn english_text_uses_the_english_voice() {
        let (engine, synthesizer) = build(SynthesisConfig::default(), false);
        let report = synthesizer
            .synthesize("Hello, how are you today?")
            .await
            .expect("synthesis");

        let calls = engine.calls();
        assert_eq!(calls[0].voice, "en-US-AvaMultilingualNeural");
        assert_eq!(report.metadata.language, "en");
    }

    #[tokio::test]
    async fn forced_language_overrides_detection() {
        let config = SynthesisConfig {
            language: crate::LanguageChoice::Spanish,
            ..SynthesisConfig::default()
        };
        let (engine, synthesizer) = build(config, false);
        synthesizer
            .synthesize("Hello, how are you today?")
            .await
            .expect("synthesis");
        assert_eq!(engine.calls()[0].voice, "es-MX-DaliaNeural");
    }

    #[tokio::test]
    async fn falls_back_to_spanish_when_the_english_voice_fails() {
        let (engine, synthesizer) = build(SynthesisConfig::default(), true);
        let report = synthesizer
            .synthesize("Hello, how are you today?")
            .await
            .expect("fallback synthesis");

        let calls = engine.calls();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].voice, "en-US-AvaMultilingualNeural");
        assert_eq!(calls[1].voice, "es-MX-DaliaNeural");
        assert_eq!(report.metadata.voice, "es-MX-DaliaNeural");
        assert_eq!(report.metadata.language, "es");
    }

    #[tokio::test]
    async fn rejects_text_that_normalizes_to_nothing() {
        let (_engine, synthesizer) = build(SynthesisConfig::default(), false);
        let error = synthesizer
            .synthesize("😀👨‍👩‍👧")
            .await
            .expect_err("emoji-only text is empty");
        assert!(matches!(error, TtsError::EmptyText));
    }

    #[tokio::test]
    async fn rejects_text_over_the_character_limit() {
        let config = SynthesisConfig {
            max_text_chars: 3,
            ..SynthesisConfig::default()
        };
        let (_engine, synthesizer) = build(config, false);
        let error = synthesizer
            .synthesize("hola mundo")
            .await
            .expect_err("text exceeds the limit");
        assert!(matches!(
            error,
            TtsError::InvalidConfig {
                field: "max_text_chars",
                ..
            }
        ));
    }

    #[tokio::test]
    async fn character_limit_counts_characters_not_bytes() {
        let config = SynthesisConfig {
            max_text_chars: 3,
            ..SynthesisConfig::default()
        };
        let (_engine, synthesizer) = build(config, false);
        synthesizer
            .synthesize("áéí")
            .await
            .expect("three characters");
        let error = synthesizer
            .synthesize("áéíó")
            .await
            .expect_err("four characters");
        assert!(matches!(
            error,
            TtsError::InvalidConfig {
                field: "max_text_chars",
                ..
            }
        ));
    }

    #[tokio::test]
    async fn technical_profile_avoids_the_generic_sh_respell() {
        let config = SynthesisConfig {
            profile: TextProfile::Technical,
            ..SynthesisConfig::default()
        };
        let (engine, synthesizer) = build(config, false);
        synthesizer
            .synthesize("beshiiito")
            .await
            .expect("synthesis");
        assert_eq!(engine.calls()[0].text, "beshiiito");
    }

    #[tokio::test]
    async fn metadata_contains_boundary_duration() {
        let (_engine, synthesizer) = build(SynthesisConfig::default(), false);
        let report = synthesizer.synthesize("Hola").await.expect("synthesis");
        assert_eq!(report.metadata.duration_ms, Some(500));
        assert_eq!(report.metadata.boundaries.len(), 1);
        assert_eq!(report.metadata.boundaries[0].kind, "sentence");
    }

    #[tokio::test]
    async fn forwards_format_and_boundary_to_the_engine() {
        let config = SynthesisConfig {
            format: AudioFormat::Mp3Voice,
            boundary: BoundaryKind::Word,
            ..SynthesisConfig::default()
        };
        let (engine, synthesizer) = build(config, false);
        synthesizer.synthesize("Hola").await.expect("synthesis");
        let call = &engine.calls()[0];
        assert_eq!(call.format, AudioFormat::Mp3Voice);
        assert_eq!(call.boundary, BoundaryKind::Word);
    }

    #[test]
    fn rejects_invalid_configuration_at_construction() {
        let engine = Arc::new(FakeTtsEngine::new());
        let config = SynthesisConfig {
            rate: "fast".to_owned(),
            ..SynthesisConfig::default()
        };
        assert!(matches!(
            SpeechSynthesizer::new(engine, config),
            Err(TtsError::InvalidConfig { field: "rate", .. })
        ));
    }

    #[test]
    fn exposes_the_engine_and_profile_it_was_built_with() {
        let engine = Arc::new(FakeTtsEngine::new());
        let synthesizer = SpeechSynthesizer::new(engine.clone(), SynthesisConfig::default())
            .expect("default configuration");
        assert_eq!(synthesizer.engine_choice(), EngineChoice::Edge);
        assert_eq!(
            synthesizer.render_profile(),
            RenderProfile::new(
                EngineChoice::Edge,
                VoiceId::spanish_default(),
                VoiceId::english_default()
            )
        );

        let offline = SpeechSynthesizer::new(engine, SynthesisConfig::offline())
            .expect("offline configuration");
        assert_eq!(offline.engine_choice(), EngineChoice::Local);
        assert_eq!(
            offline.render_profile(),
            RenderProfile::new(
                EngineChoice::Local,
                VoiceId::spanish_local(),
                VoiceId::english_local()
            )
        );
    }

    #[test]
    fn reports_the_language_without_calling_the_engine() {
        let engine = Arc::new(FakeTtsEngine::new());
        let synthesizer = SpeechSynthesizer::new(engine.clone(), SynthesisConfig::default())
            .expect("default configuration");

        assert_eq!(
            synthesizer.detect_language("Hola, ¿cómo estás?"),
            Language::Spanish
        );
        assert_eq!(
            synthesizer.detect_language("Hello, how are you today?"),
            Language::English
        );
        assert!(
            engine.calls().is_empty(),
            "detection is a pure decision, not a synthesis"
        );
    }

    #[tokio::test]
    async fn reports_the_language_and_voice_actually_used() {
        let (engine, synthesizer) = build(SynthesisConfig::default(), false);
        let report = synthesizer
            .synthesize("Hello, how are you today?")
            .await
            .expect("synthesis");
        assert_eq!(report.language, Language::English);
        assert_eq!(report.voice.as_str(), "en-US-AvaMultilingualNeural");
        assert_eq!(engine.calls()[0].voice, "en-US-AvaMultilingualNeural");
    }
}
