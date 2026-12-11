//! Phonetic respelling so the Spanish voice reads English and slang naturally.

use crate::lexicon::{
    candidates, trailing_elongated_vowel, EN_VOICE_RESPELL, PHONETIC, SH_RE, SH_REPLACEMENT,
    WORD_RE,
};

/// How aggressively to respell English-looking words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RespellMode {
    /// Curated lexicon plus the generic `sh` -> `ch` fallback.
    Full,
    /// Only words present in the curated lexicon.
    LexiconOnly,
    /// Leave the text untouched.
    Off,
}

/// Rewrites English words the way a Spanish speaker would read them.
///
/// The elongation of a vowel is preserved when a collapsed candidate matched:
/// `shii` becomes `chii`, not `chi`.
pub fn to_latin_spanglish(text: &str, mode: RespellMode) -> String {
    if mode == RespellMode::Off {
        return text.to_owned();
    }
    WORD_RE
        .replace_all(text, |captures: &regex::Captures<'_>| {
            let Some(word_match) = captures.get(0) else {
                return String::new();
            };
            let word = word_match.as_str();
            let lower = word.to_lowercase();
            for candidate in candidates(&lower) {
                if let Some(phonetic) = PHONETIC.get(candidate.as_str()) {
                    let phonetic = *phonetic;
                    let tail = trailing_elongated_vowel(&lower);
                    return match tail {
                        Some(vowel) if candidate.as_str() != lower.as_str() => {
                            format!("{phonetic}{vowel}")
                        }
                        _ => phonetic.to_owned(),
                    };
                }
            }
            if mode == RespellMode::Full && SH_RE.is_match(word) {
                return SH_RE.replace_all(word, SH_REPLACEMENT).into_owned();
            }
            word.to_owned()
        })
        .into_owned()
}

/// Minimal adjustments for the English voice.
pub fn to_english_voice_text(text: &str) -> String {
    WORD_RE
        .replace_all(text, |captures: &regex::Captures<'_>| {
            let Some(word_match) = captures.get(0) else {
                return String::new();
            };
            let word = word_match.as_str();
            let lower = word.to_lowercase();
            for candidate in candidates(&lower) {
                if let Some(respell) = EN_VOICE_RESPELL.get(candidate.as_str()) {
                    return (*respell).to_owned();
                }
            }
            word.to_owned()
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respells_slang_for_the_spanish_voice() {
        assert_eq!(
            to_latin_spanglish("bro eso estuvo shi", RespellMode::Full),
            "bro eso estuvo chi"
        );
        assert_eq!(to_latin_spanglish("cool", RespellMode::Full), "cul");
    }

    #[test]
    fn keeps_the_elongation_of_a_vowel() {
        assert_eq!(to_latin_spanglish("shii", RespellMode::Full), "chii");
    }

    #[test]
    fn fixes_sh_outside_the_lexicon_only_in_full_mode() {
        assert_eq!(
            to_latin_spanglish("beshiiito", RespellMode::Full),
            "bechiiito"
        );
        assert_eq!(
            to_latin_spanglish("beshiiito", RespellMode::LexiconOnly),
            "beshiiito"
        );
    }

    #[test]
    fn lexicon_only_still_respells_known_words() {
        assert_eq!(
            to_latin_spanglish("cool y show", RespellMode::LexiconOnly),
            "cul y chou"
        );
    }

    #[test]
    fn off_mode_is_identity() {
        assert_eq!(
            to_latin_spanglish("beshiiito cool", RespellMode::Off),
            "beshiiito cool"
        );
    }

    #[test]
    fn leaves_unknown_words_without_sh_untouched() {
        assert_eq!(
            to_latin_spanglish("hello world", RespellMode::Full),
            "jelou world"
        );
    }

    #[test]
    fn english_voice_respells_only_the_curated_slang() {
        assert_eq!(to_english_voice_text("shi"), "shee");
        assert_eq!(to_english_voice_text("shii"), "shee");
        assert_eq!(to_english_voice_text("hola amigo"), "hola amigo");
    }
}
