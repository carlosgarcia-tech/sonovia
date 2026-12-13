use sonovia_domain::{
    AudioFormat, BoundaryKind, EngineChoice, Language, TextProfile, TtsError, TtsOptions,
    TtsResult, VoiceId,
};

/// Language selection for one synthesis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguageChoice {
    /// Detect the dominant language from the text.
    Auto,
    /// Always use the Spanish voice.
    Spanish,
    /// Always use the English voice.
    English,
}

impl LanguageChoice {
    /// Stable name used in configuration and metadata.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Spanish => "es",
            Self::English => "en",
        }
    }

    /// Parses a configuration value.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "es" | "spanish" => Some(Self::Spanish),
            "en" | "english" => Some(Self::English),
            _ => None,
        }
    }

    /// Resolves the choice against a detected language.
    pub const fn resolve(self, detected: Language) -> Language {
        match self {
            Self::Auto => detected,
            Self::Spanish => Language::Spanish,
            Self::English => Language::English,
        }
    }
}

/// Settings for the synthesis use case.
#[derive(Debug, Clone, PartialEq)]
pub struct SynthesisConfig {
    /// Engine the caller selected; it never changes on its own.
    pub engine: EngineChoice,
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
    /// Edge prosody rate.
    pub rate: String,
    /// Edge prosody pitch.
    pub pitch: String,
    /// Edge prosody volume.
    pub volume: String,
    /// Boundary granularity requested from the engine.
    pub boundary: BoundaryKind,
    /// English-word ratio above which the English voice is used.
    pub english_ratio_threshold: f64,
    /// Hard limit for normalized input characters.
    pub max_text_chars: usize,
}

impl Default for SynthesisConfig {
    fn default() -> Self {
        Self {
            engine: EngineChoice::Edge,
            profile: TextProfile::Book,
            language: LanguageChoice::Auto,
            spanish_voice: VoiceId::spanish_default(),
            english_voice: VoiceId::english_default(),
            format: AudioFormat::default(),
            rate: "+0%".to_owned(),
            pitch: "+0Hz".to_owned(),
            volume: "+0%".to_owned(),
            boundary: BoundaryKind::Sentence,
            english_ratio_threshold: 0.5,
            max_text_chars: 200_000,
        }
    }
}

impl SynthesisConfig {
    /// Configuration for the offline engine, which has fixed voices, a fixed
    /// audio profile and no prosody controls.
    pub fn offline() -> Self {
        Self {
            engine: EngineChoice::Local,
            spanish_voice: VoiceId::spanish_local(),
            english_voice: VoiceId::english_local(),
            format: AudioFormat::Mp3Local,
            ..Self::default()
        }
    }

    /// Validates thresholds, limits and prosody.
    ///
    /// # Errors
    ///
    /// Returns [`TtsError::InvalidConfig`] when a value is out of range, a
    /// voice/prosody setting is malformed, or the offline engine is asked for
    /// something it cannot produce.
    pub fn validate(&self) -> TtsResult<()> {
        if !(0.0..=1.0).contains(&self.english_ratio_threshold) {
            return Err(TtsError::InvalidConfig {
                field: "english_ratio_threshold",
                reason: "must be between 0.0 and 1.0".to_owned(),
            });
        }
        if self.max_text_chars == 0 || self.max_text_chars > 10_000_000 {
            return Err(TtsError::InvalidConfig {
                field: "max_text_chars",
                reason: "must be between 1 and 10,000,000".to_owned(),
            });
        }
        self.options_for(self.spanish_voice.clone()).validate()?;
        self.options_for(self.english_voice.clone()).validate()?;
        if self.engine == EngineChoice::Local {
            self.validate_offline_settings()?;
        }
        Ok(())
    }

    /// The offline engine has one audio profile and no prosody controls.
    fn validate_offline_settings(&self) -> TtsResult<()> {
        for (field, value, expected) in [
            (
                "voice_es",
                self.spanish_voice.as_str(),
                VoiceId::spanish_local(),
            ),
            (
                "voice_en",
                self.english_voice.as_str(),
                VoiceId::english_local(),
            ),
        ] {
            if value != expected.as_str() {
                return Err(TtsError::InvalidConfig {
                    field,
                    reason: format!(
                        "the offline engine only loads {}, got {value:?}",
                        expected.as_str()
                    ),
                });
            }
        }
        if self.format != AudioFormat::Mp3Local {
            return Err(TtsError::InvalidConfig {
                field: "format",
                reason: format!(
                    "the offline engine produces {}, got {}",
                    AudioFormat::Mp3Local.config_name(),
                    self.format.config_name()
                ),
            });
        }
        for (field, value, neutral) in [
            ("rate", self.rate.as_str(), "+0%"),
            ("volume", self.volume.as_str(), "+0%"),
            ("pitch", self.pitch.as_str(), "+0Hz"),
        ] {
            if value != neutral {
                return Err(TtsError::InvalidConfig {
                    field,
                    reason: format!("the offline engine only supports {neutral}, got {value:?}"),
                });
            }
        }
        Ok(())
    }

