//! Read-side library queries used by assembly and by the future GUI.
//!
//! This trait is separate from [`crate::AudiobookStore`] so a renderer does
//! not depend on listing operations it never uses.

use crate::{BookId, BookRecord, ChapterId, StoreResult};

/// Chapter metadata without the extracted text.
///
/// Assembly and progress commands only need identity and labels; loading the
/// full text of every chapter would waste memory on large books.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterMeta {
    /// Store identifier.
    pub id: ChapterId,
    /// One-based position in the reading order.
    pub index: usize,
    /// Stable parser key.
    pub parser_id: String,
    /// Human-readable title.
    pub title: String,
    /// One-based nesting level.
    pub level: u8,
}

/// Queries needed to find a rendered book and its chapters.
pub trait LibraryStore: Send + Sync {
    /// Returns every rendered book, ordered by title and path.
    ///
    /// The desktop library screen uses this to offer the books that already
    /// exist in the store without asking the user to pick a file again.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError`] when the database cannot be read.
    fn books(&self) -> StoreResult<Vec<BookRecord>>;

    /// Returns the identifier stored for an absolute source path.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError`] when the database cannot be read.
    fn book_id(&self, path: &str) -> StoreResult<Option<BookId>>;

    /// Returns the metadata of a stored book.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError::NotFound`] when the book does not exist.
    fn book(&self, book: BookId) -> StoreResult<BookRecord>;

    /// Returns the chapters of a book ordered by index, without their text.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError`] when the database cannot be read.
    fn chapters(&self, book: BookId) -> StoreResult<Vec<ChapterMeta>>;

    /// Finds one chapter by its one-based index.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError`] when the database cannot be read.
    fn chapter(&self, book: BookId, index: usize) -> StoreResult<Option<ChapterMeta>>;
}
