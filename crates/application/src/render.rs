//! Resumable chapter rendering.
//!
//! A chapter is split into fragments, persisted, and synthesized with bounded
//! concurrency. Validated fragments are never synthesized again; a failed
//! fragment is recorded and retried on the next run while attempts remain.

use std::sync::Arc;
use std::time::Instant;

use sonovia_domain::{
    AudiobookStore, ChapterId, EngineChoice, FragmentRecord, FragmentState, Language,
    RenderProfile, RenderStamp, StoreError, TtsError, TtsResult,
};
use sonovia_text::{TextSegmenter, DEFAULT_MAX_SEGMENT_CHARS};
use tokio::task::JoinSet;

use crate::SpeechSynthesizer;

/// Bounded concurrency settings for one chapter render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderConfig {
    /// Fragments synthesized at the same time.
    pub concurrency: usize,
    /// Maximum characters per fragment.
    pub max_segment_chars: usize,
    /// Attempts allowed per fragment across runs.
    pub max_attempts: u32,
}

impl Default for RenderConfig {
    fn default() -> Self {
        Self {
            // Measured with 26 real Edge fragments on a clean database: four
            // workers halved the wall time of two and kept retries flat, while
            // six and eight raised p95 latency and retries. See ADR 0009.
            concurrency: 4,
            max_segment_chars: DEFAULT_MAX_SEGMENT_CHARS,
            max_attempts: 3,
        }
    }
}

impl RenderConfig {
    /// Validates the bounds before touching the store.
    ///
    /// # Errors
    ///
    /// Returns [`TtsError::InvalidConfig`] for zero or excessive values.
    pub fn validate(&self) -> TtsResult<()> {
        if !(1..=32).contains(&self.concurrency) {
            return Err(TtsError::InvalidConfig {
                field: "concurrency",
                reason: "must be between 1 and 32".to_owned(),
            });
        }
        if !(1..=10_000).contains(&self.max_segment_chars) {
            return Err(TtsError::InvalidConfig {
                field: "max_segment_chars",
                reason: "must be between 1 and 10,000".to_owned(),
            });
        }
        if !(1..=10).contains(&self.max_attempts) {
            return Err(TtsError::InvalidConfig {
                field: "max_attempts",
                reason: "must be between 1 and 10".to_owned(),
            });
        }
        Ok(())
    }

    /// Workers the engine can use.
    ///
    /// The offline engine reads one fragment at a time: it is CPU-bound and
    /// shares a single loaded model, so running more workers would only
    /// contend for it.
    pub const fn concurrency_for(&self, engine: EngineChoice) -> usize {
        match engine {
            EngineChoice::Edge => self.concurrency,
            EngineChoice::Local => 1,
        }
    }
}

/// Counts after one render run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderReport {
    /// Total fragments in the chapter.
    pub fragments: usize,
    /// Fragments that were already validated when the run started.
    pub already_validated: usize,
    /// Fragments validated during this run.
    pub newly_validated: usize,
    /// Fragments still failed after the run.
    pub failed: usize,
    /// Wall-clock duration of the synthesis phase.
    pub elapsed_ms: u64,
}

/// Failure that aborts a render run.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    /// The chapter has no readable text after trimming.
    #[error("the chapter has no readable text")]
    EmptyChapter,

    /// Configuration or preparation error.
    #[error(transparent)]
    Tts(#[from] TtsError),

    /// Persistence error.
    #[error(transparent)]
    Store(#[from] StoreError),

    /// The book or chapter could not be read.
    #[error(transparent)]
    Document(#[from] sonovia_domain::DocumentError),

    /// The chapter is already bound to another engine or voice.
    #[error("the chapter was rendered with a different profile: {field} is {stored:?}, requested {requested:?}")]
    ProfileMismatch {
        /// Field that differs.
        field: &'static str,
        /// Value stored when the chapter started rendering.
        stored: String,
        /// Value requested now.
        requested: String,
    },

    /// A worker task panicked or was cancelled.
    #[error("render worker failed: {0}")]
    Worker(String),
}

impl RenderError {
    /// Stable machine-readable code, suitable for logs and integrations.
    pub fn code(&self) -> &'static str {
        match self {
            Self::EmptyChapter => "E_RENDER_EMPTY",
            Self::Tts(error) => error.code(),
            Self::Store(error) => error.code(),
            Self::Document(error) => error.code(),
            Self::ProfileMismatch { .. } => "E_RENDER_PROFILE",
            Self::Worker(_) => "E_RENDER_TASK",
        }
    }
}

/// How a render treats fragments produced by a previous engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderMode {
    /// Resume the chapter only if it is bound to the engine in use. A chapter
    /// started with another engine fails with `E_RENDER_PROFILE` instead of
    /// mixing voices.
    Current,
    /// Finish the pending fragments with the engine the chapter started with.
    ///
    /// The caller must supply the synthesizer for the stored profile; this mode
    /// only states the intent, and [`bind_profile`] still refuses a mismatch.
    Finish,
    /// Delete the chapter fragments, its profile and its playback mark, then
    /// render the whole chapter with the engine in use.
    Restart,
}

