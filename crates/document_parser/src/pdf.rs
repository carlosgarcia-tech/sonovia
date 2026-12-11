//! PDF parsing through `pdf-extract`/`lopdf`.
//!
//! Chapter structure comes from the PDF outline (bookmarks) when it exists.
//! Without a usable outline every page is a chapter. Extraction happens page by
//! page so a large book only pays for the selected chapter.

use std::ops::RangeInclusive;
use std::path::Path;

use pdf_extract::{decode_text_string, Dictionary, Document, Object, PlainTextOutput};
use sonovia_domain::{
    ChapterContent, ChapterSummary, DocumentError, DocumentFormat, DocumentMetadata,
    DocumentOutline, DocumentResult,
};

use crate::text::clean_document_text;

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
        let (ranges, summaries) = build_chapters(page_count, boundaries);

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
            let mut page_text = String::new();
            {
                let mut output = PlainTextOutput::new(&mut page_text);
                pdf_extract::output_doc_page(&self.document, &mut output, page).map_err(
                    |error| {
                        DocumentError::Parse(format!("cannot extract PDF page {page}: {error}"))
                    },
                )?;
            }
            let cleaned = clean_document_text(&page_text);
            if !cleaned.is_empty() {
                pages.push(cleaned);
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
                "no se pudo leer el índice del PDF ({error}); se usa una página por capítulo"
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
            "el índice del PDF no tiene entradas utilizables; se usa una página por capítulo"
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
) -> (Vec<RangeInclusive<u32>>, Vec<ChapterSummary>) {
    if boundaries.is_empty() {
        let ranges = (1..=page_count).map(|page| page..=page).collect::<Vec<_>>();
        let summaries = ranges
            .iter()
            .enumerate()
            .map(|(index, _)| {
                let page = index as u32 + 1;
                ChapterSummary::new(
                    page as usize,
                    format!("pdf:page-{page}"),
                    format!("Página {page}"),
                    1,
                )
            })
            .collect();
        return (ranges, summaries);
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

    #[test]
    fn maps_pages_when_there_is_no_outline() {
        let (ranges, summaries) = build_chapters(3, Vec::new());
        assert_eq!(ranges, vec![1..=1, 2..=2, 3..=3]);
        assert_eq!(summaries.len(), 3);
        assert_eq!(summaries[1].title, "Página 2");
        assert_eq!(summaries[1].id, "pdf:page-2");
    }

    #[test]
    fn builds_contiguous_ranges_from_boundaries() {
        let boundaries = vec![
            Boundary {
                page: 1,
                title: "Uno".to_owned(),
                level: 1,
            },
            Boundary {
                page: 4,
                title: "Dos".to_owned(),
                level: 2,
            },
        ];
        let (ranges, summaries) = build_chapters(6, boundaries);
        assert_eq!(ranges, vec![1..=3, 4..=6]);
        assert_eq!(summaries[1].title, "Dos");
        assert_eq!(summaries[1].level, 2);
    }

    #[test]
    fn adds_a_prefix_chapter_before_the_first_bookmark() {
        let boundaries = vec![Boundary {
            page: 3,
            title: "Capítulo".to_owned(),
            level: 1,
        }];
        let (ranges, summaries) = build_chapters(5, boundaries);
        assert_eq!(ranges, vec![1..=2, 3..=5]);
        assert_eq!(summaries[0].title, "Inicio");
        assert_eq!(summaries[1].title, "Capítulo");
    }
}
