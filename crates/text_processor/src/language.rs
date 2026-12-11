//! Heuristic language detection tuned for Spanish narration.

use sonovia_domain::Language;

use crate::lexicon::{
    candidates, AMBIGUOUS_WORDS, ENGLISH_PATTERN, ENGLISH_WORDS, PHONETIC, SPANISH_SUFFIX,
    SPANISH_WORDS, WORD_RE,
};

/// Ratio threshold used when the caller does not provide one.
pub const DEFAULT_ENGLISH_THRESHOLD: f64 = 0.5;

/// Result of language detection for one text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LanguageDetection {
    /// Dominant language.
    pub language: Language,
    /// Fraction of non-ambiguous words classified as English, in `0.0..=1.0`.
    pub english_ratio: f64,
}

/// Detects the dominant language with the default threshold.
pub fn detect_language(text: &str) -> LanguageDetection {
    detect_language_with_threshold(text, DEFAULT_ENGLISH_THRESHOLD)
}

/// Detects the dominant language using a configurable threshold.
///
/// A ratio strictly greater than `english_threshold` selects English; otherwise
/// the text is considered Spanish. Ambiguous words do not vote.
pub fn detect_language_with_threshold(text: &str, english_threshold: f64) -> LanguageDetection {
    let ratio = english_ratio(text);
    let language = if ratio > english_threshold {
        Language::English
    } else {
        Language::Spanish
    };
    LanguageDetection {
        language,
        english_ratio: ratio,
    }
}

/// Fraction of non-ambiguous words that look English.
pub fn english_ratio(text: &str) -> f64 {
    let mut english = 0usize;
    let mut total = 0usize;
    for word in WORD_RE.find_iter(text) {
        match classify(word.as_str()) {
            WordKind::Ambiguous => continue,
            WordKind::English => {
                total += 1;
                english += 1;
            }
            WordKind::Spanish => total += 1,
        }
    }
    if total == 0 {
        0.0
    } else {
        english as f64 / total as f64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WordKind {
    Spanish,
    English,
    Ambiguous,
}

fn classify(word: &str) -> WordKind {
    let key = word.to_lowercase();
    let key = key.trim_matches('\'');
    if SPANISH_WORDS.contains(key) || key.chars().any(|character| "áéíóúñü".contains(character))
    {
        return WordKind::Spanish;
    }
    if AMBIGUOUS_WORDS.contains(key) {
        return WordKind::Ambiguous;
    }
    for candidate in candidates(key) {
        if PHONETIC.contains_key(candidate.as_str()) || ENGLISH_WORDS.contains(candidate.as_str()) {
            return WordKind::English;
        }
    }
    let long_enough = key.chars().count() >= 3;
    if long_enough && !SPANISH_SUFFIX.is_match(key) && ENGLISH_PATTERN.is_match(key) {
        return WordKind::English;
    }
    WordKind::Spanish
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanish_text_scores_zero() {
        assert_eq!(english_ratio("Hola, ¿cómo estás?"), 0.0);
    }

    #[test]
    fn english_text_scores_one() {
        assert!((english_ratio("Hello, how are you today?") - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn mixed_sentence_counts_only_english_words() {
        assert!((english_ratio("Hola bro, ¿cómo estás?") - 0.25).abs() < f64::EPSILON);
    }

    #[test]
    fn ambiguous_words_do_not_vote() {
        assert_eq!(english_ratio("me he no a in is"), 0.0);
    }

    #[test]
    fn spanish_diminutives_with_sh_are_not_english() {
        assert_eq!(english_ratio("beshito"), 0.0);
    }

    #[test]
    fn empty_text_scores_zero() {
        assert_eq!(english_ratio(""), 0.0);
    }

    #[test]
    fn chooses_english_above_the_threshold() {
        let detection = detect_language("Hello, how are you today?");
        assert_eq!(detection.language, Language::English);
        assert!(detection.english_ratio > 0.5);
    }

    #[test]
    fn chooses_spanish_at_or_below_the_threshold() {
        let detection = detect_language("Hola, ¿cómo estás?");
        assert_eq!(detection.language, Language::Spanish);
        assert_eq!(detection.english_ratio, 0.0);
    }

    #[test]
    fn threshold_is_configurable() {
        let text = "Hola bro";
        let strict = detect_language_with_threshold(text, 0.5);
        let loose = detect_language_with_threshold(text, 0.4);
        assert_eq!(strict.language, Language::Spanish);
        assert_eq!(loose.language, Language::English);
    }
}
