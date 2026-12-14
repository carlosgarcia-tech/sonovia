//! State shared by every command.
//!
//! The shell owns one SQLite connection and one synthesizer. Commands borrow
//! them instead of rebuilding configuration on each invocation. The engine
//! choice is persisted in the store and can change at runtime, so the
//! synthesizer lives behind a lock that is replaced as a whole.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use sonovia_application::{SpeechSynthesizer, SynthesisConfig};
use sonovia_domain::{AudiobookStore, EngineChoice, SettingsStore, TtsError, TtsResult};
use sonovia_models::{DownloadControl, ModelManager, ModelProgress, ModelStatus};
use sonovia_persistence::SqliteStore;
use sonovia_tts::{EdgeConfig, EdgeTtsEngine, RetryConfig, RetryingEngine};

use crate::error::CommandError;

/// Database file created inside the application data directory.
pub const DATABASE_FILE: &str = "sonovia.db";

/// Directory that receives per-book audio and manifests.
pub const AUDIO_DIR: &str = "audio";

/// Directory that holds one subdirectory per offline voice.
pub const LOCAL_MODELS_DIR: &str = "models";

/// Dependencies resolved once at startup.
pub struct AppState {
    /// Persistent store, shared with the render and assembly use cases.
    pub store: Arc<SqliteStore>,
    /// Root of the per-book audio directories.
    pub output_root: PathBuf,
    /// Root of the offline voice models.
    pub model_root: PathBuf,
    synthesizer: RwLock<Option<Arc<SpeechSynthesizer>>>,
    engine: RwLock<EngineChoice>,
    download: Mutex<Option<Arc<DownloadControl>>>,
    rendering: Arc<AtomicBool>,
}

/// Keeps the render slot taken until the chapter command finishes.
///
/// Dropping it on success, failure or panic releases the slot, so a failed
/// render never blocks the next attempt.
pub struct RenderReservation(Arc<AtomicBool>);

impl Drop for RenderReservation {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl AppState {
    /// Opens the store and builds the synthesizer for the stored engine.
    ///
    /// A stored offline engine whose models are missing does not abort startup:
    /// the choice is kept, [`Self::synthesizer`] reports `E_LOCAL_MODEL` and the
    /// interface offers the download. Any other configuration error still
    /// fails, so the app never falls back to Edge on its own.
    ///
    /// # Errors
    ///
    /// Returns any storage, configuration or filesystem error that prevents
    /// the application from working. A stored offline engine in a build that
    /// does not include it is an error, never a silent fallback to Edge.
    pub fn new(data_dir: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        std::fs::create_dir_all(data_dir)?;
        let store = Arc::new(SqliteStore::open(data_dir.join(DATABASE_FILE))?);
        let engine = store.engine()?;
        let model_root = data_dir.join(LOCAL_MODELS_DIR);
        let synthesizer = match build_synthesizer(engine, &model_root) {
            Ok(synthesizer) => Some(Arc::new(synthesizer)),
            Err(TtsError::LocalModelUnavailable { .. }) => None,
            Err(error) => return Err(Box::new(error)),
        };
        Ok(Self {
            store,
            output_root: data_dir.join(AUDIO_DIR),
            model_root,
            synthesizer: RwLock::new(synthesizer),
            engine: RwLock::new(engine),
            download: Mutex::new(None),
            rendering: Arc::new(AtomicBool::new(false)),
        })
    }

    /// Store as the storage trait, for the render use case.
    pub fn audiobook_store(&self) -> Arc<dyn AudiobookStore> {
        self.store.clone()
    }

    /// Engine new renders will use.
    pub fn engine(&self) -> EngineChoice {
        *self
            .engine
            .read()
            .expect("the engine lock is not poisoned by a panic in a reader")
    }

