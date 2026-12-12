//! PDF parsing through `pdf-extract`/`lopdf`.
//!
//! Chapter structure comes from the PDF outline (bookmarks) when it exists.
//! Boundaries are decided by the amount of text, not by a fixed page count:
//! short outline entries are merged with the next chapter and documents
//! without a usable outline are split into blocks that reach the same target.
//!
//! Opening a PDF extracts every page once to measure its text;
//! [`PdfDocument::extract_chapter`] then reads only the requested range.

use std::ops::RangeInclusive;
use std::path::Path;

use pdf_extract::{decode_text_string, Dictionary, Document, Object, PlainTextOutput};
use sonovia_domain::{
    ChapterContent, ChapterSummary, DocumentError, DocumentFormat, DocumentMetadata,
    DocumentOutline, DocumentResult,
};

use crate::text::clean_document_text;

/// Characters a chapter should hold before the next one starts.
///
/// Spanish speech runs at roughly 1,000 characters per minute, so 30,000
/// characters keep a chapter close to half an hour of audio. Measuring text
/// instead of pages keeps covers, figures and blank pages from creating tiny
/// chapters.
const TARGET_CHAPTER_CHARS: usize = 30_000;

/// Pages per chapter used only when a page cannot be measured.
const FALLBACK_CHAPTER_PAGES: usize = 15;

/// A parsed PDF plus the page range of every chapter.
pub(crate) struct PdfDocument {
    document: Document,
    outline: DocumentOutline,
    ranges: Vec<RangeInclusive<u32>>,
}

struct Boundary {
    page: u32,
    title: String,
    level: u8,
}

impl PdfDocument {
    pub(crate) fn open(path: &Path) -> DocumentResult<Self> {
        let document = Document::load(path).map_err(map_load_error)?;
        if document.is_encrypted() {
            return Err(DocumentError::Encrypted);
        }

        let page_count = u32::try_from(document.get_pages().len()).unwrap_or(u32::MAX);
        if page_count == 0 {
            return Err(DocumentError::Empty);
        }

        let mut warnings = Vec::new();
        let boundaries = read_boundaries(&document, page_count, &mut warnings);
        let page_chars = measure_page_chars(&document, page_count, &mut warnings);
        let sizing = page_chars
            .as_deref()
            .map_or_else(|| Sizing::from_pages(page_count), Sizing::from_chars);
        let (ranges, summaries) = build_chapters(page_count, boundaries, &sizing);

        let outline = DocumentOutline {
            format: DocumentFormat::Pdf,
            metadata: read_metadata(&document),
            chapters: summaries,
            warnings,
        };

        Ok(Self {
            document,
            outline,
            ranges,
        })
    }

    pub(crate) fn outline(&self) -> &DocumentOutline {
        &self.outline
    }

    pub(crate) fn extract_chapter(&self, index: usize) -> DocumentResult<ChapterContent> {
        let chapter = self
            .outline
            .chapter(index)
            .ok_or(DocumentError::ChapterNotFound {
                requested: index,
                available: self.outline.chapters.len(),
            })?;
        let range = self.ranges[index - 1].clone();

        let mut pages = Vec::new();
        for page in range {
            let text = extract_page_text(&self.document, page)?;
            if !text.is_empty() {
                pages.push(text);
            }
        }

        let text = pages.join("\n\n");
        if text.is_empty() {
            return Err(DocumentError::Empty);
        }

        Ok(ChapterContent {
            chapter: chapter.clone(),
            text,
        })
    }
}

fn map_load_error(error: pdf_extract::Error) -> DocumentError {
    match error {
        pdf_extract::Error::IO(error) => DocumentError::Io(error),
        other => DocumentError::Parse(format!("cannot open PDF: {other}")),
    }
}

/// Extracts and cleans the text of one page.
fn extract_page_text(document: &Document, page: u32) -> DocumentResult<String> {
    let mut page_text = String::new();
    {
        let mut output = PlainTextOutput::new(&mut page_text);
        pdf_extract::output_doc_page(document, &mut output, page).map_err(|error| {
            DocumentError::Parse(format!("cannot extract PDF page {page}: {error}"))
        })?;
    }
    Ok(clean_document_text(&page_text))
}

