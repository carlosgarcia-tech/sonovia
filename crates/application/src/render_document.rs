//! Renders one chapter of a book file end to end.
//!
//! CLI and desktop call the same function so the import, persistence and
//! synthesis order cannot drift between them.

use std::path::Path;
use std::sync::Arc;

use sonovia_domain::{AudiobookStore, BookRecord, ChapterRecord, DocumentError};

use crate::documents::{extract_document_chapter, inspect_document};
use crate::render::{render_chapter_mode, RenderConfig, RenderError, RenderMode, RenderReport};
use crate::synthesizer::SpeechSynthesizer;

/// Inputs of one document render.
pub struct DocumentRenderJob<'a> {
    /// Fragments and chapter storage.
    pub store: Arc<dyn AudiobookStore>,
    /// Configured synthesis service.
    pub synthesizer: Arc<SpeechSynthesizer>,
    /// EPUB or PDF file to read.
    pub path: &'a Path,
    /// One-based chapter index.
    pub chapter: usize,
    /// Concurrency and segmentation limits.
    pub config: &'a RenderConfig,
    /// How to treat fragments left by a previous engine.
    pub mode: RenderMode,
}

/// Records produced by a document render.
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentRenderReport {
    /// Book metadata written to the store.
    pub book: BookRecord,
    /// Chapter metadata and text written to the store.
    pub chapter: ChapterRecord,
    /// Fragment counters of the synthesis run.
    pub report: RenderReport,
}

/// Imports the chapter and renders its fragments.
///
/// # Errors
///
/// Returns [`RenderError::Tts`] for invalid configuration,
/// [`RenderError::Document`] when the book or chapter cannot be read,
/// [`RenderError::Store`] when the database fails and
/// [`RenderError::EmptyChapter`] when the text is blank.
pub async fn render_document_chapter(
    job: DocumentRenderJob<'_>,
) -> Result<DocumentRenderReport, RenderError> {
    job.config.validate()?;
    let outline = inspect_document(job.path)?;
    let content = extract_document_chapter(job.path, job.chapter)?;
    let path = crate::paths::canonicalize(job.path).map_err(DocumentError::Io)?;

    let book = BookRecord {
        path: path.to_string_lossy().into_owned(),
        format: outline.format,
        title: outline.metadata.title,
        authors: outline.metadata.authors,
        language: outline.metadata.language,
        publisher: outline.metadata.publisher,
    };
    let chapter = ChapterRecord {
        index: content.chapter.index,
        parser_id: content.chapter.id,
        title: content.chapter.title,
        level: content.chapter.level,
        text: content.text,
    };

    let book_id = job.store.upsert_book(&book)?;
    let chapter_id = job.store.upsert_chapter(book_id, &chapter)?;
    let report = render_chapter_mode(
        job.store,
        job.synthesizer,
        chapter_id,
        &chapter.text,
        job.config,
        job.mode,
    )
    .await?;
    Ok(DocumentRenderReport {
        book,
        chapter,
        report,
    })
}
