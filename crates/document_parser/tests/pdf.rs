use std::path::PathBuf;

use sonovia_document::{extract_chapter, inspect};
use sonovia_domain::{DocumentError, DocumentFormat};
use sonovia_test_support::{write_pdf, PdfOutlineEntry, PdfPage, PdfSpec};
use tempfile::TempDir;

fn fixture(spec: &PdfSpec) -> (TempDir, PathBuf) {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("book.pdf");
    write_pdf(&path, spec).expect("write PDF fixture");
    (directory, path)
}

fn outlined_book() -> PdfSpec {
    PdfSpec {
        pages: vec![
            PdfPage::new("Page 1"),
            PdfPage::new("Page 2"),
            PdfPage::new("Page 3"),
            PdfPage::new("Page 4"),
            PdfPage::new("Page 5"),
        ],
        outline: vec![
            PdfOutlineEntry::chapter("Capítulo 1", 1),
            PdfOutlineEntry::nested("Sección 1.1", 2, 2),
            PdfOutlineEntry::chapter("Capítulo 2", 4),
        ],
        ..PdfSpec::default()
    }
}

#[test]
fn inspects_metadata_and_bookmarks() {
    let (_directory, path) = fixture(&outlined_book());
    let outline = inspect(&path).expect("inspect PDF");

    assert_eq!(outline.format, DocumentFormat::Pdf);
    assert_eq!(outline.metadata.title.as_deref(), Some("PDF de prueba"));
    assert_eq!(outline.metadata.authors, vec!["Autor de prueba"]);
    assert_eq!(outline.metadata.language.as_deref(), Some("es-ES"));
    assert_eq!(outline.metadata.publisher.as_deref(), Some("Editorial"));
    assert_eq!(outline.chapters.len(), 3);
    assert_eq!(outline.chapters[0].title, "Capítulo 1");
    assert_eq!(outline.chapters[0].level, 1);
    assert_eq!(outline.chapters[1].title, "Sección 1.1");
    assert_eq!(outline.chapters[1].level, 2);
    assert_eq!(outline.chapters[2].title, "Capítulo 2");
    assert!(outline.warnings.is_empty());
}

#[test]
fn extracts_the_pages_of_one_chapter() {
    let (_directory, path) = fixture(&outlined_book());

    let first = extract_chapter(&path, 1).expect("chapter 1");
    assert_eq!(first.chapter.title, "Capítulo 1");
    assert!(first.text.contains("Page 1"));
    assert!(!first.text.contains("Page 2"));

    let second = extract_chapter(&path, 2).expect("chapter 2");
    assert!(second.text.contains("Page 2"));
    assert!(second.text.contains("Page 3"));
    assert!(!second.text.contains("Page 4"));
}

#[test]
fn falls_back_to_one_chapter_per_page() {
    let spec = PdfSpec {
        pages: vec![
            PdfPage::new("Page 1"),
            PdfPage::new("Page 2"),
            PdfPage::new("Page 3"),
        ],
        outline: vec![],
        ..PdfSpec::default()
    };
    let (_directory, path) = fixture(&spec);
    let outline = inspect(&path).expect("inspect PDF");

    assert_eq!(outline.chapters.len(), 3);
    assert_eq!(outline.chapters[0].title, "Página 1");
    assert_eq!(outline.chapters[2].id, "pdf:page-3");
    assert!(extract_chapter(&path, 3)
        .expect("chapter 3")
        .text
        .contains("Page 3"));
}

#[test]
fn adds_a_prefix_chapter_when_the_first_bookmark_starts_later() {
    let spec = PdfSpec {
        pages: vec![
            PdfPage::new("Page 1"),
            PdfPage::new("Page 2"),
            PdfPage::new("Page 3"),
            PdfPage::new("Page 4"),
        ],
        outline: vec![PdfOutlineEntry::chapter("Capítulo", 2)],
        ..PdfSpec::default()
    };
    let (_directory, path) = fixture(&spec);
    let outline = inspect(&path).expect("inspect PDF");

    assert_eq!(outline.chapters.len(), 2);
    assert_eq!(outline.chapters[0].title, "Inicio");
    assert_eq!(outline.chapters[1].title, "Capítulo");
    assert!(extract_chapter(&path, 1)
        .expect("prefix")
        .text
        .contains("Page 1"));
}

#[test]
fn merges_bookmarks_that_start_on_the_same_page() {
    let spec = PdfSpec {
        pages: vec![
            PdfPage::new("Page 1"),
            PdfPage::new("Page 2"),
            PdfPage::new("Page 3"),
        ],
        outline: vec![
            PdfOutlineEntry::chapter("Primero", 1),
            PdfOutlineEntry::nested("Duplicado", 1, 2),
            PdfOutlineEntry::chapter("Segundo", 3),
        ],
        ..PdfSpec::default()
    };
    let (_directory, path) = fixture(&spec);
    let outline = inspect(&path).expect("inspect PDF");

    assert_eq!(outline.chapters.len(), 2);
    assert_eq!(outline.chapters[0].title, "Primero");
    let first = extract_chapter(&path, 1).expect("chapter 1");
    assert!(first.text.contains("Page 1"));
    assert!(first.text.contains("Page 2"));
    assert!(!first.text.contains("Page 3"));
}

#[test]
fn unusable_bookmark_titles_fall_back_to_pages() {
    let spec = PdfSpec {
        pages: vec![PdfPage::new("Page 1"), PdfPage::new("Page 2")],
        outline: vec![PdfOutlineEntry::chapter("   ", 1)],
        ..PdfSpec::default()
    };
    let (_directory, path) = fixture(&spec);
    let outline = inspect(&path).expect("inspect PDF");

    assert_eq!(outline.chapters.len(), 2);
    assert_eq!(outline.chapters[0].title, "Página 1");
    assert_eq!(outline.warnings.len(), 1);
}

#[test]
fn pages_without_text_are_reported_when_extracted() {
    let spec = PdfSpec {
        pages: vec![PdfPage::new(""), PdfPage::new("Page 2")],
        outline: vec![],
        ..PdfSpec::default()
    };
    let (_directory, path) = fixture(&spec);

    let error = extract_chapter(&path, 1).expect_err("empty page");
    assert!(matches!(error, DocumentError::Empty));
}

#[test]
fn reports_chapters_out_of_range() {
    let (_directory, path) = fixture(&outlined_book());
    let error = extract_chapter(&path, 9).expect_err("missing chapter");
    assert!(matches!(
        error,
        DocumentError::ChapterNotFound {
            requested: 9,
            available: 3
        }
    ));
}

#[test]
fn documents_without_metadata_keep_empty_fields() {
    let spec = PdfSpec {
        title: None,
        author: None,
        publisher: None,
        language: None,
        pages: vec![PdfPage::new("Page 1")],
        outline: vec![],
    };
    let (_directory, path) = fixture(&spec);
    let outline = inspect(&path).expect("inspect PDF");

    assert_eq!(outline.metadata.title, None);
    assert!(outline.metadata.authors.is_empty());
    assert_eq!(outline.metadata.language, None);
    assert_eq!(outline.metadata.publisher, None);
}

#[test]
fn malformed_pdf_is_a_parse_error() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("broken.pdf");
    std::fs::write(&path, b"this is not a PDF").expect("write fixture");

    let error = inspect(&path).expect_err("broken PDF");
    assert!(matches!(error, DocumentError::Parse(_)));
}