/// Measures the text of every page, or returns `None` when one cannot be read.
///
/// A broken page must not make the whole book uninspectable, so the caller
/// falls back to grouping by pages and records a warning.
fn measure_page_chars(
    document: &Document,
    page_count: u32,
    warnings: &mut Vec<String>,
) -> Option<Vec<usize>> {
    let mut counts = Vec::with_capacity(usize::try_from(page_count).unwrap_or(0));
    for page in 1..=page_count {
        match extract_page_text(document, page) {
            Ok(text) => counts.push(text.chars().count()),
            Err(error) => {
                warnings.push(format!(
                    "no se pudo medir el texto de la página {page} ({error}); se agrupa por páginas"
                ));
                return None;
            }
        }
    }
    Some(counts)
}

/// Cumulative amount of text used to decide where a chapter starts.
struct Sizing {
    /// Weight up to and including each page, with a leading zero.
    cumulative: Vec<usize>,
    /// Weight a chapter should reach before the next one starts.
    target: usize,
}

impl Sizing {
    /// Counts characters, the normal mode.
    fn from_chars(page_chars: &[usize]) -> Self {
        let mut cumulative: Vec<usize> = Vec::with_capacity(page_chars.len() + 1);
        cumulative.push(0);
        for chars in page_chars {
            let previous = cumulative.last().copied().unwrap_or(0);
            cumulative.push(previous.saturating_add(*chars));
        }
        Self {
            cumulative,
            target: TARGET_CHAPTER_CHARS,
        }
    }

    /// Counts pages, used when a page could not be measured.
    fn from_pages(page_count: u32) -> Self {
        let pages = usize::try_from(page_count).unwrap_or(usize::MAX);
        Self {
            cumulative: (0..=pages).collect(),
            target: FALLBACK_CHAPTER_PAGES,
        }
    }

    /// Weight between two one-based pages, both included.
    fn between(&self, start: u32, end: u32) -> usize {
        let first = usize::try_from(start).unwrap_or(1);
        let last = usize::try_from(end).unwrap_or(0);
        if last < first {
            return 0;
        }
        let before = self
            .cumulative
            .get(first.saturating_sub(1))
            .copied()
            .unwrap_or(0);
        let after = self.cumulative.get(last).copied().unwrap_or(0);
        after.saturating_sub(before)
    }
}

fn read_boundaries(
    document: &Document,
    page_count: u32,
    warnings: &mut Vec<String>,
) -> Vec<Boundary> {
    let has_outline = document
        .catalog()
        .ok()
        .and_then(|catalog| catalog.get(b"Outlines").ok())
        .is_some();
    if !has_outline {
        return Vec::new();
    }

    let toc = match document.get_toc() {
        Ok(toc) => toc,
        Err(error) => {
            warnings.push(format!(
                "no se pudo leer el índice del PDF ({error}); los capítulos se arman por cantidad de texto"
            ));
            return Vec::new();
        }
    };
    if !toc.errors.is_empty() {
        warnings.push(format!(
            "el índice del PDF reportó {} problema(s); se usaron las entradas válidas",
            toc.errors.len()
        ));
    }

    let mut boundaries = toc
        .toc
        .into_iter()
        .filter(|entry| entry.page >= 1 && entry.page <= page_count as usize)
        .filter_map(|entry| {
            let title = entry.title.trim();
            if title.is_empty() {
                return None;
            }
            Some(Boundary {
                page: u32::try_from(entry.page).unwrap_or(page_count),
                title: title.to_owned(),
                level: u8::try_from(entry.level).unwrap_or(u8::MAX).max(1),
            })
        })
        .collect::<Vec<_>>();

    if boundaries.is_empty() {
        warnings.push(
            "el índice del PDF no tiene entradas utilizables; los capítulos se arman por cantidad de texto"
                .to_owned(),
        );
        return boundaries;
    }

    // Stable sort preserves outline order for entries that start on the same
    // page; the first one becomes the chapter title.
    boundaries.sort_by_key(|boundary| boundary.page);
    boundaries.dedup_by_key(|boundary| boundary.page);
    boundaries
}