impl RenderMode {
    /// Parses the name used by the command line and the webview.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "current" => Some(Self::Current),
            "finish" => Some(Self::Finish),
            "restart" => Some(Self::Restart),
            _ => None,
        }
    }

    /// Stable name used across the IPC boundary.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Finish => "finish",
            Self::Restart => "restart",
        }
    }
}

/// Renders a chapter into persisted fragments.
///
/// Fragments already in `Validated` state are skipped, so calling this function
/// again after an interrupted run resumes where it stopped. Per-fragment
/// failures are recorded in the store and do not abort the remaining work.
///
/// This is [`render_chapter_mode`] with [`RenderMode::Current`].
///
/// # Errors
///
/// Returns [`RenderError::EmptyChapter`] when the text is blank,
/// [`RenderError::Tts`] for invalid configuration, and [`RenderError::Store`]
/// when the database cannot be read or written. A panic in a worker is
/// reported as [`RenderError::Worker`].
pub async fn render_chapter(
    store: Arc<dyn AudiobookStore>,
    synthesizer: Arc<SpeechSynthesizer>,
    chapter: ChapterId,
    text: &str,
    config: &RenderConfig,
) -> Result<RenderReport, RenderError> {
    render_chapter_mode(
        store,
        synthesizer,
        chapter,
        text,
        config,
        RenderMode::Current,
    )
    .await
}

/// Renders a chapter with an explicit completion mode.
///
/// # Errors
///
/// Returns [`RenderError::EmptyChapter`] when the text is blank,
/// [`RenderError::Tts`] for invalid configuration, [`RenderError::Store`] when
/// the database cannot be read or written, and
/// [`RenderError::ProfileMismatch`] when the chapter belongs to another engine
/// and the mode is not [`RenderMode::Restart`].
pub async fn render_chapter_mode(
    store: Arc<dyn AudiobookStore>,
    synthesizer: Arc<SpeechSynthesizer>,
    chapter: ChapterId,
    text: &str,
    config: &RenderConfig,
    mode: RenderMode,
) -> Result<RenderReport, RenderError> {
    config.validate()?;
    let segmenter = TextSegmenter::new(config.max_segment_chars)?;
    let texts: Vec<String> = segmenter
        .split(text)
        .into_iter()
        .map(|segment| segment.text)
        .collect();
    if texts.is_empty() {
        return Err(RenderError::EmptyChapter);
    }

    if mode == RenderMode::Restart {
        store.reset_chapter(chapter)?;
    }
    store.sync_fragments(chapter, &texts)?;
    store.reset_interrupted(chapter)?;
    let snapshot = store.fragments(chapter)?;
    let already_validated = count_state(&snapshot, FragmentState::Validated);
    let failed = count_state(&snapshot, FragmentState::Failed);
    let total = snapshot.len();
    let eligible: Vec<FragmentRecord> = snapshot
        .into_iter()
        .filter(|fragment| is_eligible(fragment, config.max_attempts))
        .collect();

    // Nothing to generate: a chapter rendered with another engine is not an
    // error when its audio is already complete, and nothing must be rewritten.
    if eligible.is_empty() {
        return Ok(RenderReport {
            fragments: total,
            already_validated,
            newly_validated: 0,
            failed,
            elapsed_ms: 0,
        });
    }

    let profile = synthesizer.render_profile();
    bind_profile(store.as_ref(), chapter, &profile)?;

    let workers = config.concurrency_for(profile.engine);
    let ordered = order_by_language(synthesizer.as_ref(), eligible);
    let started = Instant::now();
    run_workers(
        Arc::clone(&store),
        synthesizer,
        ordered,
        workers,
        config.max_attempts,
    )
    .await?;
    let elapsed_ms = elapsed_ms(started);

    let final_snapshot = store.fragments(chapter)?;
    let validated = count_state(&final_snapshot, FragmentState::Validated);
    let failed = count_state(&final_snapshot, FragmentState::Failed);
    Ok(RenderReport {
        fragments: final_snapshot.len(),
        already_validated,
        newly_validated: validated.saturating_sub(already_validated),
        failed,
        elapsed_ms,
    })
}

