//! Minimal, dependency-light XHTML to plain text conversion.
//!
//! The goal is narration text, not a faithful HTML renderer: block elements
//! become paragraphs, inline elements keep their text, scripts and styles are
//! discarded, and `<pre>` keeps its line breaks and indentation.

use quick_xml::escape::unescape;
use quick_xml::events::Event;
use quick_xml::Reader;

use crate::text::{clean_document_text, clean_preformatted, normalize_paragraph};

/// Converts an XHTML document into narration-friendly plain text.
///
/// # Errors
///
/// Returns a human-readable message when the XML is too malformed to read.
pub(crate) fn to_text(xhtml: &str) -> Result<String, String> {
    let mut reader = Reader::from_str(xhtml);
    reader.config_mut().trim_text(false);
    reader.config_mut().allow_unmatched_ends = true;
    reader.config_mut().check_end_names = false;
    reader.config_mut().allow_dangling_amp = true;

    let mut extractor = Extractor::default();
    loop {
        match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(event) => extractor.handle(event),
            Err(error) => return Err(error.to_string()),
        }
    }
    extractor.finish();
    Ok(extractor.into_text())
}

#[derive(Default)]
struct Extractor {
    paragraphs: Vec<String>,
    current: String,
    skip_depth: usize,
    pre_depth: usize,
}

impl Extractor {
    fn handle(&mut self, event: Event<'_>) {
        match event {
            Event::Start(start) => {
                let name = start.local_name();
                let name = name.as_ref();
                if self.skip_depth > 0 {
                    self.skip_depth += 1;
                    return;
                }
                if is_skipped(name) {
                    self.skip_depth = 1;
                    return;
                }
                if is_block(name) {
                    self.flush();
                }
                if is_tag(name, "pre") {
                    self.pre_depth += 1;
                }
            }
            Event::End(end) => {
                let name = end.local_name();
                let name = name.as_ref();
                if self.skip_depth > 0 {
                    self.skip_depth -= 1;
                    return;
                }
                if is_tag(name, "pre") {
                    self.flush();
                    self.pre_depth = self.pre_depth.saturating_sub(1);
                    return;
                }
                if is_block(name) {
                    self.flush();
                }
            }
            Event::Empty(empty) => {
                if self.skip_depth > 0 {
                    return;
                }
                let name = empty.local_name();
                let name = name.as_ref();
                if is_tag(name, "br") || is_tag(name, "hr") || is_block(name) {
                    self.flush();
                }
            }
            Event::Text(text) => {
                if self.skip_depth == 0 {
                    self.current.push_str(&text.xml10_content());
                }
            }
            Event::CData(data) => {
                if self.skip_depth == 0 {
                    self.current.push_str(&data.xml10_content());
                }
            }
            Event::GeneralRef(reference) if self.skip_depth == 0 => {
                self.current
                    .push_str(&resolve_reference(&reference.xml10_content()));
            }
            _ => {}
        }
    }

    fn flush(&mut self) {
        let text = if self.pre_depth > 0 {
            clean_preformatted(&self.current)
        } else {
            normalize_paragraph(&self.current)
        };
        if !text.is_empty() {
            self.paragraphs.push(text);
        }
        self.current.clear();
    }

    fn finish(&mut self) {
        self.flush();
    }

    fn into_text(self) -> String {
        clean_document_text(&self.paragraphs.join("\n\n"))
    }
}

fn resolve_reference(name: &str) -> String {
    let raw = format!("&{name};");
    match unescape(&raw) {
        Ok(value) => value.into_owned(),
        Err(_) => {
            if name.eq_ignore_ascii_case("nbsp") {
                "\u{a0}".to_owned()
            } else {
                raw
            }
        }
    }
}

fn is_tag(name: &str, expected: &str) -> bool {
    name.eq_ignore_ascii_case(expected)
}

fn is_skipped(name: &str) -> bool {
    ["head", "script", "style", "svg", "math", "template"]
        .iter()
        .any(|tag| is_tag(name, tag))
}

fn is_block(name: &str) -> bool {
    const BLOCKS: &[&str] = &[
        "address",
        "article",
        "aside",
        "blockquote",
        "body",
        "caption",
        "dd",
        "div",
        "dl",
        "dt",
        "fieldset",
        "figcaption",
        "figure",
        "footer",
        "form",
        "header",
        "hr",
        "html",
        "li",
        "main",
        "nav",
        "ol",
        "p",
        "pre",
        "section",
        "table",
        "tbody",
        "td",
        "tfoot",
        "th",
        "thead",
        "tr",
        "ul",
    ];
    if BLOCKS.iter().any(|tag| is_tag(name, tag)) {
        return true;
    }
    let bytes = name.as_bytes();
    bytes.len() == 2 && bytes[0].eq_ignore_ascii_case(&b'h') && (b'1'..=b'6').contains(&bytes[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn convert(xhtml: &str) -> String {
        to_text(xhtml).expect("valid fixture")
    }

    #[test]
    fn extracts_headings_and_paragraphs() {
        let text = convert(
            r#"<html><head><title>Ignorado</title></head><body>
            <h1>Título</h1><p>Hola <em>mundo</em> &amp; adiós.</p>
            </body></html>"#,
        );
        assert_eq!(text, "Título\n\nHola mundo & adiós.");
    }

    #[test]
    fn skips_scripts_styles_and_head() {
        let text = convert(
            r#"<html><head><style>body{color:red}</style></head><body>
            <script>alert('no')</script><p>Visible</p>
            </body></html>"#,
        );
        assert_eq!(text, "Visible");
    }

    #[test]
    fn separates_lines_and_nested_blocks() {
        let text = convert("<div>Uno<br/>Dos<p>Tres</p>Cuatro</div>");
        assert_eq!(text, "Uno\n\nDos\n\nTres\n\nCuatro");
    }

    #[test]
    fn keeps_inline_spacing() {
        let text = convert("<p>Hola <strong>mundo</strong>, ¿qué tal?</p>");
        assert_eq!(text, "Hola mundo, ¿qué tal?");
    }

    #[test]
    fn decodes_entities_and_cdata() {
        let text = convert("<p>A&nbsp;B &lt; C</p><p><![CDATA[Uno & dos]]></p>");
        assert_eq!(text, "A B < C\n\nUno & dos");
    }

    #[test]
    fn preserves_preformatted_indentation() {
        let text = convert("<p>Antes</p><pre>    if x {\n        y();\n    }</pre><p>Después</p>");
        assert_eq!(text, "Antes\n\n    if x {\n        y();\n    }\n\nDespués");
    }

    #[test]
    fn tolerates_unmatched_and_self_closing_tags() {
        let text = convert("<body><p>Uno<br><p>Dos</body>");
        assert_eq!(text, "Uno\n\nDos");
    }

    #[test]
    fn unknown_entities_are_kept_verbatim() {
        let text = convert("<p>A &desconocido; B</p>");
        assert_eq!(text, "A &desconocido; B");
    }

    #[test]
    fn empty_documents_produce_no_text() {
        assert_eq!(convert("<html><body></body></html>"), "");
    }
}
