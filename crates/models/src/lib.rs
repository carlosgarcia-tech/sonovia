//! Offline voice models for Sonovia: catalog, download and installation.
//!
//! The app does not ship the Piper models in the installer. When the user
//! activates the offline voice this crate downloads the two archives, checks
//! their pinned size and SHA-256, unpacks them into a staging directory and
//! only then moves them into the model root. A cancelled, truncated or corrupt
//! download therefore never leaves a directory that the engine would accept.
//!
//! The archive is shared through [`DownloadControl`]; the blocking download
//! checks it between chunks and between archive entries.

mod download;
mod error;
mod spec;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

pub use download::{DownloadControl, ModelProgress, Phase};
pub use error::ModelError;
pub use spec::{catalog, ModelSpec, ModelStatus, ENGLISH_VOICE, SPANISH_VOICE};

/// Model root with one directory per voice.
pub struct ModelManager {
    root: PathBuf,
}

impl ModelManager {
    /// Creates a manager for a directory such as `<app data>/models`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Directory that holds the voice subdirectories.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Reports which voices are missing and how much a download would transfer.
    pub fn status(&self) -> ModelStatus {
        spec::status(&self.root)
    }

    /// Downloads, verifies and installs every missing voice.
    ///
    /// `on_progress` is called from the downloading thread. Returning from this
    /// method means both voices are installed; any error leaves the model root
    /// exactly as it was, except for voices installed earlier in the same run.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError`] when the download is cancelled, the network
    /// fails, the archive does not match the pinned size or digest, or the
    /// unpacked files are incomplete.
    pub fn download_missing<F>(
        &self,
        control: &DownloadControl,
        mut on_progress: F,
    ) -> Result<(), ModelError>
    where
        F: FnMut(ModelProgress),
    {
        let plan = spec::plan(&self.root);
        if plan.is_empty() {
            return Ok(());
        }
        download::run(&self.root, &plan, control, &mut on_progress)
    }
}