    /// Synthesis pipeline for the current engine.
    ///
    /// # Errors
    ///
    /// Returns `E_LOCAL_MODEL` when the stored engine is `local` but its models
    /// were not downloaded yet. The caller must not fall back to Edge.
    pub fn synthesizer(&self) -> Result<Arc<SpeechSynthesizer>, CommandError> {
        self.synthesizer
            .read()
            .expect("the synthesizer lock is not poisoned by a panic in a reader")
            .clone()
            .ok_or_else(|| {
                CommandError::new(
                    "E_LOCAL_MODEL",
                    "the offline voice models are missing; download them before rendering",
                )
            })
    }

    /// Synthesis pipeline for one engine, which may differ from the current one.
    ///
    /// Finishing a chapter started with another voice needs the engine it
    /// started with. The current synthesizer is reused when the engines match;
    /// otherwise a new one is built, so the offline path still reports
    /// `E_LOCAL_MODEL` when the stored voice has no models.
    ///
    /// # Errors
    ///
    /// Returns `E_LOCAL_MODEL` for a missing offline model, `E_CONFIG` when
    /// this build cannot provide the engine, or the same errors as
    /// [`Self::synthesizer`].
    pub fn synthesizer_for(
        &self,
        engine: EngineChoice,
    ) -> Result<Arc<SpeechSynthesizer>, CommandError> {
        if self.engine() == engine {
            return self.synthesizer();
        }
        Ok(Arc::new(build_synthesizer(engine, &self.model_root)?))
    }

    /// Installation state of the two offline voices.
    pub fn model_status(&self) -> ModelStatus {
        ModelManager::new(&self.model_root).status()
    }

    /// Takes the single render slot shared by every window.
    ///
    /// The offline engine holds one model and the desktop shows global
    /// progress, so two chapters must never render at once even from different
    /// windows.
    ///
    /// # Errors
    ///
    /// Returns `E_RENDER_BUSY` when another chapter is already rendering.
    pub fn begin_render(&self) -> Result<RenderReservation, CommandError> {
        if self.rendering.swap(true, Ordering::AcqRel) {
            return Err(CommandError::new(
                "E_RENDER_BUSY",
                "another chapter is already rendering; wait for it to finish",
            ));
        }
        Ok(RenderReservation(Arc::clone(&self.rendering)))
    }

    /// Registers a running download and returns its cancellation handle.
    ///
    /// # Errors
    ///
    /// Returns `E_MODEL_BUSY` when another download is already running.
    pub fn begin_download(&self) -> Result<Arc<DownloadControl>, CommandError> {
        let mut slot = self
            .download
            .lock()
            .expect("the download lock is not poisoned by a panic in a reader");
        if slot.is_some() {
            return Err(CommandError::new(
                "E_MODEL_BUSY",
                "another model download is already running",
            ));
        }
        let control = Arc::new(DownloadControl::new());
        *slot = Some(Arc::clone(&control));
        Ok(control)
    }

    /// Forgets the running download. Safe to call when none is running.
    fn end_download(&self) {
        let mut slot = self
            .download
            .lock()
            .expect("the download lock is not poisoned by a panic in a reader");
        *slot = None;
    }

    /// Asks the running download, if any, to stop after the current chunk.
    pub fn cancel_download(&self) {
        let slot = self
            .download
            .lock()
            .expect("the download lock is not poisoned by a panic in a reader");
        if let Some(control) = slot.as_ref() {
            control.cancel();
        }
    }

    /// Downloads, verifies and installs every missing voice.
    ///
    /// The download lock is released even when the run fails, and a successful
    /// run rebuilds the offline synthesizer so the app can render without a
    /// restart.
    ///
    /// # Errors
    ///
    /// Returns the [`CommandError`] reported by `sonovia-models` when the
    /// transfer fails, is cancelled or the archive is not valid.
    pub fn install_models<F>(
        &self,
        control: &DownloadControl,
        on_progress: F,
    ) -> Result<(), CommandError>
    where
        F: FnMut(ModelProgress),
    {
        let manager = ModelManager::new(&self.model_root);
        let result = manager.download_missing(control, on_progress);
        self.end_download();
        result?;
        self.refresh_synthesizer()
    }