fn build_chapters(
    page_count: u32,
    boundaries: Vec<Boundary>,
    sizing: &Sizing,
) -> (Vec<RangeInclusive<u32>>, Vec<ChapterSummary>) {
    if boundaries.is_empty() {
        return page_chapters(page_count, sizing);
    }

    let mut starts = boundaries;
    if starts[0].page > 1 {
        starts.insert(
            0,
            Boundary {
                page: 1,
                title: "Inicio".to_owned(),
                level: 1,
            },
        );
    }
    let starts = merge_short_chapters(starts, page_count, sizing);

    let mut ranges = Vec::with_capacity(starts.len());
    let mut summaries = Vec::with_capacity(starts.len());
    for (index, start) in starts.iter().enumerate() {
        let end = starts
            .get(index + 1)
            .map_or(page_count, |next| next.page - 1);
        ranges.push(start.page..=end);
        summaries.push(ChapterSummary::new(
            index + 1,
            format!("pdf:pages-{}-{end}", start.page),
            &start.title,
            start.level,
        ));
    }

    (ranges, summaries)
}

/// Splits a document without an outline into chapters that reach the target.
fn page_chapters(
    page_count: u32,
    sizing: &Sizing,
) -> (Vec<RangeInclusive<u32>>, Vec<ChapterSummary>) {
    let starts = page_chapter_starts(page_count, sizing);
    let mut ranges = Vec::with_capacity(starts.len());
    let mut summaries = Vec::with_capacity(starts.len());

    for (index, start) in starts.iter().enumerate() {
        let end = starts.get(index + 1).map_or(page_count, |next| next - 1);
        ranges.push(*start..=end);
        summaries.push(ChapterSummary::new(
            index + 1,
            format!("pdf:pages-{start}-{end}"),
            format!("Páginas {start}-{end}"),
            1,
        ));
    }

    (ranges, summaries)
}

/// Returns the first page of every chapter of a document without an outline.
fn page_chapter_starts(page_count: u32, sizing: &Sizing) -> Vec<u32> {
    let mut starts = vec![1_u32];
    for page in 1..page_count {
        let start = starts.last().copied().unwrap_or(1);
        if sizing.between(start, page) >= sizing.target {
            starts.push(page + 1);
        }
    }

    // A final chapter shorter than the target joins the previous one.
    if starts.len() > 1 {
        let last_start = starts.last().copied().unwrap_or(1);
        if sizing.between(last_start, page_count) < sizing.target {
            starts.pop();
        }
    }

    starts
}

/// Drops outline entries that would start a chapter below the target.
///
/// The pages of a dropped entry join the previous chapter, whose title and
/// level are kept. A short final chapter also joins the previous one.
fn merge_short_chapters(starts: Vec<Boundary>, page_count: u32, sizing: &Sizing) -> Vec<Boundary> {
    let mut merged: Vec<Boundary> = Vec::with_capacity(starts.len());
    for start in starts {
        let keep = merged.last().is_none_or(|previous| {
            sizing.between(previous.page, start.page.saturating_sub(1)) >= sizing.target
        });
        if keep {
            merged.push(start);
        }
    }

    if merged.len() > 1 {
        let last_page = merged.last().map_or(1, |boundary| boundary.page);
        if sizing.between(last_page, page_count) < sizing.target {
            merged.pop();
        }
    }

    merged
}

fn read_metadata(document: &Document) -> DocumentMetadata {
    let info = info_dictionary(document);
    let title = info.and_then(|dictionary| dictionary_text(document, dictionary, b"Title"));
    let author = info.and_then(|dictionary| dictionary_text(document, dictionary, b"Author"));
    let publisher = info.and_then(|dictionary| dictionary_text(document, dictionary, b"Publisher"));
    let language = document
        .catalog()
        .ok()
        .and_then(|catalog| catalog.get(b"Lang").ok())
        .and_then(|object| object_text(dereference(document, object)));

    DocumentMetadata {
        title,
        authors: author.into_iter().collect(),
        language,
        publisher,
    }
}

fn info_dictionary(document: &Document) -> Option<&Dictionary> {
    let info = document.trailer.get(b"Info").ok()?;
    dereference(document, info).as_dict().ok()
}

fn dictionary_text(document: &Document, dictionary: &Dictionary, key: &[u8]) -> Option<String> {
    let object = dictionary.get(key).ok()?;
    object_text(dereference(document, object))
}

fn dereference<'a>(document: &'a Document, object: &'a Object) -> &'a Object {
    match object {
        Object::Reference(id) => document.get_object(*id).unwrap_or(object),
        other => other,
    }
}

