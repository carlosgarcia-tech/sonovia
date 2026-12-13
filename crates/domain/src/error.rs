use std::time::Duration;

use crate::Language;

/// Typed failure returned by every TTS layer.
#[derive(Debug, thiserror::Error)]
pub enum TtsError {
    /// The text has no readable characters after normalization.
    #[error("the text is empty after normalization")]
    EmptyText,

    /// A configuration value is missing or malformed.
    #[error("invalid configuration for {field}: {reason}")]
    InvalidConfig {
        /// Field that failed validation.
        field: &'static str,
        /// Human-readable explanation.
        reason: String,
    },

    /// The engine does not support the requested language.
    #[error("unsupported language: {0:?}")]
    UnsupportedLanguage(Language),

    /// The engine could not be created or initialized.
    #[error("TTS engine unavailable: {0}")]
    EngineUnavailable(String),

    /// A local voice model is missing, incomplete or cannot be loaded.
    ///
    /// Kept apart from [`Self::EngineUnavailable`] so the interface can offer
    /// to install the models instead of reporting a generic engine failure.
    #[error("local voice model {voice} is unavailable: {reason}")]
    LocalModelUnavailable {
        /// Voice whose model failed.
        voice: String,
        /// Why the model cannot be used.
        reason: String,
    },

    /// The remote service could not be reached or the socket failed.
    #[error("network error: {0}")]
    Network(String),

    /// The request exceeded its hard timeout.
    #[error("synthesis timed out after {0:?}")]
    Timeout(Duration),

    /// The engine failed while producing audio.
    #[error("synthesis failed: {0}")]
    Synthesis(String),

    /// Reading or writing local data failed.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

impl TtsError {
    /// Stable machine-readable code, suitable for logs and integrations.
    pub fn code(&self) -> &'static str {
        match self {
            Self::EmptyText => "E_EMPTY_TEXT",
            Self::InvalidConfig { .. } => "E_CONFIG",
            Self::UnsupportedLanguage(_) => "E_LANGUAGE",
            Self::EngineUnavailable(_) => "E_UNAVAILABLE",
            Self::LocalModelUnavailable { .. } => "E_LOCAL_MODEL",
            Self::Network(_) => "E_NETWORK",
            Self::Timeout(_) => "E_TIMEOUT",
            Self::Synthesis(_) => "E_SYNTH",
            Self::Io(_) => "E_IO",
        }
    }

    /// Whether retrying the same request may succeed.
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            Self::Network(_) | Self::Timeout(_) | Self::Synthesis(_)
        )
    }
}

/// Convenience alias used across the workspace.
pub type TtsResult<T> = Result<T, TtsError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_stable() {
        assert_eq!(TtsError::EmptyText.code(), "E_EMPTY_TEXT");
        assert_eq!(
            TtsError::InvalidConfig {
                field: "voice",
                reason: "empty".to_owned()
            }
            .code(),
            "E_CONFIG"
        );
        assert_eq!(
            TtsError::UnsupportedLanguage(Language::English).code(),
            "E_LANGUAGE"
        );
        assert_eq!(
            TtsError::EngineUnavailable("x".into()).code(),
            "E_UNAVAILABLE"
        );
        assert_eq!(
            TtsError::LocalModelUnavailable {
                voice: "es_MX-claude-high".to_owned(),
                reason: "missing model.onnx".to_owned()
            }
            .code(),
            "E_LOCAL_MODEL"
        );
        assert_eq!(TtsError::Network("x".into()).code(), "E_NETWORK");
        assert_eq!(
            TtsError::Timeout(Duration::from_secs(1)).code(),
            "E_TIMEOUT"
        );
        assert_eq!(TtsError::Synthesis("x".into()).code(), "E_SYNTH");
        assert_eq!(TtsError::Io(std::io::Error::other("x")).code(), "E_IO");
    }

    #[test]
    fn only_transient_failures_are_retryable() {
        assert!(TtsError::Network("x".into()).is_retryable());
        assert!(TtsError::Timeout(Duration::from_secs(1)).is_retryable());
        assert!(TtsError::Synthesis("x".into()).is_retryable());
        assert!(!TtsError::EmptyText.is_retryable());
        assert!(!TtsError::EngineUnavailable("x".into()).is_retryable());
        assert!(!TtsError::LocalModelUnavailable {
            voice: "es".to_owned(),
            reason: "missing".to_owned()
        }
        .is_retryable());
    }
}
