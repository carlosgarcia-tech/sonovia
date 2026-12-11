use std::path::PathBuf;

use sonovia_document::{extract_chapter, inspect};
use sonovia_domain::{DocumentError, DocumentFormat};
use sonovia_test_support::{write_epub, EpubChapter, EpubSpec, EpubTocEntry, EpubVersion};
use tempfile::TempDir;

fn fixture(spec: &EpubSpec) -> (TempDir, PathBuf) {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("book.epub");
    write_epub(&path, spec).expect("write EPUB fixture");
    (directory, path)
}

fn two_chapters() -> EpubSpec {
    EpubSpec {
        chapters: vec![
            EpubChapter::new(
                "c1",
                "ch1.xhtml",
                "Capítulo 1",
                "<h1>Capítulo 1</h1><p>Hola &amp; adiós.</p>",
            ),
            EpubChapter::new(
                "c2",
                "ch2.xhtml",
                "Capítulo 2",
                "<h1>Capítulo 2</h1><p>Segundo capítulo.</p>",
            ),
        ],
        toc: vec![
            EpubTocEntry::chapter("Capítulo 1", "ch1.xhtml"),
            EpubTocEntry::nested("Sección 1.1", "ch1.xhtml#s1", 2),
            EpubTocEntry::chapter("Capítulo 2", "ch2.xhtml"),
        ],
        ..EpubSpec::default()
    }
}

#[test]
fn inspects_metadata_and_nested_toc() {
    let (_directory, path) = fixture(&two_chapters());
    let outline = inspect(&path).expect("inspect EPUB");

    assert_eq!(outline.format, DocumentFormat::Epub);
    assert_eq!(outline.metadata.title.as_deref(), Some("Libro de prueba"));
    assert_eq!(outline.metadata.authors, vec!["Ana Autora"]);
    assert_eq!(outline.metadata.language.as_deref(), Some("es"));
    assert_eq!(
        outline.metadata.publisher.as_deref(),
        Some("Editorial de prueba")
    );
    assert_eq!(outline.chapters.len(), 2);
    assert_eq!(outline.chapters[0].title, "Capítulo 1");
    assert_eq!(outline.chapters[0].level, 1);
    assert_eq!(outline.chapters[1].title, "Capítulo 2");
    assert!(outline.warnings.is_empty());
}

#[test]
fn extracts_one_chapter_as_plain_text() {
    let (_directory, path) = fixture(&two_chapters());

    let first = extract_chapter(&path, 1).expect("extract chapter 1");
    assert_eq!(first.chapter.title, "Capítulo 1");
    assert_eq!(first.text, "Capítulo 1\n\nHola & adiós.");

    let second = extract_chapter(&path, 2).expect("extract chapter 2");
    assert_eq!(second.text, "Capítulo 2\n\nSegundo capítulo.");
}

#[test]
fn falls_back_to_spine_order_without_toc() {
    let spec = EpubSpec {
        chapters: vec![
            EpubChapter::new("c1", "one.xhtml", "Uno", "<p>Primero</p>"),
            EpubChapter::new("c2", "two.xhtml", "Dos", "<p>Segundo</p>"),
            EpubChapter::new("c3", "three.xhtml", "Tres", "<p>Tercero</p>"),
        ],
        toc: vec![],
        ..EpubSpec::default()
    };
    let (_directory, path) = fixture(&spec);
    let outline = inspect(&path).expect("inspect EPUB");

    assert_eq!(outline.chapters.len(), 3);
    assert_eq!(outline.chapters[0].title, "Sección 1");
    assert_eq!(outline.chapters[2].title, "Sección 3");
    assert_eq!(extract_chapter(&path, 2).expect("extract").text, "Segundo");
}

#[test]
fn merges_spine_documents_until_the_next_toc_target() {
    let spec = EpubSpec {
        chapters: vec![
            EpubChapter::new("c1", "one.xhtml", "Uno", "<p>Primera parte</p>"),
            EpubChapter::new("c2", "two.xhtml", "Dos", "<p>Segunda parte</p>"),
            EpubChapter::new("c3", "three.xhtml", "Tres", "<p>Tercera parte</p>"),
        ],
        toc: vec![
            EpubTocEntry::chapter("Capítulo 1", "one.xhtml"),
            EpubTocEntry::chapter("Capítulo 2", "three.xhtml"),
        ],
        ..EpubSpec::default()
    };
    let (_directory, path) = fixture(&spec);
    let outline = inspect(&path).expect("inspect EPUB");

    assert_eq!(outline.chapters.len(), 2);
    assert_eq!(
        extract_chapter(&path, 1).expect("chapter 1").text,
        "Primera parte\n\nSegunda parte"
    );
    assert_eq!(
        extract_chapter(&path, 2).expect("chapter 2").text,
        "Tercera parte"
    );
}

#[test]
fn adds_a_prefix_chapter_before_the_first_toc_target() {
    let spec = EpubSpec {
        chapters: vec![
            EpubChapter::new("c1", "intro.xhtml", "Intro", "<p>Portada</p>"),
            EpubChapter::new("c2", "one.xhtml", "Uno", "<p>Capítulo</p>"),
        ],
        toc: vec![EpubTocEntry::chapter("Capítulo 1", "one.xhtml")],
        ..EpubSpec::default()
    };
    let (_directory, path) = fixture(&spec);
    let outline = inspect(&path).expect("inspect EPUB");

    assert_eq!(outline.chapters.len(), 2);
    assert_eq!(outline.chapters[0].title, "Inicio");
    assert_eq!(outline.chapters[1].title, "Capítulo 1");
    assert_eq!(
        extract_chapter(&path, 1).expect("chapter 1").text,
        "Portada"
    );
}