fn is_eligible(fragment: &FragmentRecord, max_attempts: u32) -> bool {
    matches!(
        fragment.state,
        FragmentState::Pending | FragmentState::Failed
    ) && fragment.attempts < max_attempts
}

/// Binds a chapter to the engine and voices it starts rendering with.
///
/// The first render records the profile; later renders must match it. Voices
/// are compared only when the stored profile knows them, because audio
/// rendered before schema v4 does not.
fn bind_profile(
    store: &dyn AudiobookStore,
    chapter: ChapterId,
    requested: &RenderProfile,
) -> Result<(), RenderError> {
    let Some(stored) = store.chapter_profile(chapter)? else {
        store.set_chapter_profile(chapter, requested)?;
        return Ok(());
    };
    if stored.engine != requested.engine {
        return Err(profile_mismatch(
            "engine",
            stored.engine.as_str(),
            requested.engine.as_str(),
        ));
    }
    for (field, stored_voice, requested_voice) in [
        (
            "spanish_voice",
            stored.spanish_voice.as_ref(),
            requested.spanish_voice.as_ref(),
        ),
        (
            "english_voice",
            stored.english_voice.as_ref(),
            requested.english_voice.as_ref(),
        ),
    ] {
        if let (Some(stored_voice), Some(requested_voice)) = (stored_voice, requested_voice) {
            if stored_voice != requested_voice {
                return Err(profile_mismatch(
                    field,
                    stored_voice.as_str(),
                    requested_voice.as_str(),
                ));
            }
        }
    }
    Ok(())
}

fn profile_mismatch(field: &'static str, stored: &str, requested: &str) -> RenderError {
    RenderError::ProfileMismatch {
        field,
        stored: stored.to_owned(),
        requested: requested.to_owned(),
    }
}

/// Orders work so each voice is used in one contiguous block.
///
/// The offline engine holds one model at a time, so reading all Spanish
/// fragments and then all English ones costs at most two model loads per
/// chapter instead of one per fragment. The order inside each language is
/// stable, and fragments keep their index, so playback is unaffected.
fn order_by_language(
    synthesizer: &SpeechSynthesizer,
    fragments: Vec<FragmentRecord>,
) -> Vec<FragmentRecord> {
    let mut ranked: Vec<(u8, FragmentRecord)> = fragments
        .into_iter()
        .map(|fragment| {
            let rank = match synthesizer.detect_language(&fragment.text) {
                Language::Spanish => 0,
                Language::English => 1,
            };
            (rank, fragment)
        })
        .collect();
    // Stable, so fragments of the same language keep their reading order.
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, fragment)| fragment).collect()
}

fn count_state(fragments: &[FragmentRecord], state: FragmentState) -> usize {
    fragments
        .iter()
        .filter(|fragment| fragment.state == state)
        .count()
}

async fn run_workers(
    store: Arc<dyn AudiobookStore>,
    synthesizer: Arc<SpeechSynthesizer>,
    fragments: Vec<FragmentRecord>,
    concurrency: usize,
    max_attempts: u32,
) -> Result<(), RenderError> {
    let mut pending = fragments.into_iter();
    let mut workers = JoinSet::new();

    loop {
        while workers.len() < concurrency {
            let Some(fragment) = pending.next() else {
                break;
            };
            let store = Arc::clone(&store);
            let synthesizer = Arc::clone(&synthesizer);
            workers.spawn(async move {
                render_fragment(store, synthesizer, fragment, max_attempts).await
            });
        }
        if workers.is_empty() {
            break;
        }
        match workers.join_next().await {
            Some(Ok(Ok(()))) => {}
            Some(Ok(Err(error))) => return Err(error),
            Some(Err(error)) => return Err(RenderError::Worker(error.to_string())),
            None => break,
        }
    }
    Ok(())
}

