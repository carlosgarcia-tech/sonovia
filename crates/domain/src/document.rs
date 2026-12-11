//! Book import contracts shared by the application and document parsers.
//!
//! These types describe *what* a parser found, never *how* it found it. EPUB
//! resource paths and PDF page ranges stay inside `sonovia-document`, so the
//! domain and the CLI do not depend on a specific container format.

/// Container format of an imported book.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DocumentFormat {
    /// EPUB 2 or EPUB 3 package.
    Epub,
    /// Portable Document Format.
    Pdf,
}

impl DocumentFormat {
    /// Stable name used in JSON output and logs.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Epub => "epub",
            Self::Pdf => "pdf",
        }
    }

    /// Conventional file extension, without the leading dot.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Epub => "epub",
            Self::Pdf => "pdf",
        }
    }

    /// Parses a configuration or extension value case-insensitively.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "epub" => Some(Self::Epub),
            "pdf" => Some(Self::Pdf),
            _ => None,
        }
    }
}

/// Bibliographic data recovered from the document itself.
///
/// Missing fields are represented by [`None`] or an empty list instead of
/// invented values.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentMetadata {
    /// Main title, when the document declares one.
    pub title: Option<String>,
    /// Authors in declaration order.
    pub authors: Vec<String>,
    /// Primary language tag as declared by the document (`es`, `es-ES`, ...).
    pub language: Option<String>,
    /// Publisher, when present.
    pub publisher: Option<String>,
}

/// One chapter or section exposed by the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterSummary {
    /// One-based position in the reading order.
    pub index: usize,
    /// Stable parser key used to extract this chapter later.
    pub id: String,
    /// Human-readable title. Parsers never leave this empty.
    pub title: String,
    /// One-based nesting level; `1` is a top-level chapter.
    pub level: u8,
}

impl ChapterSummary {
    /// Builds a chapter summary.
    ///
    /// Empty titles are replaced with a neutral placeholder so every chapter
    /// can be listed and selected without special cases in callers.
    pub fn new(index: usize, id: impl Into<String>, title: impl AsRef<str>, level: u8) -> Self {
        let title = title.as_ref().trim();
        let title = if title.is_empty() {
            format!("Sección {index}")
        } else {
            title.to_owned()
        };

        Self {
            index,
            id: id.into(),
            title,
            level: level.max(1),
        }
    }
}

/// Everything `sonovia inspect` needs without reading chapter bodies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentOutline {
    /// Detected container format.
    pub format: DocumentFormat,
    /// Bibliographic metadata.
    pub metadata: DocumentMetadata,
    /// Chapters in reading order.
    pub chapters: Vec<ChapterSummary>,
    /// Non-fatal issues found while parsing, for example a malformed PDF
    /// outline that forced the page fallback.
    pub warnings: Vec<String>,
}

impl DocumentOutline {
    /// Finds a chapter by its one-based index.
    pub fn chapter(&self, index: usize) -> Option<&ChapterSummary> {
        self.chapters.iter().find(|chapter| chapter.index == index)
    }
}

/// Text extracted for one selected chapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterContent {
    /// Chapter that produced this text.
    pub chapter: ChapterSummary,
    /// Plain UTF-8 text with paragraph breaks.
    pub text: String,
}

impl ChapterContent {
    /// Number of Unicode scalar values in the extracted text.
    pub fn char_count(&self) -> usize {
        self.text.chars().count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_formats_case_insensitively() {
        assert_eq!(DocumentFormat::parse("epub"), Some(DocumentFormat::Epub));
        assert_eq!(DocumentFormat::parse(" PDF "), Some(DocumentFormat::Pdf));
        assert_eq!(DocumentFormat::parse("mobi"), None);
    }

    #[test]
    fn exposes_stable_names_and_extensions() {
        assert_eq!(DocumentFormat::Epub.as_str(), "epub");
        assert_eq!(DocumentFormat::Epub.extension(), "epub");
        assert_eq!(DocumentFormat::Pdf.as_str(), "pdf");
        assert_eq!(DocumentFormat::Pdf.extension(), "pdf");
    }

    #[test]
    fn chapter_without_title_gets_a_placeholder() {
        let chapter = ChapterSummary::new(3, "x", "   ", 2);
        assert_eq!(chapter.title, "Sección 3");
        assert_eq!(chapter.level, 2);
    }

    #[test]
    fn chapter_level_is_at_least_one() {
        let chapter = ChapterSummary::new(1, "x", "Capítulo", 0);
        assert_eq!(chapter.level, 1);
    }

    #[test]
    fn outline_finds_chapters_by_index() {
        let outline = DocumentOutline {
            format: DocumentFormat::Epub,
            metadata: DocumentMetadata::default(),
            chapters: vec![
                ChapterSummary::new(1, "a", "Uno", 1),
                ChapterSummary::new(2, "b", "Dos", 1),
            ],
            warnings: vec![],
        };
        assert_eq!(outline.chapter(2).map(|c| c.title.as_str()), Some("Dos"));
        assert!(outline.chapter(3).is_none());
    }

    #[test]
    fn content_counts_unicode_scalars() {
        let content = ChapterContent {
            chapter: ChapterSummary::new(1, "a", "Uno", 1),
            text: "áéí".to_owned(),
        };
        assert_eq!(content.char_count(), 3);
    }
}