    /// Builds engine options for one voice, keeping the shared settings.
    pub fn options_for(&self, voice: VoiceId) -> TtsOptions {
        TtsOptions {
            voice,
            format: self.format,
            rate: self.rate.clone(),
            pitch: self.pitch.clone(),
            volume: self.volume.clone(),
            boundary: self.boundary,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_language_choices_case_insensitively() {
        assert_eq!(LanguageChoice::parse("auto"), Some(LanguageChoice::Auto));
        assert_eq!(LanguageChoice::parse(" ES "), Some(LanguageChoice::Spanish));
        assert_eq!(
            LanguageChoice::parse("english"),
            Some(LanguageChoice::English)
        );
        assert_eq!(LanguageChoice::parse("fr"), None);
    }

    #[test]
    fn resolves_auto_against_detection_and_respects_overrides() {
        assert_eq!(
            LanguageChoice::Auto.resolve(Language::English),
            Language::English
        );
        assert_eq!(
            LanguageChoice::Spanish.resolve(Language::English),
            Language::Spanish
        );
        assert_eq!(
            LanguageChoice::English.resolve(Language::Spanish),
            Language::English
        );
    }

    #[test]
    fn defaults_are_audiobook_oriented() {
        let config = SynthesisConfig::default();
        assert_eq!(config.engine, EngineChoice::Edge);
        assert_eq!(config.profile, TextProfile::Book);
        assert_eq!(config.language, LanguageChoice::Auto);
        assert_eq!(config.format, AudioFormat::Mp3Balanced);
        assert_eq!(config.boundary, BoundaryKind::Sentence);
        assert_eq!(config.max_text_chars, 200_000);
        config.validate().expect("defaults are valid");
    }

    #[test]
    fn the_offline_preset_is_coherent() {
        let config = SynthesisConfig::offline();
        assert_eq!(config.engine, EngineChoice::Local);
        assert_eq!(config.spanish_voice, VoiceId::spanish_local());
        assert_eq!(config.english_voice, VoiceId::english_local());
        assert_eq!(config.format, AudioFormat::Mp3Local);
        assert_eq!(config.rate, "+0%");
        config.validate().expect("the preset is valid");
    }

    #[test]
    fn the_offline_engine_rejects_settings_it_cannot_honour() {
        let config = SynthesisConfig {
            format: AudioFormat::Mp3Balanced,
            ..SynthesisConfig::offline()
        };
        assert!(matches!(
            config.validate(),
            Err(TtsError::InvalidConfig {
                field: "format",
                ..
            })
        ));

        let config = SynthesisConfig {
            spanish_voice: VoiceId::spanish_default(),
            ..SynthesisConfig::offline()
        };
        assert!(matches!(
            config.validate(),
            Err(TtsError::InvalidConfig {
                field: "voice_es",
                ..
            })
        ));

        let config = SynthesisConfig {
            english_voice: VoiceId::english_default(),
            ..SynthesisConfig::offline()
        };
        assert!(matches!(
            config.validate(),
            Err(TtsError::InvalidConfig {
                field: "voice_en",
                ..
            })
        ));

        let config = SynthesisConfig {
            rate: "+10%".to_owned(),
            ..SynthesisConfig::offline()
        };
        assert!(matches!(
            config.validate(),
            Err(TtsError::InvalidConfig { field: "rate", .. })
        ));

        let config = SynthesisConfig {
            volume: "-10%".to_owned(),
            ..SynthesisConfig::offline()
        };
        assert!(matches!(
            config.validate(),
            Err(TtsError::InvalidConfig {
                field: "volume",
                ..
            })
        ));

        let config = SynthesisConfig {
            pitch: "+5Hz".to_owned(),
            ..SynthesisConfig::offline()
        };
        assert!(matches!(
            config.validate(),
            Err(TtsError::InvalidConfig { field: "pitch", .. })
        ));
    }

    #[test]
    fn rejects_invalid_thresholds_and_limits() {
        let config = SynthesisConfig {
            english_ratio_threshold: 1.5,
            ..SynthesisConfig::default()
        };
        assert!(matches!(
            config.validate(),
            Err(TtsError::InvalidConfig {
                field: "english_ratio_threshold",
                ..
            })
        ));

        let config = SynthesisConfig {
            max_text_chars: 0,
            ..SynthesisConfig::default()
        };
        assert!(matches!(
            config.validate(),
            Err(TtsError::InvalidConfig {
                field: "max_text_chars",
                ..
            })
        ));
    }

    #[test]
    fn rejects_invalid_prosody() {
        let config = SynthesisConfig {
            rate: "fast".to_owned(),
            ..SynthesisConfig::default()
        };
        assert!(matches!(
            config.validate(),
            Err(TtsError::InvalidConfig { field: "rate", .. })
        ));
    }

    #[test]
    fn options_for_copies_shared_settings() {
        let config = SynthesisConfig {
            format: AudioFormat::Mp3Studio,
            boundary: BoundaryKind::Word,
            ..SynthesisConfig::default()
        };
        let options = config.options_for(VoiceId::english_default());
        assert_eq!(options.voice, VoiceId::english_default());
        assert_eq!(options.format, AudioFormat::Mp3Studio);
        assert_eq!(options.boundary, BoundaryKind::Word);
    }
}
