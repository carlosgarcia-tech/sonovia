//! Whitespace cleanup for extracted book text.
//!
//! These helpers preserve paragraph structure but never rewrite words. They do
//! not dehyphenate, translate or normalize language-specific glyphs; that is
//! the responsibility of `sonovia-text` when the user synthesizes the chapter.

/// Collapses whitespace inside one paragraph into single spaces.
pub(crate) fn normalize_paragraph(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Cleans a whole extracted chapter: normalizes line endings, trims trailing
/// spaces, removes leading/trailing blank lines and caps blank runs at one.
pub(crate) fn clean_document_text(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut cleaned = String::new();
    let mut previous_blank = false;

    for line in normalized.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            if previous_blank {
                continue;
            }
            previous_blank = true;
        } else {
            previous_blank = false;
        }

        if !cleaned.is_empty() {
            cleaned.push('\n');
        }
        cleaned.push_str(line);
    }

    cleaned.trim_end().to_owned()
}

/// Cleans preformatted content (code blocks) without collapsing indentation.
pub(crate) fn clean_preformatted(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.lines().map(str::trim_end).collect();
    let start = lines
        .iter()
        .position(|line| !line.is_empty())
        .unwrap_or(lines.len());
    let end = lines
        .iter()
        .rposition(|line| !line.is_empty())
        .map_or(start, |index| index + 1);
    lines[start..end].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapses_inline_whitespace() {
        assert_eq!(normalize_paragraph("  Hola \n\t mundo  "), "Hola mundo");
    }

    #[test]
    fn normalizes_line_endings_and_trailing_spaces() {
        assert_eq!(clean_document_text("Uno  \r\nDos\rTres"), "Uno\nDos\nTres");
    }

    #[test]
    fn caps_blank_runs_at_one() {
        assert_eq!(clean_document_text("Uno\n\n\n\nDos"), "Uno\n\nDos");
        assert_eq!(clean_document_text("\n\nUno\n\nDos\n\n"), "Uno\n\nDos");
    }

    #[test]
    fn keeps_paragraph_breaks() {
        assert_eq!(clean_document_text("Uno\nDos\n\nTres"), "Uno\nDos\n\nTres");
    }

    #[test]
    fn preformatted_keeps_indentation_and_inner_blank_lines() {
        assert_eq!(
            clean_preformatted("\n    fn main() {\n\n        ok();\n    }\n\n"),
            "    fn main() {\n\n        ok();\n    }"
        );
    }
}
