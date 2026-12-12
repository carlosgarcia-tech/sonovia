use std::path::PathBuf;

use sonovia_document::{extract_chapter, inspect};
use sonovia_domain::{DocumentError, DocumentFormat};
use sonovia_test_support::{write_pdf, PdfOutlineEntry, PdfPage, PdfSpec};
use tempfile::TempDir;

/// Characters per fixture page, so three pages reach the 30,000-char target.
const CHARS_PER_PAGE: usize = 10_100;

fn fixture(spec: &PdfSpec) -> (TempDir, PathBuf) {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("book.pdf");
    write_pdf(&path, spec).expect("write PDF fixture");
    (directory, path)
}

/// Builds a page with roughly [`CHARS_PER_PAGE`] characters and a marker.
fn dense_page(number: usize) -> PdfPage {
    let marker = format!("Pagina{number} ");
    let words = (CHARS_PER_PAGE.saturating_sub(marker.len()) / 8).max(1);
    PdfPage::new(format!("{marker}{}", "palabra ".repeat(words)))
}

fn dense_pages(count: usize) -> Vec<PdfPage> {
    (1..=count).map(dense_page).collect()
}

fn outlined_book() -> PdfSpec {
    PdfSpec {
        pages: dense_pages(6),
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
    assert_eq!(outline.chapters.len(), 2);
    assert_eq!(outline.chapters[0].title, "Capítulo 1");
    assert_eq!(outline.chapters[0].level, 1);
    assert_eq!(outline.chapters[1].title, "Capítulo 2");
    assert_eq!(outline.chapters[1].level, 1);
    assert!(outline.warnings.is_empty());
}

#[test]
fn extracts_the_pages_of_one_chapter() {
    let (_directory, path) = fixture(&outlined_book());

    let first = extract_chapter(&path, 1).expect("chapter 1");
    assert_eq!(first.chapter.title, "Capítulo 1");
    assert!(first.text.contains("Pagina1"));
    assert!(first.text.contains("Pagina3"));
    assert!(!first.text.contains("Pagina4"));

    let second = extract_chapter(&path, 2).expect("chapter 2");
    assert!(second.text.contains("Pagina4"));
    assert!(second.text.contains("Pagina6"));
    assert!(!second.text.contains("Pagina3"));
}

#[test]
fn groups_pages_by_text_when_there_is_no_outline() {
    let spec = PdfSpec {
        pages: dense_pages(6),
        outline: vec![],
        ..PdfSpec::default()
    };
    let (_directory, path) = fixture(&spec);
    let outline = inspect(&path).expect("inspect PDF");

    assert_eq!(outline.chapters.len(), 2);
    assert_eq!(outline.chapters[0].title, "Páginas 1-3");
    assert_eq!(outline.chapters[0].id, "pdf:pages-1-3");
    assert_eq!(outline.chapters[1].title, "Páginas 4-6");
    assert!(extract_chapter(&path, 2)
        .expect("chapter 2")
        .text
        .contains("Pagina6"));
}

#[test]
fn keeps_a_short_document_in_a_single_chapter() {
    let spec = PdfSpec {
        pages: dense_pages(2),
        outline: vec![],
        ..PdfSpec::default()
    };
    let (_directory, path) = fixture(&spec);
    let outline = inspect(&path).expect("inspect PDF");

    assert_eq!(outline.chapters.len(), 1);
    assert_eq!(outline.chapters[0].title, "Páginas 1-2");
}

#[test]
fn adds_a_prefix_chapter_when_the_first_bookmark_starts_later() {
    let spec = PdfSpec {
        pages: dense_pages(6),
        outline: vec![PdfOutlineEntry::chapter("Capítulo", 4)],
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
        .contains("Pagina3"));
}

#[test]
fn merges_bookmarks_that_start_on_the_same_page() {
    let spec = PdfSpec {
        pages: dense_pages(6),
        outline: vec![
            PdfOutlineEntry::chapter("Primero", 1),
            PdfOutlineEntry::nested("Duplicado", 1, 2),
            PdfOutlineEntry::chapter("Segundo", 4),
        ],
        ..PdfSpec::default()
    };
    let (_directory, path) = fixture(&spec);
    let outline = inspect(&path).expect("inspect PDF");

    assert_eq!(outline.chapters.len(), 2);
    assert_eq!(outline.chapters[0].title, "Primero");
    let first = extract_chapter(&path, 1).expect("chapter 1");
    assert!(first.text.contains("Pagina1"));
    assert!(first.text.contains("Pagina3"));
    assert!(!first.text.contains("Pagina4"));
}

#[test]
fn unusable_bookmark_titles_fall_back_to_page_groups() {
    let spec = PdfSpec {
        pages: dense_pages(2),
        outline: vec![PdfOutlineEntry::chapter("   ", 1)],
        ..PdfSpec::default()
    };
    let (_directory, path) = fixture(&spec);
    let outline = inspect(&path).expect("inspect PDF");

    assert_eq!(outline.chapters.len(), 1);
    assert_eq!(outline.chapters[0].title, "Páginas 1-2");
    assert_eq!(outline.warnings.len(), 1);
}

#[test]
fn pages_without_text_are_reported_when_extracted() {
    let spec = PdfSpec {
        pages: vec![PdfPage::new(""), PdfPage::new("")],
        outline: vec![],
        ..PdfSpec::default()
    };
    let (_directory, path) = fixture(&spec);

    let error = extract_chapter(&path, 1).expect_err("empty pages");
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
            available: 2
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
