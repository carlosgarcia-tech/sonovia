//! Playback marks persisted per chapter.
//!
//! The player lives in the GUI stage; this contract only stores where a
//! chapter should resume. The position is measured on the assembled chapter
//! file, not on the synthesis fragments, because that is what the player
//! seeks in.

use crate::{ChapterId, StoreResult};

/// Resume point inside an assembled chapter file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaybackPosition {
    /// Offset from the start of the chapter, in milliseconds.
    pub position_ms: u64,
}

/// Persistence of playback marks.
pub trait PlaybackStore: Send + Sync {
    /// Inserts or replaces the resume point of a chapter.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError::NotFound`] when the chapter does not exist
    /// or another storage error.
    fn save_position(&self, chapter: ChapterId, position: &PlaybackPosition) -> StoreResult<()>;

    /// Returns the saved resume point, if any.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError`] when the database cannot be read.
    fn position(&self, chapter: ChapterId) -> StoreResult<Option<PlaybackPosition>>;

    /// Removes the resume point of a chapter, if present.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError`] when the database cannot be written.
    fn clear_position(&self, chapter: ChapterId) -> StoreResult<()>;
}
