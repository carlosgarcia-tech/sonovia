//! Test-only builders for small EPUB and PDF fixtures.
//!
//! Keeping fixture construction in code makes tests readable and avoids opaque
//! binary files in the repository. This crate is never used by production
//! binaries.

use std::error::Error;
use std::fs::File;
use std::io::Write;
use std::path::Path;

mod audio;
mod engine;
mod mp3;
mod stamp;
pub use audio::{AssemblyCall, FakeAudioAssembler};
pub use engine::{FakeTtsEngine, RecordedCall};
pub use mp3::{
    mp3_duration_ms, mp3_frames, FRAME_BYTES, FRAME_DURATION_MS, SAMPLES_PER_FRAME, SAMPLE_RATE,
};
pub use stamp::edge_stamp;

use lopdf::content::{Content, Operation};
use lopdf::{dictionary, text_string, Bookmark, Document, Object, Stream};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// EPUB version emitted by the fixture builder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EpubVersion {
    /// EPUB 2 with an NCX table of contents.
    Epub2,
    /// EPUB 3 with an XHTML navigation document.
    #[default]
    Epub3,
}

/// One XHTML document in the reading order.
#[derive(Debug, Clone)]
pub struct EpubChapter {
    /// Manifest id.
    pub id: String,
    /// Path relative to the package directory.
    pub href: String,
    /// Document title used in the XHTML head.
    pub title: String,
    /// Raw HTML placed inside `<body>`.
    pub body: String,
}

impl EpubChapter {
    /// Creates a chapter fixture.
    pub fn new(
        id: impl Into<String>,
        href: impl Into<String>,
        title: impl Into<String>,
        body: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            href: href.into(),
            title: title.into(),
            body: body.into(),
        }
    }
}

/// One table-of-contents entry.
#[derive(Debug, Clone)]
pub struct EpubTocEntry {
    /// Visible label.
    pub label: String,
    /// Target href, optionally with a fragment.
    pub href: String,
    /// One-based nesting depth.
    pub depth: u8,
}

impl EpubTocEntry {
    /// Creates a flat TOC entry.
    pub fn chapter(label: impl Into<String>, href: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            href: href.into(),
            depth: 1,
        }
    }

    /// Creates a nested TOC entry.
    pub fn nested(label: impl Into<String>, href: impl Into<String>, depth: u8) -> Self {
        Self {
            label: label.into(),
            href: href.into(),
            depth,
        }
    }
}

/// Description of an EPUB fixture.
#[derive(Debug, Clone)]
pub struct EpubSpec {
    /// Package version.
    pub version: EpubVersion,
    /// Optional `<dc:title>`.
    pub title: Option<String>,
    /// Zero or more `<dc:creator>` values.
    pub authors: Vec<String>,
    /// Optional `<dc:language>`.
    pub language: Option<String>,
    /// Optional `<dc:publisher>`.
    pub publisher: Option<String>,
    /// Documents in spine order.
    pub chapters: Vec<EpubChapter>,
    /// TOC entries, ordered as they appear in the navigation document.
    pub toc: Vec<EpubTocEntry>,
    /// Optional `META-INF/encryption.xml` contents.
    pub encryption_xml: Option<String>,
}

impl Default for EpubSpec {
    fn default() -> Self {
        Self {
            version: EpubVersion::Epub3,
            title: Some("Libro de prueba".to_owned()),
            authors: vec!["Ana Autora".to_owned()],
            language: Some("es".to_owned()),
            publisher: Some("Editorial de prueba".to_owned()),
            chapters: Vec::new(),
            toc: Vec::new(),
            encryption_xml: None,
        }
    }
}

/// One page of a PDF fixture.
#[derive(Debug, Clone)]
pub struct PdfPage {
    /// Text drawn on the page. Keep it ASCII: the fixture uses WinAnsi.
    pub text: String,
}

impl PdfPage {
    /// Creates a page with the given text.
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

/// One bookmark in a PDF fixture.
#[derive(Debug, Clone)]
pub struct PdfOutlineEntry {
    /// Bookmark title.
    pub title: String,
    /// One-based page where the bookmark starts.
    pub page: usize,
    /// One-based nesting level.
    pub level: u8,
}

impl PdfOutlineEntry {
    /// Creates a top-level bookmark.
    pub fn chapter(title: impl Into<String>, page: usize) -> Self {
        Self {
            title: title.into(),
            page,
            level: 1,
        }
    }

