//! `inspect` and `extract` output contracts.
//!
//! The JSON shape is versioned like the synthesis metadata so scripts can rely
//! on it. Chapter bodies never go to stdout during `inspect`; `extract` writes
//! only plain text, which makes `sonovia extract | sonovia tts` safe.

use std::path::Path;

use serde::{Deserialize, Serialize};
use sonovia_application::{extract_document_chapter, inspect_document, RenderReport};
use sonovia_domain::{BookRecord, ChapterRecord, DocumentError, DocumentOutline, DocumentResult};

/// Version of the `inspect` JSON contract.
pub const INSPECTION_SCHEMA_VERSION: u32 = 1;

/// Version of the `render` JSON contract.
pub const RENDER_SCHEMA_VERSION: u32 = 1;

/// JSON document emitted by `sonovia inspect`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inspection {
    /// Schema version, so consumers can evolve safely.
    pub schema_version: u32,
    /// Detected container format (`epub` or `pdf`).
    pub format: String,
    /// Bibliographic metadata.
    pub metadata: InspectionMetadata,
    /// Chapters in reading order.
    pub chapters: Vec<InspectionChapter>,
    /// Non-fatal parser warnings.
    pub warnings: Vec<String>,
}

/// Metadata block of the inspection contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InspectionMetadata {
    /// Main title, when declared.
    pub title: Option<String>,
    /// Authors in declaration order.
    pub authors: Vec<String>,
    /// Primary language tag, when declared.
    pub language: Option<String>,
    /// Publisher, when declared.
    pub publisher: Option<String>,
}

/// One chapter in the inspection contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InspectionChapter {
    /// One-based chapter index accepted by `sonovia extract --chapter`.
    pub index: usize,
    /// Stable parser key.
    pub id: String,
    /// Human-readable title.
    pub title: String,
    /// One-based nesting level.
    pub level: u8,
}

/// Result of one `sonovia inspect` run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectionReport {
    /// Serialized JSON, including a trailing newline.
    pub json: Vec<u8>,
    /// Number of chapters found.
    pub chapters: usize,
    /// Number of parser warnings.
    pub warnings: usize,
}

/// Result of one `sonovia extract` run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractionReport {
    /// Chapter title, useful for logs.
    pub title: String,
    /// Extracted plain text.
    pub text: String,
    /// Number of Unicode scalar values.
    pub chars: usize,
}

/// JSON document emitted by `sonovia render`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderOutput {
    /// Schema version, so consumers can evolve safely.
    pub schema_version: u32,
    /// Book that was rendered.
    pub book: RenderBook,
    /// Chapter that was rendered.
    pub chapter: RenderChapter,
    /// Fragment counters.
    pub fragments: RenderFragments,
    /// Wall-clock duration of the synthesis phase.
    pub elapsed_ms: u64,
    /// Store file that received the fragments.
    pub store: String,
}

/// Book block of the render contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderBook {
    /// Absolute source path.
    pub path: String,
    /// Container format (`epub` or `pdf`).
    pub format: String,
    /// Main title, when declared.
    pub title: Option<String>,
}

/// Chapter block of the render contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderChapter {
    /// One-based chapter index.
    pub index: usize,
    /// Stable parser key.
    pub id: String,
    /// Human-readable title.
    pub title: String,
}

/// Fragment counters of the render contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderFragments {
    /// Total fragments in the chapter.
    pub total: usize,
    /// Fragments already validated before this run.
    pub already_validated: usize,
    /// Fragments validated during this run.
    pub newly_validated: usize,
    /// Fragments still failed after this run.
    pub failed: usize,
}

impl RenderOutput {
    /// Builds the serializable view from the persisted records and the report.
    pub fn new(
        book: &BookRecord,
        chapter: &ChapterRecord,
        report: &RenderReport,
        store: &Path,
    ) -> Self {
        Self {
            schema_version: RENDER_SCHEMA_VERSION,
            book: RenderBook {
                path: book.path.clone(),
                format: book.format.as_str().to_owned(),
                title: book.title.clone(),
            },
            chapter: RenderChapter {
                index: chapter.index,
                id: chapter.parser_id.clone(),
                title: chapter.title.clone(),
            },
            fragments: RenderFragments {
                total: report.fragments,
                already_validated: report.already_validated,
                newly_validated: report.newly_validated,
                failed: report.failed,
            },
            elapsed_ms: report.elapsed_ms,
            store: store.display().to_string(),
        }
    }

    /// Serializes the contract, always with a trailing newline.
    ///
    /// # Errors
    ///
    /// Returns [`DocumentError::Io`] if serialization fails.
    pub fn to_json(&self, pretty: bool) -> DocumentResult<Vec<u8>> {
        let mut json = if pretty {
            serde_json::to_vec_pretty(self)
        } else {
            serde_json::to_vec(self)
        }
        .map_err(|error| DocumentError::Io(std::io::Error::other(error)))?;
        json.push(b'\n');
        Ok(json)
    }
}

