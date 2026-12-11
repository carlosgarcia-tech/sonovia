//! Contracts for assembling validated fragments into a chapter file.
//!
//! The domain states *what* an assembler must do; the concrete process or
//! library (FFmpeg today) lives in `sonovia-audio`.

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
/// asynchronous because the external process waits on the filesystem.
#[async_trait]
pub trait AudioAssembler: Send + Sync {
    /// Joins `fragments` in order and writes an MP3 file at `output`.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError::NoFragments`] or [`AudioError::EmptyFragment`]
    /// for invalid input, and a typed error when the tool is missing, fails
    /// or the output cannot be written.
    async fn assemble(
        &self,
        fragments: &[AudioFragment],
        output: &Path,
    ) -> AudioResult<AssembledAudio>;

    /// Reads the duration of an existing audio file in milliseconds.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError::Probe`] when the duration cannot be obtained.
    async fn probe_duration(&self, path: &Path) -> AudioResult<u64>;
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

    /// The external tool is not installed or not executable.
    #[error("audio tool {tool} is unavailable: {reason}")]
    Unavailable {
        /// Tool name, for example `ffmpeg`.
        tool: String,
        /// Underlying process or OS explanation.
        reason: String,
    },

    /// The external tool exited with a non-zero status.
    #[error("audio tool {tool} failed with status {status:?}: {stderr}")]
    Process {
        /// Tool name, for example `ffmpeg`.
        tool: String,
        /// Exit status, when the process produced one.
        status: Option<i32>,
        /// Captured standard error, trimmed.
        stderr: String,
    },

    /// The produced file did not report a usable duration.
    #[error("could not probe duration of {path}: {reason}")]
    Probe {
        /// File whose duration was requested.
        path: String,
        /// Explanation, for example unparsable output.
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
            Self::Unavailable { .. } => "E_AUDIO_UNAVAILABLE",
            Self::Process { .. } => "E_AUDIO_PROCESS",
            Self::Probe { .. } => "E_AUDIO_PROBE",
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
            AudioError::Unavailable {
                tool: "ffmpeg".to_owned(),
                reason: "missing".to_owned(),
            }
            .code(),
            "E_AUDIO_UNAVAILABLE"
        );
        assert_eq!(
            AudioError::Process {
                tool: "ffprobe".to_owned(),
                status: Some(1),
                stderr: "boom".to_owned(),
            }
            .code(),
            "E_AUDIO_PROCESS"
        );
        assert_eq!(
            AudioError::Probe {
                path: "a.mp3".to_owned(),
                reason: "nan".to_owned(),
            }
            .code(),
            "E_AUDIO_PROBE"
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
