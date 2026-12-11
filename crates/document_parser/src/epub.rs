//! EPUB parsing through `rbook`, with a predictable chapter model.
//!
//! Chapters are derived from the EPUB table of contents mapped onto the spine,
//! because the TOC is the author's own reading structure. When there is no
//! usable TOC, each readable spine document becomes a chapter. TOC entries that
//! point to the same XHTML resource are merged, since extraction happens per
//! resource.

use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;

use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};
use rbook::epub::toc::EpubTocEntry;
use rbook::Epub;
use sonovia_domain::{
    ChapterContent, ChapterSummary, DocumentError, DocumentFormat, DocumentMetadata,
    DocumentOutline, DocumentResult,
};

use crate::text::clean_document_text;
use crate::xhtml;

/// A parsed EPUB plus the mapping needed to extract each chapter.
pub(crate) struct EpubDocument {
    epub: Epub,
    outline: DocumentOutline,
    chapters: Vec<EpubChapter>,
    spine: Vec<String>,
}

struct EpubChapter {
    spine: Range<usize>,
}

/// TOC entry mapped to a spine position.
struct Boundary {
    position: usize,
    title: String,
    level: u8,
}

impl EpubDocument {
    pub(crate) fn open(path: &Path) -> DocumentResult<Self> {
        let epub = Epub::open(path)
            .map_err(|error| DocumentError::Parse(format!("cannot open EPUB: {error}")))?;
        if encrypts_content(&epub)? {
            return Err(DocumentError::Encrypted);
        }
        let spine = read_spine(&epub);
        if spine.is_empty() {
            return Err(DocumentError::Empty);
        }

        let mut warnings = Vec::new();
        let boundaries = read_boundaries(&epub, &spine, &mut warnings);
        let (chapters, summaries) = build_chapters(&spine, boundaries);

        let outline = DocumentOutline {
            format: DocumentFormat::Epub,
            metadata: read_metadata(&epub),
            chapters: summaries,
            warnings,
        };

        Ok(Self {
            epub,
            outline,
            chapters,
            spine,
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
        let range = self.chapters[index - 1].spine.clone();

        let mut blocks = Vec::new();
        for href in &self.spine[range] {
            let xhtml = self
                .epub
                .read_resource_str(href.as_str())
                .map_err(|error| {
                    DocumentError::Parse(format!("cannot read EPUB resource {href}: {error}"))
                })?;
            let text = xhtml::to_text(&xhtml).map_err(|error| {
                DocumentError::Parse(format!("cannot parse EPUB chapter {href}: {error}"))
            })?;
            if !text.is_empty() {
                blocks.push(text);
            }
        }

        let text = clean_document_text(&blocks.join("\n\n"));
        if text.is_empty() {
            return Err(DocumentError::Empty);
        }

        Ok(ChapterContent {
            chapter: chapter.clone(),
            text,
        })
    }
}

/// Whether the EPUB encryption manifest protects readable content.
///
/// EPUB also uses `encryption.xml` for harmless font obfuscation, so the mere
/// presence of the file is not enough: only encrypted XHTML/XML resources mean
/// the book cannot be read.
fn encrypts_content(epub: &Epub) -> DocumentResult<bool> {
    let Ok(xml) = epub.read_resource_str("/META-INF/encryption.xml") else {
        return Ok(false);
    };
    encryption_targets_content(&xml).map_err(|error| {
        DocumentError::Parse(format!("cannot parse EPUB encryption metadata: {error}"))
    })
}

fn encryption_targets_content(xml: &str) -> Result<bool, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().check_end_names = false;
    reader.config_mut().allow_dangling_amp = true;

    loop {
        match reader.read_event() {
            Ok(Event::Eof) => return Ok(false),
            Ok(Event::Start(element) | Event::Empty(element)) => {
                let name = element.local_name();
                if !name.as_ref().eq_ignore_ascii_case("CipherReference") {
                    continue;
                }
                for attribute in element.attributes().flatten() {
                    let key = attribute.key.local_name();
                    if !key.as_ref().eq_ignore_ascii_case("URI") {
                        continue;
                    }
                    let Ok(uri) = attribute.normalized_value(XmlVersion::Implicit1_0) else {
                        continue;
                    };
                    if is_readable_resource(&uri) {
                        return Ok(true);
                    }
                }
            }
            Ok(_) => {}
            Err(error) => return Err(error.to_string()),
        }
    }
}

fn is_readable_resource(uri: &str) -> bool {
    let path = uri
        .split(['#', '?'])
        .next()
        .unwrap_or(uri)
        .to_ascii_lowercase();
    [".xhtml", ".html", ".htm", ".xht", ".xml", ".ncx", ".opf"]
        .iter()
        .any(|extension| path.ends_with(extension))
}

fn read_metadata(epub: &Epub) -> DocumentMetadata {
    let metadata = epub.metadata();
    let title = non_empty(metadata.title().map(|value| value.value()));
    let authors = metadata
        .creators()
        .filter_map(|value| non_empty(Some(value.value())))
        .collect();
    let language = metadata
        .languages()
        .find_map(|value| non_empty(Some(value.value())));
    let publisher = metadata
        .publishers()
        .find_map(|value| non_empty(Some(value.value())));

    DocumentMetadata {
        title,
        authors,
        language,
        publisher,
    }
}

fn non_empty(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// Absolute resource paths of readable spine documents, in reading order.
fn read_spine(epub: &Epub) -> Vec<String> {
    epub.spine()
        .iter()
        .filter_map(|entry| {
            let resource = entry.resource()?;
            let href = resource.key().value()?.to_owned();
            let readable = entry
                .manifest_entry()
                .map(|manifest| {
                    let kind = manifest.kind();
                    kind.subtype().eq_ignore_ascii_case("xhtml")
                        || kind.subtype().eq_ignore_ascii_case("html")
                })
                .unwrap_or(true);
            readable.then_some(href)
        })
        .collect()
}

fn read_boundaries(epub: &Epub, spine: &[String], warnings: &mut Vec<String>) -> Vec<Boundary> {
    let positions: HashMap<&str, usize> = spine
        .iter()
        .enumerate()
        .map(|(index, href)| (href.as_str(), index))
        .collect();

    let mut boundaries = Vec::new();
    let mut seen_targets = 0_usize;
    let mut ignored = 0_usize;

    for root in epub.toc().iter() {
        collect_boundary(
            &root,
            &positions,
            &mut boundaries,
            &mut seen_targets,
            &mut ignored,
        );
        for entry in root.flatten() {
            collect_boundary(
                &entry,
                &positions,
                &mut boundaries,
                &mut seen_targets,
                &mut ignored,
            );
        }
    }

    if ignored > 0 {
        warnings.push(format!(
            "se ignoraron {ignored} entrada(s) del índice que no apuntan a la secuencia de lectura"
        ));
    }
    if seen_targets > 0 && boundaries.is_empty() {
        warnings.push(
            "el índice del EPUB no se pudo mapear a la secuencia de lectura; se usan los documentos en orden"
                .to_owned(),
        );
    }

    // Stable sort keeps the author's order for two TOC entries that start at
    // the same spine document; the first one wins.
    boundaries.sort_by_key(|boundary| boundary.position);
    boundaries.dedup_by_key(|boundary| boundary.position);
    boundaries
}

fn collect_boundary(
    entry: &EpubTocEntry<'_>,
    positions: &HashMap<&str, usize>,
    boundaries: &mut Vec<Boundary>,
    seen_targets: &mut usize,
    ignored: &mut usize,
) {
    let title = entry.label().trim();
    if title.is_empty() {
        return;
    }
    *seen_targets += 1;

    let Some(href) = entry
        .resource()
        .and_then(|resource| resource.key().value().map(str::to_owned))
    else {
        *ignored += 1;
        return;
    };

    let Some(position) = positions.get(href.as_str()).copied() else {
        *ignored += 1;
        return;
    };
    boundaries.push(Boundary {
        position,
        title: title.to_owned(),
        level: u8::try_from(entry.depth()).unwrap_or(u8::MAX).max(1),
    });
}

fn build_chapters(
    spine: &[String],
    boundaries: Vec<Boundary>,
) -> (Vec<EpubChapter>, Vec<ChapterSummary>) {
    if boundaries.is_empty() {
        let chapters = (0..spine.len())
            .map(|position| EpubChapter {
                spine: position..position + 1,
            })
            .collect::<Vec<_>>();
        let summaries = chapters
            .iter()
            .enumerate()
            .map(|(index, _)| {
                ChapterSummary::new(
                    index + 1,
                    format!("epub:{}", spine[index]),
                    format!("Sección {}", index + 1),
                    1,
                )
            })
            .collect();
        return (chapters, summaries);
    }

    let mut starts = boundaries;
    if starts[0].position > 0 {
        starts.insert(
            0,
            Boundary {
                position: 0,
                title: "Inicio".to_owned(),
                level: 1,
            },
        );
    }

    let mut chapters = Vec::with_capacity(starts.len());
    let mut summaries = Vec::with_capacity(starts.len());
    for (index, start) in starts.iter().enumerate() {
        let end = starts
            .get(index + 1)
            .map_or(spine.len(), |next| next.position);
        chapters.push(EpubChapter {
            spine: start.position..end,
        });
        summaries.push(ChapterSummary::new(
            index + 1,
            format!("epub:{}", spine[start.position]),
            &start.title,
            start.level,
        ));
    }

    (chapters, summaries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_obfuscation_is_not_encrypted_content() {
        let xml = r#"<?xml version="1.0"?>
<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container"
            xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
  <enc:EncryptedData>
    <enc:CipherData>
      <enc:CipherReference URI="OEBPS/fonts/book.otf"/>
    </enc:CipherData>
  </enc:EncryptedData>
</encryption>"#;
        assert_eq!(encryption_targets_content(xml), Ok(false));
    }

    #[test]
    fn encrypted_xhtml_is_detected() {
        let xml = r#"<encryption xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
  <enc:EncryptedData>
    <enc:CipherData>
      <enc:CipherReference URI="OEBPS/chapter1.xhtml"/>
    </enc:CipherData>
  </enc:EncryptedData>
</encryption>"#;
        assert_eq!(encryption_targets_content(xml), Ok(true));
    }

    #[test]
    fn fragments_and_queries_do_not_hide_content() {
        assert!(is_readable_resource("OEBPS/ch1.xhtml#section"));
        assert!(is_readable_resource("OEBPS/ch1.XHTML?v=1"));
        assert!(!is_readable_resource("OEBPS/style.css"));
    }

    #[test]
    fn malformed_encryption_metadata_is_an_error() {
        assert!(encryption_targets_content("<encryption><<<").is_err());
    }
}