impl Inspection {
    /// Builds the serializable view from a parser outline.
    pub fn from_outline(outline: &DocumentOutline) -> Self {
        Self {
            schema_version: INSPECTION_SCHEMA_VERSION,
            format: outline.format.as_str().to_owned(),
            metadata: InspectionMetadata {
                title: outline.metadata.title.clone(),
                authors: outline.metadata.authors.clone(),
                language: outline.metadata.language.clone(),
                publisher: outline.metadata.publisher.clone(),
            },
            chapters: outline
                .chapters
                .iter()
                .map(|chapter| InspectionChapter {
                    index: chapter.index,
                    id: chapter.id.clone(),
                    title: chapter.title.clone(),
                    level: chapter.level,
                })
                .collect(),
            warnings: outline.warnings.clone(),
        }
    }
}

/// Inspects a book and serializes the result as JSON.
///
/// # Errors
///
/// Returns the parser error, or [`DocumentError::Io`] if serialization fails.
pub fn inspect(path: &Path, pretty: bool) -> DocumentResult<InspectionReport> {
    let outline = inspect_document(path)?;
    let inspection = Inspection::from_outline(&outline);
    let mut json = if pretty {
        serde_json::to_vec_pretty(&inspection)
    } else {
        serde_json::to_vec(&inspection)
    }
    .map_err(|error| DocumentError::Io(std::io::Error::other(error)))?;
    json.push(b'\n');

    Ok(InspectionReport {
        json,
        chapters: inspection.chapters.len(),
        warnings: inspection.warnings.len(),
    })
}

/// Extracts one chapter as plain text.
///
/// # Errors
///
/// Returns the parser error, including `ChapterNotFound` and `Empty`.
pub fn extract(path: &Path, chapter: usize) -> DocumentResult<ExtractionReport> {
    let content = extract_document_chapter(path, chapter)?;
    let chars = content.char_count();
    Ok(ExtractionReport {
        title: content.chapter.title,
        chars,
        text: content.text,
    })
}

#[cfg(test)]
mod tests {
    use sonovia_domain::{ChapterSummary, DocumentFormat, DocumentMetadata};

    use super::*;

    fn outline() -> DocumentOutline {
        DocumentOutline {
            format: DocumentFormat::Pdf,
            metadata: DocumentMetadata {
                title: Some("Libro".to_owned()),
                authors: vec!["Ana".to_owned(), "Beto".to_owned()],
                language: Some("es".to_owned()),
                publisher: None,
            },
            chapters: vec![
                ChapterSummary::new(1, "pdf:page-1", "Inicio", 1),
                ChapterSummary::new(2, "pdf:page-2", "Capítulo", 2),
            ],
            warnings: vec!["aviso".to_owned()],
        }
    }

    #[test]
    fn serializes_the_documented_inspection_schema() {
        let inspection = Inspection::from_outline(&outline());
        let json = serde_json::to_value(&inspection).expect("inspection serializes");

        assert_eq!(json["schema_version"], 1);
        assert_eq!(json["format"], "pdf");
        assert_eq!(json["metadata"]["title"], "Libro");
        assert_eq!(json["metadata"]["authors"][1], "Beto");
        assert_eq!(json["metadata"]["publisher"], serde_json::Value::Null);
        assert_eq!(json["chapters"][0]["index"], 1);
        assert_eq!(json["chapters"][1]["level"], 2);
        assert_eq!(json["warnings"][0], "aviso");
    }

    #[test]
    fn keeps_metadata_fields_explicit_even_when_missing() {
        let inspection = Inspection::from_outline(&outline());
        let text = serde_json::to_string(&inspection).expect("inspection serializes");
        assert!(text.contains(r#""publisher":null"#));
    }

    #[test]
    fn rounds_trips_the_json_contract() {
        let inspection = Inspection::from_outline(&outline());
        let json = serde_json::to_string(&inspection).expect("serialize");
        let parsed: Inspection = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, inspection);
    }

    #[test]
    fn serializes_the_documented_render_schema() {
        let book = BookRecord {
            path: "/tmp/libro.epub".to_owned(),
            format: DocumentFormat::Epub,
            title: Some("Libro".to_owned()),
            authors: vec!["Ana".to_owned()],
            language: Some("es".to_owned()),
            publisher: None,
        };
        let chapter = ChapterRecord {
            index: 3,
            parser_id: "epub:ch3".to_owned(),
            title: "Capítulo 3".to_owned(),
            level: 1,
            text: "texto".to_owned(),
        };
        let report = RenderReport {
            fragments: 10,
            already_validated: 4,
            newly_validated: 5,
            failed: 1,
            elapsed_ms: 1_200,
        };

        let output = RenderOutput::new(&book, &chapter, &report, Path::new("library.db"));
        let json = serde_json::to_value(&output).expect("render output serializes");
        assert_eq!(json["schema_version"], 1);
        assert_eq!(json["book"]["path"], "/tmp/libro.epub");
        assert_eq!(json["book"]["format"], "epub");
        assert_eq!(json["book"]["title"], "Libro");
        assert_eq!(json["chapter"]["index"], 3);
        assert_eq!(json["chapter"]["id"], "epub:ch3");
        assert_eq!(json["fragments"]["total"], 10);
        assert_eq!(json["fragments"]["already_validated"], 4);
        assert_eq!(json["fragments"]["newly_validated"], 5);
        assert_eq!(json["fragments"]["failed"], 1);
        assert_eq!(json["store"], "library.db");

        let bytes = output.to_json(false).expect("json bytes");
        assert!(bytes.ends_with(b"\n"));
    }
}