async fn render_fragment(
    store: Arc<dyn AudiobookStore>,
    synthesizer: Arc<SpeechSynthesizer>,
    fragment: FragmentRecord,
    max_attempts: u32,
) -> Result<(), RenderError> {
    if !store.claim_fragment(fragment.id, max_attempts)? {
        return Ok(());
    }

    match synthesizer.synthesize(&fragment.text).await {
        Ok(report) => {
            let stamp = RenderStamp::new(synthesizer.engine_choice(), report.voice.clone());
            store.mark_validated(
                fragment.id,
                &report.audio.audio,
                report.metadata.duration_ms,
                &stamp,
            )?;
            tracing::debug!(fragment = fragment.index, "fragment validated");
        }
        Err(error) => {
            tracing::warn!(
                fragment = fragment.index,
                code = error.code(),
                error = %error,
                "fragment failed; it will be retried while attempts remain"
            );
            store.mark_failed(fragment.id, &format!("{}: {error}", error.code()))?;
        }
    }
    Ok(())
}

fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_bounded() {
        let config = RenderConfig::default();
        assert_eq!(config.concurrency, 4);
        assert_eq!(config.max_attempts, 3);
        assert_eq!(config.max_segment_chars, DEFAULT_MAX_SEGMENT_CHARS);
        config.validate().expect("defaults are valid");
    }

    #[test]
    fn rejects_invalid_bounds() {
        for config in [
            RenderConfig {
                concurrency: 0,
                ..RenderConfig::default()
            },
            RenderConfig {
                concurrency: 33,
                ..RenderConfig::default()
            },
            RenderConfig {
                max_segment_chars: 0,
                ..RenderConfig::default()
            },
            RenderConfig {
                max_attempts: 0,
                ..RenderConfig::default()
            },
        ] {
            assert!(config.validate().is_err());
        }
    }

    #[test]
    fn render_modes_round_trip_through_their_names() {
        for mode in [RenderMode::Current, RenderMode::Finish, RenderMode::Restart] {
            assert_eq!(RenderMode::parse(mode.as_str()), Some(mode));
        }
        assert_eq!(RenderMode::parse("restart "), None);
        assert_eq!(RenderMode::parse("magic"), None);
    }

    #[test]
    fn only_pending_or_failed_fragments_with_attempts_left_are_eligible() {
        let fragment = |state, attempts| FragmentRecord {
            id: sonovia_domain::FragmentId::new(1),
            index: 0,
            text: "uno.".to_owned(),
            state,
            audio_bytes: None,
            duration_ms: None,
            engine: None,
            voice: None,
            error: None,
            attempts,
        };

        assert!(is_eligible(&fragment(FragmentState::Pending, 0), 3));
        assert!(is_eligible(&fragment(FragmentState::Failed, 2), 3));
        assert!(!is_eligible(&fragment(FragmentState::Validated, 0), 3));
        assert!(!is_eligible(&fragment(FragmentState::Synthesizing, 1), 3));
        assert!(!is_eligible(&fragment(FragmentState::Failed, 3), 3));
    }

    #[test]
    fn the_offline_engine_runs_one_fragment_at_a_time() {
        let config = RenderConfig::default();
        assert_eq!(config.concurrency_for(EngineChoice::Edge), 4);
        assert_eq!(config.concurrency_for(EngineChoice::Local), 1);

        // The local cap does not depend on the configured Edge concurrency.
        let configured = RenderConfig {
            concurrency: 32,
            ..RenderConfig::default()
        };
        assert_eq!(configured.concurrency_for(EngineChoice::Local), 1);
    }

    #[test]
    fn render_error_codes_are_stable() {
        assert_eq!(RenderError::EmptyChapter.code(), "E_RENDER_EMPTY");
        assert_eq!(RenderError::Tts(TtsError::EmptyText).code(), "E_EMPTY_TEXT");
        assert_eq!(
            RenderError::Store(StoreError::NotFound {
                entity: "fragment",
                id: 1
            })
            .code(),
            "E_STORE_NOT_FOUND"
        );
        assert_eq!(
            RenderError::Worker("panic".to_owned()).code(),
            "E_RENDER_TASK"
        );
        assert_eq!(
            RenderError::ProfileMismatch {
                field: "engine",
                stored: "edge".to_owned(),
                requested: "local".to_owned(),
            }
            .code(),
            "E_RENDER_PROFILE"
        );
    }
}
