//! Persistence contracts for resumable audiobook generation.
//!
//! The domain defines *what* a store must guarantee; the SQLite adapter and its
//! schema live in `sonovia-persistence`. Identifiers are opaque newtypes so a
//! book id cannot be passed where a chapter id is expected.

use crate::{DocumentFormat, EngineChoice, RenderProfile, RenderStamp, StoreResult, VoiceId};

/// Opaque book identifier assigned by the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BookId(i64);

impl BookId {
    /// Wraps a positive identifier read from storage.
    pub const fn new(value: i64) -> Self {
        Self(value)
    }

    /// Raw value used by storage adapters.
    pub const fn get(self) -> i64 {
        self.0
    }
}

/// Opaque chapter identifier assigned by the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChapterId(i64);

impl ChapterId {
    /// Wraps a positive identifier read from storage.
    pub const fn new(value: i64) -> Self {
        Self(value)
    }

    /// Raw value used by storage adapters.
    pub const fn get(self) -> i64 {
        self.0
    }
}

/// Opaque fragment identifier assigned by the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FragmentId(i64);

impl FragmentId {
    /// Wraps a positive identifier read from storage.
    pub const fn new(value: i64) -> Self {
        Self(value)
    }

    /// Raw value used by storage adapters.
    pub const fn get(self) -> i64 {
        self.0
    }
}

/// Lifecycle of one text fragment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FragmentState {
    /// Waiting for its first synthesis attempt.
    Pending,
    /// Claimed by a worker; a crash in this state is recoverable.
    Synthesizing,
    /// Audio was produced and is persisted.
    Validated,
    /// The last attempt failed; it can be retried while attempts remain.
    Failed,
}

impl FragmentState {
    /// Stable name stored in the database.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Synthesizing => "synthesizing",
            Self::Validated => "validated",
            Self::Failed => "failed",
        }
    }

    /// Parses a state written by [`Self::as_str`].
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "synthesizing" => Some(Self::Synthesizing),
            "validated" => Some(Self::Validated),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

/// Book data persisted once and updated when metadata or the source changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookRecord {
    /// Absolute path that identifies the source file.
    pub path: String,
    /// Container format.
    pub format: DocumentFormat,
    /// Main title, when declared.
    pub title: Option<String>,
    /// Authors in declaration order.
    pub authors: Vec<String>,
    /// Primary language tag, when declared.
    pub language: Option<String>,
    /// Publisher, when declared.
    pub publisher: Option<String>,
}

/// One chapter and its extracted text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterRecord {
    /// One-based position in the reading order.
    pub index: usize,
    /// Stable parser key.
    pub parser_id: String,
    /// Human-readable title.
    pub title: String,
    /// One-based nesting level.
    pub level: u8,
    /// Plain text used to build the fragments.
    pub text: String,
}

/// A fragment as returned by the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FragmentRecord {
    /// Store identifier.
    pub id: FragmentId,
    /// Zero-based position inside the chapter.
    pub index: usize,
    /// Text to synthesize.
    pub text: String,
    /// Current lifecycle state.
    pub state: FragmentState,
    /// Size of the persisted audio, when there is audio.
    pub audio_bytes: Option<usize>,
    /// Duration derived from the engine boundaries, when available.
    pub duration_ms: Option<u64>,
    /// Engine that produced the stored audio, when known.
    pub engine: Option<EngineChoice>,
    /// Voice that produced the stored audio, when known.
    pub voice: Option<VoiceId>,
    /// Last failure message, when the state is `Failed`.
    pub error: Option<String>,
    /// Number of synthesis attempts already consumed.
    pub attempts: u32,
}

/// Storage contract used by the renderer and by later assembly stages.
///
/// Implementations must be safe to share across threads. Methods take `&self`
/// because the adapter owns its synchronization; callers do not need to wrap
/// the trait object in another lock.
pub trait AudiobookStore: Send + Sync {
    /// Inserts a book or updates the metadata of the existing path.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError`] when the database cannot be written.
    fn upsert_book(&self, book: &BookRecord) -> StoreResult<BookId>;

