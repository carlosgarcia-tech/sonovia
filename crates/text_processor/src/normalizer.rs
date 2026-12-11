use std::sync::LazyLock;

use regex::Regex;
use sonovia_domain::TextProfile;
use unicode_normalization::UnicodeNormalization;

/// Text cleanup contract used by the synthesis use case.
pub trait TextNormalizer: Send + Sync {
    /// Profile this normalizer implements.
    fn profile(&self) -> TextProfile;

    /// Returns normalized text ready for language detection and narration.
    fn normalize(&self, raw: &str) -> String;
}

/// Returns the normalizer for a profile.
pub fn normalizer_for(profile: TextProfile) -> Box<dyn TextNormalizer> {
    match profile {
        TextProfile::Book => Box::new(BookTextNormalizer),
        TextProfile::Technical => Box::new(TechnicalTextNormalizer),
    }
}

/// General-book normalization: keeps prose, punctuation, references and
/// repeated letters, and removes characters a voice should not read.
#[derive(Debug, Default, Clone, Copy)]
pub struct BookTextNormalizer;

impl TextNormalizer for BookTextNormalizer {
    fn profile(&self) -> TextProfile {
        TextProfile::Book
    }

    fn normalize(&self, raw: &str) -> String {
        normalize_common(raw)
    }
}

/// Technical-book normalization: strips Markdown decoration while preserving
/// code and identifiers, then applies the common cleanup.
#[derive(Debug, Default, Clone, Copy)]
pub struct TechnicalTextNormalizer;

impl TextNormalizer for TechnicalTextNormalizer {
    fn profile(&self) -> TextProfile {
        TextProfile::Technical
    }

    fn normalize(&self, raw: &str) -> String {
        normalize_common(&strip_markdown(raw))
    }
}

/// Shared cleanup. It never expands chat abbreviations or shortens repeated
/// letters: those are WhatsApp rules, not book rules.
fn normalize_common(raw: &str) -> String {
    let text: String = raw.nfc().collect();
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = CURLY_APOSTROPHE.replace_all(&text, "'");
    let text = CURLY_QUOTE.replace_all(&text, "\"");
    let text = EMOJI.replace_all(&text, "");
    let text = CONTROL.replace_all(&text, "");
    let text = text.replace('\t', " ");
    let text = HORIZONTAL_WHITESPACE.replace_all(&text, " ");
    let text = SPACES_AROUND_NEWLINE.replace_all(&text, "\n");
    let text = MANY_NEWLINES.replace_all(&text, "\n\n");
    text.trim().to_owned()
}

fn strip_markdown(raw: &str) -> String {
    let text = CODE_FENCE.replace_all(raw, "");
    let text = HEADING.replace_all(&text, "");
    let text = BOLD.replace_all(&text, "$1");
    let text = ITALIC.replace_all(&text, "$1");
    BACKTICK.replace_all(&text, "").into_owned()
}

static CURLY_APOSTROPHE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[\u{2018}\u{2019}\u{201A}\u{201B}]").expect("curly apostrophe regex is valid")
});
static CURLY_QUOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[\u{201C}\u{201D}\u{201E}\u{201F}]").expect("curly quote regex is valid")
});
static EMOJI: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[\p{Extended_Pictographic}\u{FE0F}\u{200D}]").expect("emoji regex is valid")
});
static CONTROL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[\u{0000}-\u{0008}\u{000B}\u{000C}\u{000E}-\u{001F}\u{007F}]")
        .expect("control character regex is valid")
});
static HORIZONTAL_WHITESPACE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[ \t\f\v\u{00A0}]+").expect("horizontal whitespace regex is valid")
});
static SPACES_AROUND_NEWLINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r" *\n *").expect("newline whitespace regex is valid"));
static MANY_NEWLINES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\n{3,}").expect("newline collapse regex is valid"));

static CODE_FENCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^```[^\n]*$").expect("code fence regex is valid"));
static HEADING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^#{1,6}\s+").expect("heading regex is valid"));
static BOLD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\*\*([^*\n]+?)\*\*").expect("bold markdown regex is valid"));
static ITALIC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\*([^*\n]+?)\*").expect("italic markdown regex is valid"));
static BACKTICK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("`+").expect("inline code regex is valid"));

#[cfg(test)]
mod tests {
    use super::*;

    fn book(raw: &str) -> String {
        BookTextNormalizer.normalize(raw)
    }

    fn technical(raw: &str) -> String {
        TechnicalTextNormalizer.normalize(raw)
    }

    #[test]
    fn collapses_whitespace_and_trims() {
        assert_eq!(book("  Hola   mundo  "), "Hola mundo");
        assert_eq!(book("uno\n\n\n\ndos"), "uno\n\ndos");
    }

    #[test]
    fn keeps_references_and_removes_emojis() {
        assert_eq!(
            book("mira https://example.com/a esto 😀👨‍👩‍👧"),
            "mira https://example.com/a esto"
        );
    }

    #[test]
    fn does_not_apply_whatsapp_rules() {
        assert_eq!(book("jajajajajaja"), "jajajajajaja");
        assert_eq!(book("holaaaaa"), "holaaaaa");
        assert_eq!(book("xq tmb bn"), "xq tmb bn");
    }

    #[test]
    fn normalizes_curly_apostrophes_and_keeps_spanish_punctuation() {
        assert_eq!(book("¿Don’t sabes?"), "¿Don't sabes?");
        assert_eq!(book("“Hola”"), "\"Hola\"");
    }

    #[test]
    fn returns_empty_for_nothing_readable() {
        assert_eq!(book("   "), "");
        assert_eq!(book("😀👨‍👩‍👧"), "");
    }

    #[test]
    fn technical_strips_markdown_but_keeps_code_and_identifiers() {
        assert_eq!(
            technical("# Título\n\nUsa `cargo test` y **esto**"),
            "Título\n\nUsa cargo test y esto"
        );
        assert_eq!(technical("snake_case y **bold**"), "snake_case y bold");
        assert_eq!(
            technical("fn main() -> Result<(), Error>"),
            "fn main() -> Result<(), Error>"
        );
    }

    #[test]
    fn technical_removes_fence_lines_but_keeps_code() {
        assert_eq!(technical("```rust\nlet x = 1;\n```"), "let x = 1;");
    }

    #[test]
    fn factory_returns_the_requested_profile() {
        assert_eq!(
            normalizer_for(TextProfile::Book).profile(),
            TextProfile::Book
        );
        assert_eq!(
            normalizer_for(TextProfile::Technical).profile(),
            TextProfile::Technical
        );
    }

    #[test]
    fn factory_normalizers_are_total_for_any_text() {
        assert_eq!(
            normalizer_for(TextProfile::Book).normalize("  hola  "),
            "hola"
        );
    }
}