    /// Rebuilds the offline pipeline after a download.
    ///
    /// Only the offline engine needs this: Edge reads nothing from the model
    /// root, so switching to it is unaffected.
    fn refresh_synthesizer(&self) -> Result<(), CommandError> {
        if self.engine() != EngineChoice::Local {
            return Ok(());
        }
        let synthesizer = Arc::new(build_synthesizer(EngineChoice::Local, &self.model_root)?);
        *self
            .synthesizer
            .write()
            .expect("the synthesizer lock is not poisoned by a panic in a writer") =
            Some(synthesizer);
        Ok(())
    }

    /// Switches engines, persists the choice and keeps it for later sessions.
    ///
    /// The new synthesizer is built before anything is written, so a failure
    /// leaves the previous engine and the stored setting untouched.
    ///
    /// # Errors
    ///
    /// Returns `E_CONFIG` when this build cannot provide the requested engine,
    /// `E_LOCAL_MODEL` when the offline models are missing, and
    /// [`sonovia_domain::StoreError`] when the choice cannot be persisted.
    pub fn set_engine(&self, engine: EngineChoice) -> Result<(), CommandError> {
        if self.engine() == engine {
            return Ok(());
        }
        let synthesizer = Arc::new(build_synthesizer(engine, &self.model_root)?);
        self.store.set_engine(engine)?;
        *self
            .engine
            .write()
            .expect("the engine lock is not poisoned by a panic in a reader") = engine;
        *self
            .synthesizer
            .write()
            .expect("the synthesizer lock is not poisoned by a panic in a reader") =
            Some(synthesizer);
        Ok(())
    }
}

/// Builds the pipeline for one engine.
///
/// Edge is always available and is the default. The offline engine is part of
/// the normal build (the `local` feature is enabled by default) and links
/// espeak-ng, so Sonovia is distributed under GPL-3.0-or-later.
fn build_synthesizer(engine: EngineChoice, model_root: &Path) -> TtsResult<SpeechSynthesizer> {
    match engine {
        EngineChoice::Edge => {
            let edge = EdgeTtsEngine::new(EdgeConfig::default())?;
            let retrying = RetryingEngine::new(edge, RetryConfig::default())?;
            SpeechSynthesizer::new(Arc::new(retrying), SynthesisConfig::default())
        }
        EngineChoice::Local => build_local_synthesizer(model_root),
    }
}

/// Builds the offline pipeline from the model directory.
///
/// The voices are checked before the engine is built, so switching to offline
/// without downloading the models fails with a message that names what is
/// missing instead of persisting a choice that cannot render.
#[cfg(feature = "local")]
fn build_local_synthesizer(model_root: &Path) -> TtsResult<SpeechSynthesizer> {
    use sonovia_tts::{LocalConfig, LocalTtsEngine};

    let config = LocalConfig::with_model_root(model_root);
    config.require_available()?;
    let engine = LocalTtsEngine::new(config)?;
    SpeechSynthesizer::new(Arc::new(engine), SynthesisConfig::offline())
}

/// Builds the offline pipeline, which this build does not include.
#[cfg(not(feature = "local"))]
fn build_local_synthesizer(_model_root: &Path) -> TtsResult<SpeechSynthesizer> {
    Err(sonovia_domain::TtsError::InvalidConfig {
        field: "engine",
        reason: "this build has no offline engine; use a build compiled with the `local` feature"
            .to_owned(),
    })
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
        assert_eq!(state.model_root, directory.path().join(LOCAL_MODELS_DIR));
        assert_eq!(state.engine(), EngineChoice::Edge);
    }

    #[test]
    fn setting_the_current_engine_again_is_a_no_op() {
        let directory = tempfile::tempdir().expect("temp dir");
        let state = AppState::new(directory.path()).expect("state");
        state.set_engine(EngineChoice::Edge).expect("same engine");
        assert_eq!(state.engine(), EngineChoice::Edge);
    }