fn object_text(object: &Object) -> Option<String> {
    let text = match object {
        Object::Name(name) => String::from_utf8_lossy(name).into_owned(),
        other => decode_text_string(other).ok()?,
    };
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boundary(page: u32, title: &str) -> Boundary {
        Boundary {
            page,
            title: title.to_owned(),
            level: 1,
        }
    }

    fn ten_thousand_per_page(pages: usize) -> Vec<usize> {
        vec![10_000; pages]
    }

    #[test]
    fn groups_pages_until_they_reach_the_text_target() {
        let sizing = Sizing::from_chars(&ten_thousand_per_page(10));
        let (ranges, summaries) = page_chapters(10, &sizing);

        assert_eq!(ranges, vec![1..=3, 4..=6, 7..=10]);
        assert_eq!(summaries[0].title, "Páginas 1-3");
        assert_eq!(summaries[0].id, "pdf:pages-1-3");
        assert_eq!(summaries[2].title, "Páginas 7-10");
    }

    #[test]
    fn keeps_a_short_document_in_one_chapter() {
        let sizing = Sizing::from_chars(&ten_thousand_per_page(2));
        let (ranges, summaries) = page_chapters(2, &sizing);

        assert_eq!(ranges, vec![1..=2]);
        assert_eq!(summaries.len(), 1);
    }

    #[test]
    fn empty_pages_do_not_start_new_chapters() {
        let sizing = Sizing::from_chars(&[
            0, 10_000, 10_000, 10_000, 0, 10_000, 10_000, 10_000, 0, 10_000, 10_000, 10_000,
        ]);
        let (ranges, _) = page_chapters(12, &sizing);

        assert_eq!(ranges, vec![1..=4, 5..=8, 9..=12]);
    }

    #[test]
    fn merges_outline_entries_until_the_target() {
        let sizing = Sizing::from_chars(&ten_thousand_per_page(10));
        let starts = vec![
            boundary(1, "Uno"),
            boundary(3, "Dos"),
            boundary(5, "Tres"),
            boundary(8, "Cuatro"),
        ];
        let merged = merge_short_chapters(starts, 10, &sizing);

        assert_eq!(
            merged.iter().map(|item| item.page).collect::<Vec<_>>(),
            vec![1, 5, 8]
        );
        assert_eq!(merged[0].title, "Uno");
    }

    #[test]
    fn keeps_outline_chapters_that_already_reach_the_target() {
        let sizing = Sizing::from_chars(&ten_thousand_per_page(10));
        let starts = vec![boundary(1, "Uno"), boundary(5, "Dos")];
        let merged = merge_short_chapters(starts, 10, &sizing);

        assert_eq!(merged.len(), 2);
    }

    #[test]
    fn merges_a_short_final_outline_chapter() {
        let sizing = Sizing::from_chars(&ten_thousand_per_page(10));
        let starts = vec![boundary(1, "Uno"), boundary(5, "Dos"), boundary(9, "Tres")];
        let merged = merge_short_chapters(starts, 10, &sizing);

        assert_eq!(
            merged.iter().map(|item| item.page).collect::<Vec<_>>(),
            vec![1, 5]
        );
    }

    #[test]
    fn falls_back_to_pages_when_a_page_cannot_be_measured() {
        let sizing = Sizing::from_pages(40);
        let (ranges, _) = page_chapters(40, &sizing);

        assert_eq!(ranges, vec![1..=15, 16..=40]);
    }

    #[test]
    fn adds_a_prefix_chapter_before_the_first_bookmark() {
        let sizing = Sizing::from_chars(&ten_thousand_per_page(6));
        let starts = vec![boundary(4, "Capítulo")];
        let (ranges, summaries) = build_chapters(6, starts, &sizing);

        assert_eq!(ranges, vec![1..=3, 4..=6]);
        assert_eq!(summaries[0].title, "Inicio");
        assert_eq!(summaries[1].title, "Capítulo");
    }

    #[test]
    fn builds_contiguous_ranges_from_boundaries() {
        let sizing = Sizing::from_chars(&ten_thousand_per_page(6));
        let starts = vec![boundary(1, "Uno"), boundary(4, "Dos")];
        let (ranges, summaries) = build_chapters(6, starts, &sizing);

        assert_eq!(ranges, vec![1..=3, 4..=6]);
        assert_eq!(summaries[1].title, "Dos");
        assert_eq!(summaries[1].level, 1);
    }
}
