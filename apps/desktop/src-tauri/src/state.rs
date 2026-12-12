//! State shared by every command.
//!
//! The shell owns one SQLite connection and one synthesizer. Commands borrow
//! them instead of rebuilding configuration on each invocation.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use sonovia_application::{SpeechSynthesizer, SynthesisConfig};
use sonovia_domain::AudiobookStore;
use sonovia_persistence::SqliteStore;
use sonovia_tts::{EdgeConfig, EdgeTtsEngine, RetryConfig, RetryingEngine};

/// Database file created inside the application data directory.
pub const DATABASE_FILE: &str = "sonovia.db";

/// Directory that receives per-book audio and manifests.
pub const AUDIO_DIR: &str = "audio";

/// Dependencies resolved once at startup.
pub struct AppState {
    /// Persistent store, shared with the render and assembly use cases.
    pub store: Arc<SqliteStore>,
    /// Configured synthesis pipeline.
    pub synthesizer: Arc<SpeechSynthesizer>,
    /// Root of the per-book audio directories.
    pub output_root: PathBuf,
}

impl AppState {
    /// Opens the store and builds the default synthesizer.
    ///
    /// # Errors
    ///
    /// Returns any storage, configuration or filesystem error that prevents
    /// the application from working.
    pub fn new(data_dir: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        std::fs::create_dir_all(data_dir)?;
        let store = Arc::new(SqliteStore::open(data_dir.join(DATABASE_FILE))?);
        let edge = EdgeTtsEngine::new(EdgeConfig::default())?;
        let retrying = RetryingEngine::new(edge, RetryConfig::default())?;
        let synthesizer = Arc::new(SpeechSynthesizer::new(
            Arc::new(retrying),
            SynthesisConfig::default(),
        )?);
        Ok(Self {
            store,
            synthesizer,
            output_root: data_dir.join(AUDIO_DIR),
        })
    }

    /// Store as the storage trait, for the render use case.
    pub fn audiobook_store(&self) -> Arc<dyn AudiobookStore> {
        self.store.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_the_database_and_audio_root() {
        let directory = tempfile::tempdir().expect("temp dir");
        let state = AppState::new(directory.path()).expect("state");
        assert!(directory.path().join(DATABASE_FILE).is_file());
        assert_eq!(state.output_root, directory.path().join(AUDIO_DIR));
    }
}