    #[test]
    #[cfg(not(feature = "local"))]
    fn the_offline_engine_is_not_available_in_this_build() {
        let directory = tempfile::tempdir().expect("temp dir");
        let state = AppState::new(directory.path()).expect("state");
        let error = state
            .set_engine(EngineChoice::Local)
            .expect_err("the local feature is off");
        assert_eq!(error.code, "E_CONFIG");
        assert_eq!(
            state.engine(),
            EngineChoice::Edge,
            "a failed switch must keep the working engine"
        );
        assert_eq!(
            state.store.engine().expect("setting"),
            EngineChoice::Edge,
            "a failed switch must not persist the choice"
        );
    }

    #[test]
    #[cfg(feature = "local")]
    fn missing_offline_models_keep_the_previous_engine() {
        let directory = tempfile::tempdir().expect("temp dir");
        let state = AppState::new(directory.path()).expect("state");
        let error = state
            .set_engine(EngineChoice::Local)
            .expect_err("the models were never downloaded");
        assert_eq!(error.code, "E_LOCAL_MODEL");
        assert!(
            error.message.contains("model.onnx"),
            "the message must name a missing file: {}",
            error.message
        );
        assert_eq!(state.engine(), EngineChoice::Edge);
        assert_eq!(
            state.store.engine().expect("setting"),
            EngineChoice::Edge,
            "a failed switch must not persist the choice"
        );
    }

    #[test]
    fn a_second_download_is_rejected_while_one_runs() {
        let directory = tempfile::tempdir().expect("temp dir");
        let state = AppState::new(directory.path()).expect("state");
        let control = state.begin_download().expect("first download");
        let error = state
            .begin_download()
            .expect_err("a download is already running");
        assert_eq!(error.code, "E_MODEL_BUSY");
        assert!(!control.is_cancelled());

        state.cancel_download();
        assert!(
            control.is_cancelled(),
            "the running download is told to stop"
        );
    }

    #[test]
    fn a_cancelled_download_releases_the_lock() {
        let directory = tempfile::tempdir().expect("temp dir");
        let state = AppState::new(directory.path()).expect("state");
        let control = state.begin_download().expect("begin");
        control.cancel();

        let error = state
            .install_models(&control, |_| {})
            .expect_err("cancelled before any byte");
        assert_eq!(error.code, "E_MODEL_CANCELLED");
        state
            .begin_download()
            .expect("the cancelled run released the lock");
    }

    #[test]
    fn the_model_status_starts_with_both_voices_missing() {
        let directory = tempfile::tempdir().expect("temp dir");
        let state = AppState::new(directory.path()).expect("state");
        let status = state.model_status();
        assert!(!status.installed);
        assert_eq!(status.required_bytes, status.total_bytes);
        assert_eq!(status.missing.len(), 2);
    }

    #[test]
    fn a_second_render_is_rejected_while_one_runs() {
        let directory = tempfile::tempdir().expect("temp dir");
        let state = AppState::new(directory.path()).expect("state");
        let reservation = state.begin_render().expect("first render");
        let error = state
            .begin_render()
            .err()
            .expect("a render is already running");
        assert_eq!(error.code, "E_RENDER_BUSY");

        drop(reservation);
        state
            .begin_render()
            .expect("finishing the first render releases the slot");
    }

    #[test]
    fn a_synthesizer_for_the_current_engine_is_reused() {
        let directory = tempfile::tempdir().expect("temp dir");
        let state = AppState::new(directory.path()).expect("state");
        let first = state.synthesizer().expect("edge is always available");
        let second = state
            .synthesizer_for(EngineChoice::Edge)
            .expect("edge is always available");
        assert!(Arc::ptr_eq(&first, &second), "no needless rebuild");
    }

    #[test]
    #[cfg(feature = "local")]
    fn finishing_a_local_chapter_reports_missing_models() {
        let directory = tempfile::tempdir().expect("temp dir");
        let state = AppState::new(directory.path()).expect("state");
        let error = state
            .synthesizer_for(EngineChoice::Local)
            .err()
            .expect("the models were never downloaded");
        assert_eq!(error.code, "E_LOCAL_MODEL");
    }
}
