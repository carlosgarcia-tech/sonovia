//! EPUB and PDF import with chapter detection.
//!
//! The public surface is intentionally small: [`inspect`] lists metadata and
//! chapters, and [`extract_chapter`] returns the plain text of one chapter.
//! Format-specific details (ZIP paths, PDF page ranges, XHTML markup) never
//! leak into the domain or the CLI.
//!
//! # Dependencies
//!
//! - EPUB parsing is delegated to `rbook` (Apache-2.0).
//! - PDF text is extracted with `pdf-extract` and its re-exported `lopdf`
//!   (both MIT). Bookmarks and metadata come from `lopdf`.
//! - XHTML is converted to plain text with `quick-xml`.
//!
//! # Limits of this stage
//!
//! - No OCR: scanned PDFs without a text layer yield empty chapters.
//! - Encrypted documents are rejected instead of prompting for a password.
//! - EPUB table-of-contents entries that share one XHTML file are merged into a
//!   single chapter, because chapter bodies are extracted per resource.
//! - No automatic dehyphenation of PDF line breaks.

mod epub;
mod format;
mod pdf;
mod text;
mod xhtml;

use std::path::Path;

use sonovia_domain::{ChapterContent, DocumentFormat, DocumentOutline, DocumentResult};

pub use format::detect_format;

/// Lists metadata and chapters without extracting chapter bodies.
///
/// # Errors
///
/// Returns [`DocumentError::UnsupportedFormat`](sonovia_domain::DocumentError::UnsupportedFormat) for unknown containers,
/// [`DocumentError::Encrypted`](sonovia_domain::DocumentError::Encrypted) for password-protected files,
/// [`DocumentError::Parse`](sonovia_domain::DocumentError::Parse) for malformed documents and
/// [`DocumentError::Io`](sonovia_domain::DocumentError::Io) when the file cannot be read.
pub fn inspect(path: impl AsRef<Path>) -> DocumentResult<DocumentOutline> {
    let document = ParsedDocument::open(path.as_ref())?;
    Ok(document.outline().clone())
}

/// Extracts one chapter by its one-based index.
///
/// # Errors
///
/// Adds [`DocumentError::ChapterNotFound`](sonovia_domain::DocumentError::ChapterNotFound) to the failures documented by
/// [`inspect`], and [`DocumentError::Empty`](sonovia_domain::DocumentError::Empty) when the chapter has no readable
/// text (for example, an image-only PDF page).
pub fn extract_chapter(path: impl AsRef<Path>, index: usize) -> DocumentResult<ChapterContent> {
    let document = ParsedDocument::open(path.as_ref())?;
    document.extract_chapter(index)
}

/// A parsed document ready to answer outline and extraction queries.
enum ParsedDocument {
    Epub(epub::EpubDocument),
    Pdf(pdf::PdfDocument),
}

impl ParsedDocument {
    fn open(path: &Path) -> DocumentResult<Self> {
        match detect_format(path)? {
            DocumentFormat::Epub => epub::EpubDocument::open(path).map(Self::Epub),
            DocumentFormat::Pdf => pdf::PdfDocument::open(path).map(Self::Pdf),
        }
    }

    fn outline(&self) -> &DocumentOutline {
        match self {
            Self::Epub(document) => document.outline(),
            Self::Pdf(document) => document.outline(),
        }
    }

    fn extract_chapter(&self, index: usize) -> DocumentResult<ChapterContent> {
        match self {
            Self::Epub(document) => document.extract_chapter(index),
            Self::Pdf(document) => document.extract_chapter(index),
        }
    }
}