    /// Inserts or updates a chapter. When its text changes, fragments that
    /// belonged to the previous text are removed so stale audio is never
    /// reused.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError`] when the database cannot be written.
    fn upsert_chapter(&self, book: BookId, chapter: &ChapterRecord) -> StoreResult<ChapterId>;

    /// Ensures one row per fragment text and returns every fragment in order.
    ///
    /// Existing fragments keep their state and audio, which is what makes
    /// resuming free: validated work is never discarded.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError`] when the database cannot be read or
    /// written.
    fn sync_fragments(
        &self,
        chapter: ChapterId,
        texts: &[String],
    ) -> StoreResult<Vec<FragmentRecord>>;

    /// Turns fragments left in `Synthesizing` by a crashed run back to
    /// `Pending`. Returns how many rows were recovered.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError`] when the database cannot be written.
    fn reset_interrupted(&self, chapter: ChapterId) -> StoreResult<usize>;

    /// Atomically claims a pending or failed fragment while attempts remain.
    ///
    /// Returns `false` when another worker claimed it, it is already validated,
    /// or the attempt limit was reached.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError`] when the database cannot be written.
    fn claim_fragment(&self, fragment: FragmentId, max_attempts: u32) -> StoreResult<bool>;

    /// Stores the audio of a successful synthesis.
    ///
    /// The stamp records which engine and voice produced the audio, so the
    /// chapter can be audited without reading the render profile.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError::NotFound`] when the fragment does not exist
    /// or another storage error.
    fn mark_validated(
        &self,
        fragment: FragmentId,
        audio: &[u8],
        duration_ms: Option<u64>,
        stamp: &RenderStamp,
    ) -> StoreResult<()>;

    /// Records a failed attempt and clears any previous audio.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError::NotFound`] when the fragment does not exist
    /// or another storage error.
    fn mark_failed(&self, fragment: FragmentId, message: &str) -> StoreResult<()>;

    /// Returns every fragment of a chapter ordered by index.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError`] when the database cannot be read.
    fn fragments(&self, chapter: ChapterId) -> StoreResult<Vec<FragmentRecord>>;

    /// Returns the persisted audio of one fragment, if any.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError::NotFound`] when the fragment does not exist
    /// or another storage error.
    fn audio(&self, fragment: FragmentId) -> StoreResult<Option<Vec<u8>>>;

    /// Returns the engine and voices the chapter is bound to.
    ///
    /// `None` means the chapter has never started rendering. Chapters whose
    /// audio predates schema v4 report [`RenderProfile::legacy_edge`].
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError::NotFound`] when the chapter does not exist,
    /// [`crate::StoreError::Corrupt`] when the stored engine is unknown, or
    /// another storage error.
    fn chapter_profile(&self, chapter: ChapterId) -> StoreResult<Option<RenderProfile>>;

    /// Records the profile of a chapter that starts rendering.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError::NotFound`] when the chapter does not exist
    /// or another storage error.
    fn set_chapter_profile(&self, chapter: ChapterId, profile: &RenderProfile) -> StoreResult<()>;

    /// Removes every fragment, the render profile and the playback mark of one
    /// chapter so it can be rendered again from scratch.
    ///
    /// Audio of other chapters, their playback marks and the assembled files
    /// are untouched. The delete runs in one transaction: either the chapter
    /// is left empty and unbound or nothing changes.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError::NotFound`] when the chapter does not exist
    /// or another storage error.
    fn reset_chapter(&self, chapter: ChapterId) -> StoreResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragment_states_round_trip_through_their_stable_names() {
        for state in [
            FragmentState::Pending,
            FragmentState::Synthesizing,
            FragmentState::Validated,
            FragmentState::Failed,
        ] {
            assert_eq!(FragmentState::parse(state.as_str()), Some(state));
        }
        assert_eq!(FragmentState::parse("done"), None);
    }

    #[test]
    fn identifiers_keep_their_raw_value() {
        assert_eq!(BookId::new(4).get(), 4);
        assert_eq!(ChapterId::new(5).get(), 5);
        assert_eq!(FragmentId::new(6).get(), 6);
    }
}
