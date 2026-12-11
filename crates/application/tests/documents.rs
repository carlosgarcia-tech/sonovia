use sonovia_application::{extract_document_chapter, inspect_document};
use sonovia_domain::DocumentFormat;
use sonovia_test_support::{write_epub, EpubChapter, EpubSpec, EpubTocEntry};

#[test]
fn inspects_and_extracts_through_the_application_layer() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("book.epub");
    let spec = EpubSpec {
        chapters: vec![EpubChapter::new(
            "c1",
            "ch1.xhtml",
            "Capítulo 1",
            "<h1>Capítulo 1</h1><p>Texto de prueba.</p>",
        )],
        toc: vec![EpubTocEntry::chapter("Capítulo 1", "ch1.xhtml")],
        ..EpubSpec::default()
    };
    write_epub(&path, &spec).expect("write EPUB fixture");

    let outline = inspect_document(&path).expect("inspect");
    assert_eq!(outline.format, DocumentFormat::Epub);
    assert_eq!(outline.chapters.len(), 1);

    let chapter = extract_document_chapter(&path, 1).expect("extract");
    assert_eq!(chapter.chapter.title, "Capítulo 1");
    assert_eq!(chapter.text, "Capítulo 1\n\nTexto de prueba.");
}