#[test]
fn reads_epub2_ncx_toc() {
    let spec = EpubSpec {
        version: EpubVersion::Epub2,
        chapters: vec![
            EpubChapter::new("c1", "ch1.xhtml", "Uno", "<p>Primero</p>"),
            EpubChapter::new("c2", "ch2.xhtml", "Dos", "<p>Segundo</p>"),
        ],
        toc: vec![
            EpubTocEntry::chapter("Capítulo 1", "ch1.xhtml"),
            EpubTocEntry::chapter("Capítulo 2", "ch2.xhtml"),
        ],
        ..EpubSpec::default()
    };
    let (_directory, path) = fixture(&spec);
    let outline = inspect(&path).expect("inspect EPUB2");

    assert_eq!(outline.chapters.len(), 2);
    assert_eq!(outline.chapters[0].title, "Capítulo 1");
    assert_eq!(outline.chapters[1].title, "Capítulo 2");
}

#[test]
fn warns_about_toc_entries_outside_the_spine() {
    let spec = EpubSpec {
        chapters: vec![EpubChapter::new("c1", "ch1.xhtml", "Uno", "<p>Primero</p>")],
        toc: vec![
            EpubTocEntry::chapter("Válido", "ch1.xhtml"),
            EpubTocEntry::chapter("Fuera", "missing.xhtml"),
        ],
        ..EpubSpec::default()
    };
    let (_directory, path) = fixture(&spec);
    let outline = inspect(&path).expect("inspect EPUB");

    assert_eq!(outline.chapters.len(), 1);
    assert_eq!(outline.warnings.len(), 1);
    assert!(outline.warnings[0].contains("1 entrada"));
}

#[test]
fn empty_chapters_are_reported_when_extracted() {
    let spec = EpubSpec {
        chapters: vec![
            EpubChapter::new("c1", "ch1.xhtml", "Uno", "<p>Texto</p>"),
            EpubChapter::new("c2", "ch2.xhtml", "Dos", ""),
        ],
        toc: vec![
            EpubTocEntry::chapter("Uno", "ch1.xhtml"),
            EpubTocEntry::chapter("Dos", "ch2.xhtml"),
        ],
        ..EpubSpec::default()
    };
    let (_directory, path) = fixture(&spec);

    let error = extract_chapter(&path, 2).expect_err("empty chapter");
    assert!(matches!(error, DocumentError::Empty));
}

#[test]
fn reports_chapters_out_of_range() {
    let (_directory, path) = fixture(&two_chapters());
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
fn rejects_an_epub_without_readable_chapters() {
    let spec = EpubSpec {
        chapters: vec![],
        toc: vec![],
        ..EpubSpec::default()
    };
    let (_directory, path) = fixture(&spec);
    let error = inspect(&path).expect_err("empty EPUB");
    assert!(matches!(error, DocumentError::Empty));
}

#[test]
fn malformed_epub_is_a_parse_error() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("broken.epub");
    std::fs::write(&path, b"PK\x03\x04this is not a real zip").expect("write fixture");

    let error = inspect(&path).expect_err("broken EPUB");
    assert!(matches!(error, DocumentError::Parse(_)));
}

#[test]
fn encrypted_content_is_rejected_with_a_typed_error() {
    let spec = EpubSpec {
        chapters: vec![EpubChapter::new("c1", "ch1.xhtml", "Uno", "<p>Secreto</p>")],
        toc: vec![EpubTocEntry::chapter("Uno", "ch1.xhtml")],
        encryption_xml: Some(
            r#"<?xml version="1.0"?>
<encryption xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
  <enc:EncryptedData>
    <enc:CipherData>
      <enc:CipherReference URI="OEBPS/ch1.xhtml"/>
    </enc:CipherData>
  </enc:EncryptedData>
</encryption>"#
                .to_owned(),
        ),
        ..EpubSpec::default()
    };
    let (_directory, path) = fixture(&spec);

    let error = inspect(&path).expect_err("encrypted EPUB");
    assert!(matches!(error, DocumentError::Encrypted));
}

#[test]
fn font_obfuscation_does_not_block_the_book() {
    let spec = EpubSpec {
        chapters: vec![EpubChapter::new("c1", "ch1.xhtml", "Uno", "<p>Legible</p>")],
        toc: vec![EpubTocEntry::chapter("Uno", "ch1.xhtml")],
        encryption_xml: Some(
            r#"<encryption xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
  <enc:EncryptedData>
    <enc:CipherData>
      <enc:CipherReference URI="OEBPS/fonts/book.otf"/>
    </enc:CipherData>
  </enc:EncryptedData>
</encryption>"#
                .to_owned(),
        ),
        ..EpubSpec::default()
    };
    let (_directory, path) = fixture(&spec);

    let outline = inspect(&path).expect("EPUB with obfuscated fonts");
    assert_eq!(outline.chapters.len(), 1);
    assert_eq!(extract_chapter(&path, 1).expect("extract").text, "Legible");
}
