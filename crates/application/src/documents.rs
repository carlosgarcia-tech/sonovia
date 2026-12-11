//! Book import use cases.
//!
//! The CLI and the future scheduler talk to these functions instead of the
//! parser crate directly. Keeping the door in one place lets later stages add
//! caching, persistence or format-specific policies without touching callers.

use std::path::Path;

use sonovia_domain::{ChapterContent, DocumentOutline, DocumentResult};

/// Lists metadata and chapters of an EPUB or PDF book.
///
/// # Errors
///
/// Returns any [`sonovia_domain::DocumentError`] produced by the parser.
pub fn inspect_document(path: impl AsRef<Path>) -> DocumentResult<DocumentOutline> {
    sonovia_document::inspect(path)
}

/// Extracts one chapter by its one-based index.
///
/// # Errors
///
/// Returns any [`sonovia_domain::DocumentError`] produced by the parser,
/// including `ChapterNotFound` and `Empty`.
pub fn extract_document_chapter(
    path: impl AsRef<Path>,
    index: usize,
) -> DocumentResult<ChapterContent> {
    sonovia_document::extract_chapter(path, index)
}