    /// Creates a nested bookmark.
    pub fn nested(title: impl Into<String>, page: usize, level: u8) -> Self {
        Self {
            title: title.into(),
            page,
            level,
        }
    }
}

/// Description of a PDF fixture.
#[derive(Debug, Clone)]
pub struct PdfSpec {
    /// Optional document title.
    pub title: Option<String>,
    /// Optional author.
    pub author: Option<String>,
    /// Optional publisher.
    pub publisher: Option<String>,
    /// Optional primary language.
    pub language: Option<String>,
    /// Pages in order.
    pub pages: Vec<PdfPage>,
    /// Bookmarks in outline order.
    pub outline: Vec<PdfOutlineEntry>,
}

impl Default for PdfSpec {
    fn default() -> Self {
        Self {
            title: Some("PDF de prueba".to_owned()),
            author: Some("Autor de prueba".to_owned()),
            publisher: Some("Editorial".to_owned()),
            language: Some("es-ES".to_owned()),
            pages: vec![PdfPage::new("Page 1")],
            outline: Vec::new(),
        }
    }
}

/// Writes an EPUB fixture to `path`.
pub fn write_epub(path: &Path, spec: &EpubSpec) -> Result<(), Box<dyn Error>> {
    let file = File::create(path)?;
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);

    writer.start_file("mimetype", options)?;
    writer.write_all(b"application/epub+zip")?;
    writer.start_file("META-INF/container.xml", options)?;
    writer.write_all(container().as_bytes())?;
    if let Some(encryption) = &spec.encryption_xml {
        writer.start_file("META-INF/encryption.xml", options)?;
        writer.write_all(encryption.as_bytes())?;
    }
    writer.start_file("OEBPS/content.opf", options)?;
    writer.write_all(opf(spec).as_bytes())?;

    match spec.version {
        EpubVersion::Epub3 => {
            writer.start_file("OEBPS/nav.xhtml", options)?;
            writer.write_all(navigation(spec).as_bytes())?;
        }
        EpubVersion::Epub2 => {
            writer.start_file("OEBPS/toc.ncx", options)?;
            writer.write_all(ncx(spec).as_bytes())?;
        }
    }

    for chapter in &spec.chapters {
        writer.start_file(format!("OEBPS/{}", chapter.href), options)?;
        writer.write_all(chapter_xhtml(chapter).as_bytes())?;
    }

    writer.finish()?;
    Ok(())
}

/// Writes a PDF fixture to `path`.
pub fn write_pdf(path: &Path, spec: &PdfSpec) -> Result<(), Box<dyn Error>> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();

    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! { "F1" => font_id },
    });

    let mut page_ids = Vec::new();
    for page in &spec.pages {
        let operations = vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), 12.into()]),
            Operation::new("Td", vec![72.into(), 720.into()]),
            Operation::new("Tj", vec![Object::string_literal(page.text.as_str())]),
            Operation::new("ET", vec![]),
        ];
        let content = Content { operations };
        let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode()?));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
            "Resources" => resources_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        });
        page_ids.push(page_id);
    }

    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => page_ids.iter().map(|id| Object::Reference(*id)).collect::<Vec<_>>(),
            "Count" => page_ids.len() as i64,
        }),
    );

    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);

    if let Some(language) = &spec.language {
        if let Ok(catalog) = doc.catalog_mut() {
            catalog.set("Lang", text_string(language));
        }
    }

    let mut info = dictionary! {};
    set_text(&mut info, "Title", spec.title.as_deref());
    set_text(&mut info, "Author", spec.author.as_deref());
    set_text(&mut info, "Publisher", spec.publisher.as_deref());
    if !info.is_empty() {
        let info_id = doc.add_object(info);
        doc.trailer.set("Info", info_id);
    }

    if !spec.outline.is_empty() {
        let mut parents: Vec<u32> = Vec::new();
        for entry in &spec.outline {
            let page_index = entry
                .page
                .saturating_sub(1)
                .min(page_ids.len().saturating_sub(1));
            let bookmark = Bookmark::new(
                entry.title.clone(),
                [0.0, 0.0, 0.0],
                0,
                page_ids[page_index],
            );
            let level = usize::from(entry.level.max(1)).min(parents.len() + 1);
            let parent = (level > 1).then(|| parents[level - 2]);
            let id = doc.add_bookmark(bookmark, parent);
            parents.truncate(level - 1);
            parents.push(id);
        }
        if let Some(outline) = doc.build_outline() {
            if let Ok(catalog) = doc.catalog_mut() {
                catalog.set("Outlines", outline);
            }
        }
    }

    doc.save(path)?;
    Ok(())
}

fn container() -> String {
    r#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>"#
        .to_owned()
}

