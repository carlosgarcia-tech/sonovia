//! Contracts for assembling validated fragments into a chapter file.
//!
//! The domain states *what* an assembler must do; the concrete implementation
//! lives in `sonovia-audio`.

use std::path::Path;

use async_trait::async_trait;

/// One validated fragment ready to be concatenated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioFragment {
    /// Zero-based position inside the chapter.
    pub index: usize,
    /// Encoded MP3 bytes.
    pub audio: Vec<u8>,
}

/// Metrics returned after a successful assembly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssembledAudio {
    /// Size of the written file in bytes.
    pub bytes: u64,
    /// Duration measured from the produced file.
    pub duration_ms: u64,
}

/// Concatenates fragments and measures the produced audio.
///
/// Implementations must be safe to share across threads. Assembly is
/// asynchronous because writing the chapter touches the filesystem.
#[async_trait]
pub trait AudioAssembler: Send + Sync {
    /// Joins `fragments` in order and writes an MP3 file at `output`.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError::NoFragments`] or [`AudioError::EmptyFragment`]
    /// for invalid input, [`AudioError::Format`] when a fragment is not a
    /// usable MP3 stream, and [`AudioError::Io`] when the output cannot be
    /// written.
    async fn assemble(
        &self,
        fragments: &[AudioFragment],
        output: &Path,
    ) -> AudioResult<AssembledAudio>;
}

/// Failure produced while assembling or probing audio.
#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    /// There was nothing to concatenate.
    #[error("no fragments were provided for assembly")]
    NoFragments,

    /// A fragment carried no audio bytes.
    #[error("fragment {index} has no audio to assemble")]
    EmptyFragment {
        /// Index of the offending fragment.
        index: usize,
    },

    /// A fragment is not a usable MP3 stream.
    #[error("fragment {index} is not a usable MP3 stream: {reason}")]
    Format {
        /// Index of the offending fragment.
        index: usize,
        /// Explanation, for example an invalid frame at a byte offset.
        reason: String,
    },

    /// A temporary or output file could not be read or written.
    #[error("audio I/O error in {context}: {reason}")]
    Io {
        /// Operation that failed.
        context: &'static str,
        /// Underlying OS explanation.
        reason: String,
    },
}

impl AudioError {
    /// Stable machine-readable code, suitable for logs and integrations.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoFragments => "E_AUDIO_EMPTY",
            Self::EmptyFragment { .. } => "E_AUDIO_FRAGMENT",
            Self::Format { .. } => "E_AUDIO_FORMAT",
            Self::Io { .. } => "E_AUDIO_IO",
        }
    }
}

/// Convenience alias used by audio adapters and callers.
pub type AudioResult<T> = Result<T, AudioError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_stable() {
        assert_eq!(AudioError::NoFragments.code(), "E_AUDIO_EMPTY");
        assert_eq!(
            AudioError::EmptyFragment { index: 2 }.code(),
            "E_AUDIO_FRAGMENT"
        );
        assert_eq!(
            AudioError::Format {
                index: 1,
                reason: "invalid frame".to_owned(),
            }
            .code(),
            "E_AUDIO_FORMAT"
        );
        assert_eq!(
            AudioError::Io {
                context: "write",
                reason: "denied".to_owned(),
            }
            .code(),
            "E_AUDIO_IO"
        );
    }
}
