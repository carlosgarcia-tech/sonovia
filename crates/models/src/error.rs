//! Errors raised while downloading, verifying or installing a voice model.

use std::path::PathBuf;

use thiserror::Error;

/// Failure that prevents a model from being installed.
///
/// Each variant maps to a stable code that the desktop shell forwards to the
/// webview, so the interface can offer a retry or a manual download instead of
/// a generic error.
#[derive(Debug, Error)]
pub enum ModelError {
    /// The user stopped the download.
    #[error("the model download was cancelled")]
    Cancelled,

    /// The server could not be reached, rejected the request or broke the
    /// connection before the archive was complete.
    #[error("network error while downloading {voice}: {reason}")]
    Network {
        /// Voice whose archive could not be downloaded.
        voice: String,
        /// Transport or HTTP status detail.
        reason: String,
    },

    /// The archive does not have the announced size.
    #[error("size mismatch for {voice}: expected {expected} bytes, got {actual}")]
    Size {
        /// Voice whose archive has an unexpected size.
        voice: String,
        /// Pinned size from the catalog.
        expected: u64,
        /// Bytes actually received.
        actual: u64,
    },

    /// The archive does not match the pinned SHA-256.
    #[error("checksum mismatch for {voice}: expected {expected}, got {actual}")]
    Checksum {
        /// Voice whose archive failed verification.
        voice: String,
        /// Pinned digest.
        expected: String,
        /// Digest of the received bytes.
        actual: String,
    },

    /// The archive is not a valid `.tar.bz2` or tries to escape the staging
    /// directory.
    #[error("cannot unpack the {voice} model: {reason}")]
    Archive {
        /// Voice whose archive cannot be unpacked.
        voice: String,
        /// Detail from the decompressor or the path check.
        reason: String,
    },

    /// The archive unpacked but does not contain a required file.
    #[error("the {voice} model is incomplete: {} is missing", path.display())]
    Incomplete {
        /// Voice whose model is incomplete.
        voice: String,
        /// File or directory that is missing or empty.
        path: PathBuf,
    },

    /// Filesystem failure while creating, reading or moving the model.
    #[error("{context}: {source}")]
    Io {
        /// Operation that failed.
        context: &'static str,
        /// Underlying filesystem error.
        #[source]
        source: std::io::Error,
    },
}

impl ModelError {
    /// Stable error code used across the IPC boundary.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Cancelled => "E_MODEL_CANCELLED",
            Self::Network { .. } => "E_MODEL_NETWORK",
            Self::Size { .. } | Self::Checksum { .. } => "E_MODEL_CHECKSUM",
            Self::Archive { .. } | Self::Incomplete { .. } => "E_MODEL_ARCHIVE",
            Self::Io { .. } => "E_MODEL_IO",
        }
    }
}

pub(crate) fn io(context: &'static str, source: std::io::Error) -> ModelError {
    ModelError::Io { context, source }
}