fn opf(spec: &EpubSpec) -> String {
    let (version, nav_item, spine_toc) = match spec.version {
        EpubVersion::Epub3 => (
            "3.0",
            r#"<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>"#
                .to_owned(),
            String::new(),
        ),
        EpubVersion::Epub2 => (
            "2.0",
            r#"<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>"#
                .to_owned(),
            r#" toc="ncx""#.to_owned(),
        ),
    };

    let mut metadata =
        r#"<dc:identifier id="uid">urn:uuid:sonovia-fixture</dc:identifier>"#.to_owned();
    if let Some(title) = &spec.title {
        metadata.push_str(&format!("<dc:title>{}</dc:title>", escape_xml(title)));
    }
    for author in &spec.authors {
        metadata.push_str(&format!("<dc:creator>{}</dc:creator>", escape_xml(author)));
    }
    if let Some(language) = &spec.language {
        metadata.push_str(&format!(
            "<dc:language>{}</dc:language>",
            escape_xml(language)
        ));
    }
    if let Some(publisher) = &spec.publisher {
        metadata.push_str(&format!(
            "<dc:publisher>{}</dc:publisher>",
            escape_xml(publisher)
        ));
    }

    let mut manifest = nav_item;
    for chapter in &spec.chapters {
        manifest.push_str(&format!(
            r#"<item id="{}" href="{}" media-type="application/xhtml+xml"/>"#,
            escape_xml(&chapter.id),
            escape_xml(&chapter.href)
        ));
    }

    let spine = spec
        .chapters
        .iter()
        .map(|chapter| format!(r#"<itemref idref="{}"/>"#, escape_xml(&chapter.id)))
        .collect::<String>();

    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="{version}" unique-identifier="uid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    {metadata}
  </metadata>
  <manifest>
    {manifest}
  </manifest>
  <spine{spine_toc}>
    {spine}
  </spine>
</package>"#
    )
}

fn navigation(spec: &EpubSpec) -> String {
    let tree = build_tree(&spec.toc);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
  <head><title>Índice</title></head>
  <body>
    <nav epub:type="toc">{}</nav>
  </body>
</html>"#,
        render_nav(&tree)
    )
}

fn ncx(spec: &EpubSpec) -> String {
    let points = spec
        .toc
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            format!(
                r#"<navPoint id="np{}" playOrder="{}"><navLabel><text>{}</text></navLabel><content src="{}"/></navPoint>"#,
                index + 1,
                index + 1,
                escape_xml(&entry.label),
                escape_xml(&entry.href)
            )
        })
        .collect::<String>();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
  <head><meta name="dtb:uid" content="urn:uuid:sonovia-fixture"/></head>
  <docTitle><text>{}</text></docTitle>
  <navMap>{}</navMap>
</ncx>"#,
        escape_xml(spec.title.as_deref().unwrap_or("Fixture")),
        points
    )
}

fn chapter_xhtml(chapter: &EpubChapter) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml">
  <head><title>{}</title></head>
  <body>{}</body>
</html>"#,
        escape_xml(&chapter.title),
        chapter.body
    )
}

#[derive(Debug, Clone)]
struct NavNode {
    label: String,
    href: String,
    children: Vec<NavNode>,
}

fn build_tree(entries: &[EpubTocEntry]) -> Vec<NavNode> {
    let mut roots = Vec::new();
    let mut stack: Vec<NavNode> = Vec::new();
    let mut depths: Vec<u8> = Vec::new();

    for entry in entries {
        let depth = entry
            .depth
            .max(1)
            .min(u8::try_from(stack.len() + 1).unwrap_or(u8::MAX));
        while depths.len() >= usize::from(depth) {
            let node = stack.pop().expect("stack matches depths");
            let _ = depths.pop();
            match stack.last_mut() {
                Some(parent) => parent.children.push(node),
                None => roots.push(node),
            }
        }
        depths.push(depth);
        stack.push(NavNode {
            label: entry.label.clone(),
            href: entry.href.clone(),
            children: Vec::new(),
        });
    }

    while let Some(node) = stack.pop() {
        let _ = depths.pop();
        match stack.last_mut() {
            Some(parent) => parent.children.push(node),
            None => roots.push(node),
        }
    }

    roots
}

fn render_nav(nodes: &[NavNode]) -> String {
    let mut output = String::from("<ol>");
    for node in nodes {
        output.push_str(&format!(
            r#"<li><a href="{}">{}</a>{}</li>"#,
            escape_xml(&node.href),
            escape_xml(&node.label),
            if node.children.is_empty() {
                String::new()
            } else {
                render_nav(&node.children)
            }
        ));
    }
    output.push_str("</ol>");
    output
}

fn set_text(dictionary: &mut lopdf::Dictionary, key: &str, value: Option<&str>) {
    if let Some(value) = value {
        dictionary.set(key, text_string(value));
    }
}

fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
