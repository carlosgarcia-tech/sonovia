//! Sentence-aware segmentation used to break long books into processable
//! fragments. It prefers sentence endings, then clauses, then whitespace, and
//! only cuts a word when it is longer than the cap.

use std::sync::LazyLock;

use regex::Regex;
use sonovia_domain::{TtsError, TtsResult};

/// Characters per fragment used by the synthesis pipeline.
pub const DEFAULT_MAX_SEGMENT_CHARS: usize = 1200;

/// One fragment ready to be synthesized independently.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSegment {
    /// Zero-based position of this fragment in the original text.
    pub index: usize,
    /// Fragment text, trimmed and non-empty.
    pub text: String,
}

/// Splits text into fragments of at most `max_chars` characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSegmenter {
    max_chars: usize,
}

impl TextSegmenter {
    /// Creates a segmenter.
    ///
    /// # Errors
    ///
    /// Returns [`TtsError::InvalidConfig`] when `max_chars` is zero.
    pub fn new(max_chars: usize) -> TtsResult<Self> {
        if max_chars == 0 {
            return Err(TtsError::InvalidConfig {
                field: "max_segment_chars",
                reason: "must be greater than zero".to_owned(),
            });
        }
        Ok(Self { max_chars })
    }

    /// Maximum number of characters per fragment.
    pub const fn max_chars(&self) -> usize {
        self.max_chars
    }

    /// Splits `text` into non-empty fragments.
    ///
    /// The result preserves every non-whitespace character: joining the
    /// fragments with a single space reproduces the normalized input for
    /// ordinary prose. Empty input yields an empty vector.
    pub fn split(&self, text: &str) -> Vec<TextSegment> {
        let mut segments = Vec::new();
        let mut rest = text.trim();
        let mut index = 0;

        while rest.chars().count() > self.max_chars {
            let cut = self.find_cut(rest);
            let chunk = rest[..cut].trim();
            if !chunk.is_empty() {
                segments.push(TextSegment {
                    index,
                    text: chunk.to_owned(),
                });
                index += 1;
            }
            rest = rest[cut..].trim_start();
        }

        if !rest.is_empty() {
            segments.push(TextSegment {
                index,
                text: rest.to_owned(),
            });
        }
        segments
    }

    fn find_cut(&self, rest: &str) -> usize {
        let window_end = byte_index_after_chars(rest, self.max_chars + 1);
        let window = &rest[..window_end];

        for (boundary, require_following_space) in [
            (&*SENTENCE_BOUNDARY, true),
            (&*CLAUSE_BOUNDARY, true),
            (&*WHITESPACE_BOUNDARY, false),
        ] {
            let mut cut = 0;
            for matched in boundary.find_iter(window) {
                let start = matched.start();
                let end = matched.end();
                if require_following_space && !followed_by_whitespace_or_end(window, end) {
                    continue;
                }
                if rest[..end].chars().count() <= self.max_chars {
                    cut = cut.max(end);
                } else if start > 0 && rest[..start].chars().count() <= self.max_chars {
                    cut = cut.max(start);
                }
            }
            if cut > 0 {
                return cut;
            }
        }

        byte_index_after_chars(rest, self.max_chars)
    }
}

fn byte_index_after_chars(text: &str, chars: usize) -> usize {
    text.char_indices()
        .nth(chars)
        .map_or(text.len(), |(index, _)| index)
}

fn followed_by_whitespace_or_end(text: &str, end: usize) -> bool {
    text[end..].chars().next().is_none_or(char::is_whitespace)
}

static SENTENCE_BOUNDARY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"[.!?…]+["'»”’)\]]*"#).expect("sentence boundary regex is valid")
});
static CLAUSE_BOUNDARY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[,;:]").expect("clause boundary regex is valid"));
static WHITESPACE_BOUNDARY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s+").expect("whitespace boundary regex is valid"));

#[cfg(test)]
mod tests {
    use super::*;

    fn split(text: &str, max_chars: usize) -> Vec<String> {
        TextSegmenter::new(max_chars)
            .expect("positive segment size")
            .split(text)
            .into_iter()
            .map(|segment| segment.text)
            .collect()
    }

    #[test]
    fn returns_short_text_as_one_segment() {
        assert_eq!(split("Hola mundo", 100), ["Hola mundo"]);
    }

    #[test]
    fn returns_empty_for_whitespace_only() {
        assert!(split("   ", 10).is_empty());
    }

    #[test]
    fn splits_at_sentence_boundaries() {
        assert_eq!(
            split("Uno. Dos. Tres. Cuatro.", 10),
            ["Uno. Dos.", "Tres.", "Cuatro."]
        );
    }

    #[test]
    fn falls_back_to_clause_boundaries() {
        assert_eq!(split("uno, dos, tres", 9), ["uno, dos,", "tres"]);
    }

    #[test]
    fn falls_back_to_whitespace() {
        assert_eq!(
            split("uno dos tres cuatro", 9),
            ["uno dos", "tres", "cuatro"]
        );
    }

    #[test]
    fn cuts_words_longer_than_the_cap() {
        assert_eq!(
            split(&"x".repeat(25), 10),
            ["x".repeat(10), "x".repeat(10), "x".repeat(5)]
        );
    }

    #[test]
    fn never_exceeds_the_cap_and_preserves_words() {
        let text = "Orbit convierte texto en voz. "
            .repeat(100)
            .trim()
            .to_owned();
        let segments = split(&text, DEFAULT_MAX_SEGMENT_CHARS);

        assert!(segments.len() > 1);
        for segment in &segments {
            assert!(segment.chars().count() <= DEFAULT_MAX_SEGMENT_CHARS);
        }
        assert_eq!(segments.join(" "), text);
    }

    #[test]
    fn counts_characters_not_bytes() {
        let segments = split("áéíóú ñandú", 3);
        assert_eq!(segments, ["áéí", "óú", "ñan", "dú"]);
        for segment in &segments {
            assert!(segment.chars().count() <= 3);
        }
    }

    #[test]
    fn assigns_sequential_indices() {
        let segments = TextSegmenter::new(5)
            .expect("positive segment size")
            .split("uno. dos. tres.");
        assert_eq!(
            segments
                .iter()
                .map(|segment| segment.index)
                .collect::<Vec<_>>(),
            [0, 1, 2]
        );
    }

    #[test]
    fn rejects_zero_characters() {
        assert!(matches!(
            TextSegmenter::new(0),
            Err(TtsError::InvalidConfig {
                field: "max_segment_chars",
                ..
            })
        ));
    }
}
