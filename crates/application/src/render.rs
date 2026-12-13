//! Resumable chapter rendering.
//!
//! A chapter is split into fragments, persisted, and synthesized with bounded
//! concurrency. Validated fragments are never synthesized again; a failed
//! fragment is recorded and retried on the next run while attempts remain.

use std::sync::Arc;
use std::time::Instant;

use sonovia_domain::{
    AudiobookStore, ChapterId, FragmentRecord, FragmentState, StoreError, TtsError, TtsResult,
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
            Self::Worker(_) => "E_RENDER_TASK",
        }
    }
}

/// Renders a chapter into persisted fragments.
///
/// Fragments already in `Validated` state are skipped, so calling this function
/// again after an interrupted run resumes where it stopped. Per-fragment
/// failures are recorded in the store and do not abort the remaining work.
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

    store.sync_fragments(chapter, &texts)?;
    store.reset_interrupted(chapter)?;
    let snapshot = store.fragments(chapter)?;
    let already_validated = count_state(&snapshot, FragmentState::Validated);
    let eligible: Vec<FragmentRecord> = snapshot
        .into_iter()
        .filter(|fragment| is_eligible(fragment, config.max_attempts))
        .collect();

    let started = Instant::now();
    run_workers(
        Arc::clone(&store),
        synthesizer,
        eligible,
        config.concurrency,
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
            store.mark_validated(
                fragment.id,
                &report.audio.audio,
                report.metadata.duration_ms,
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
    fn only_pending_or_failed_fragments_with_attempts_left_are_eligible() {
        let fragment = |state, attempts| FragmentRecord {
            id: sonovia_domain::FragmentId::new(1),
            index: 0,
            text: "uno.".to_owned(),
            state,
            audio_bytes: None,
            duration_ms: None,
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
    }
}
