//! Errors crossing the Tauri IPC boundary.
//!
//! Commands return a typed [`CommandError`] instead of a string so the UI can
//! show a stable code and a readable message. The code matches the error codes
//! already used by the CLI and the application layer.

use serde::Serialize;
use sonovia_application::{AssemblyError, PlayerError, RenderError};
use sonovia_domain::{DocumentError, StoreError, TtsError};
use sonovia_models::ModelError;

/// Failure returned to the frontend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandError {
    /// Stable machine-readable code, for example `E_PLAYER_NO_BOOK`.
    pub code: String,
    /// Human-readable explanation.
    pub message: String,
}

impl CommandError {
    /// Builds an error from a code and a message.
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }

    /// Wraps a filesystem failure with the operation that failed.
    pub fn io(context: &'static str, error: std::io::Error) -> Self {
        Self::new("E_IO", format!("{context}: {error}"))
    }
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl From<PlayerError> for CommandError {
    fn from(error: PlayerError) -> Self {
        Self::new(error.code(), error.to_string())
    }
}

impl From<RenderError> for CommandError {
    fn from(error: RenderError) -> Self {
        Self::new(error.code(), error.to_string())
    }
}

impl From<AssemblyError> for CommandError {
    fn from(error: AssemblyError) -> Self {
        Self::new(error.code(), error.to_string())
    }
}

impl From<DocumentError> for CommandError {
    fn from(error: DocumentError) -> Self {
        Self::new(error.code(), error.to_string())
    }
}

impl From<StoreError> for CommandError {
    fn from(error: StoreError) -> Self {
        Self::new(error.code(), error.to_string())
    }
}

impl From<TtsError> for CommandError {
    fn from(error: TtsError) -> Self {
        Self::new(error.code(), error.to_string())
    }
}

impl From<ModelError> for CommandError {
    fn from(error: ModelError) -> Self {
        Self::new(error.code(), error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_application_code() {
        let error = CommandError::from(PlayerError::UnsafeFile {
            file: "../escape.mp3".to_owned(),
        });
        assert_eq!(error.code, "E_PLAYER_UNSAFE_FILE");
        assert!(error.message.contains("../escape.mp3"));
    }

    #[test]
    fn io_errors_use_the_shared_code() {
        let error = CommandError::io("read book", std::io::Error::other("boom"));
        assert_eq!(error.code, "E_IO");
        assert!(error.message.starts_with("read book:"));
    }
}
