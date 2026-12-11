//! Dictionaries and patterns shared by language detection and phonetic
//! respelling. They are data, not logic, so they live in one place.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

/// Spanish voice substitution for the /ʃ/ sound it cannot pronounce.
pub const SH_REPLACEMENT: &str = "ch";

/// Words, including apostrophes, used by language detection and respelling.
pub static WORD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\p{L}']+").expect("WORD_RE is a valid invariant"));

/// Patterns that are rare in Spanish and therefore signal English.
pub static ENGLISH_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:sh|th|ck|ough|ght|wh)|(?:ing|'s|n't|'m|'re|'ll|'ve|'d)$")
        .expect("ENGLISH_PATTERN is a valid invariant")
});

/// Spanish endings that must not be classified as English.
pub static SPANISH_SUFFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:it[oa]s?|ot[ea]s?|ón|ones|os[oa]s?|ando|iendo|mente)$")
        .expect("SPANISH_SUFFIX is a valid invariant")
});

/// Collapses consecutive repeated characters: `shii` -> `shi`,
/// `beshiiito` -> `beshito`.
pub(crate) fn collapse_repeated(value: &str) -> String {
    let mut result = String::with_capacity(value.len());
    let mut previous = None;
    for character in value.chars() {
        if Some(character) != previous {
            result.push(character);
            previous = Some(character);
        }
    }
    result
}

/// Returns the trailing vowel when it is repeated at least twice: `shii` ->
/// `Some('i')`. Used to preserve elongation after phonetic respelling.
pub(crate) fn trailing_elongated_vowel(value: &str) -> Option<char> {
    let mut characters = value.chars().rev();
    let last = characters.next()?;
    if !"aeiouy".contains(last) {
        return None;
    }
    if characters.next() == Some(last) {
        Some(last)
    } else {
        None
    }
}

/// Case-insensitive `sh` used only for words outside the phonetic lexicon.
pub static SH_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)sh").expect("SH_RE is a valid invariant"));

/// Lookup candidates for a lowercased word: the word itself plus its
/// repeated-character collapse (`shii` -> `[shii, shi]`).
pub(crate) fn candidates(key: &str) -> Vec<String> {
    let collapsed = collapse_repeated(key);
    if collapsed == key {
        vec![key.to_owned()]
    } else {
        vec![key.to_owned(), collapsed]
    }
}

/// English slang and brand names mapped to how a Spanish voice should read
/// them. Keys also count as English during detection.
pub static PHONETIC: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    HashMap::from([
        // Slang and social media.
        ("shi", "chi"),
        ("shit", "chit"),
        ("shut", "chat"),
        ("bro", "bro"),
        ("bruh", "bro"),
        ("cringe", "crinch"),
        ("vibe", "vaib"),
        ("vibes", "vaibs"),
        ("crush", "crash"),
        ("chill", "chil"),
        ("ghost", "gost"),
        ("ghosting", "gosting"),
        ("hype", "jaip"),
        ("mood", "mud"),
        ("fake", "feik"),
        ("dude", "diud"),
        ("girl", "guerl"),
        ("baby", "beibi"),
        ("wow", "guau"),
        ("omg", "o em yi"),
        ("lol", "lol"),
        ("nice", "nais"),
        ("cool", "cul"),
        ("crazy", "creisi"),
        ("savage", "sávach"),
        ("slay", "slei"),
        ("queen", "cuin"),
        ("goat", "got"),
        ("noob", "nub"),
        ("clutch", "clach"),
        ("rage", "reich"),
        ("cap", "cap"),
        // Gaming and streaming.
        ("game", "gueim"),
        ("gamer", "gueimer"),
        ("gaming", "gueimin"),
        ("stream", "strim"),
        ("streamer", "strimer"),
        ("live", "laiv"),
        ("follow", "fólou"),
        ("like", "laik"),
        ("share", "cher"),
        ("subscribe", "sabscraib"),
        ("loot", "lut"),
        ("squad", "scuad"),
        ("team", "tim"),
        ("headshot", "jedchot"),
        ("ranked", "ranct"),
        ("win", "uin"),
        ("lose", "lus"),
        ("gg", "yi yi"),
        // Apps and brands.
        ("whatsapp", "guatsap"),
        ("wifi", "guaifai"),
        ("iphone", "aifon"),
        ("youtube", "yutub"),
        // Everyday English.
        ("ok", "okei"),
        ("okay", "okei"),
        ("yeah", "ye"),
        ("hello", "jelou"),
        ("hey", "jei"),
        ("hi", "jai"),
        ("bye", "bai"),
        ("please", "plis"),
        ("sorry", "sori"),
        ("thanks", "tenks"),
        ("thank", "tenk"),
        ("you", "yu"),
        ("love", "lov"),
        ("hate", "jeit"),
        ("friend", "frend"),
        ("friends", "frends"),
        ("party", "parti"),
        ("good", "gud"),
        ("shopping", "chopin"),
        ("shop", "chop"),
        ("show", "chou"),
        ("shirt", "cherd"),
    ])
});

/// English words without a special respelling. They still count for detection.
pub static ENGLISH_WORDS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    HashSet::from([
        "the", "and", "but", "with", "for", "this", "that", "what", "why", "how", "who", "when",
        "where", "your", "yours", "my", "we", "they", "she", "are", "was", "were", "be", "have",
        "has", "does", "did", "can", "could", "would", "should", "will", "just", "not", "yes",
        "best", "worst", "time", "today", "tomorrow", "night", "morning", "work", "home", "life",
        "people", "right", "wrong", "think", "know", "want", "need", "feel", "look", "make",
        "take", "give", "going", "back", "out", "over", "now", "never", "always", "really", "very",
        "much", "more", "less", "all", "only", "still", "again", "bad", "random", "flex", "fire",
        "lit", "boss", "skin", "chat", "link", "lag", "ping", "rank", "level", "team", "nah", "yo",
        "gonna", "wanna", "gotta", "don't", "i'm", "it's", "let's", "can't", "won't", "that's",
        "what's", "you're", "they're", "we're", "i'll", "i've",
    ])
});

/// Words that exist in Spanish and English. They do not vote when deciding the
/// dominant language.
pub static AMBIGUOUS_WORDS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    HashSet::from([
        "me", "he", "no", "a", "in", "is", "come", "pan", "red", "sin", "on", "so", "to", "i",
        "it", "an", "as", "at", "do", "go", "or", "pie", "fin", "mar", "son", "one", "real", "sus",
        "once", "pro",
    ])
});

/// Words that are always Spanish and win over the other rules.
pub static SPANISH_WORDS: LazyLock<HashSet<&'static str>> =
    LazyLock::new(|| HashSet::from(["tu", "mi", "si", "se", "el", "la", "de", "que", "y"]));

/// Minimal respelling for the English voice.
pub static EN_VOICE_RESPELL: LazyLock<HashMap<&'static str, &'static str>> =
    LazyLock::new(|| HashMap::from([("shi", "shee")]));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionaries_are_internally_consistent() {
        assert_eq!(PHONETIC.get("shi"), Some(&"chi"));
        assert!(ENGLISH_WORDS.contains("the"));
        assert!(AMBIGUOUS_WORDS.contains("no"));
        assert!(SPANISH_WORDS.contains("que"));
        assert_eq!(EN_VOICE_RESPELL.get("shi"), Some(&"shee"));
    }

    #[test]
    fn collapse_repeated_keeps_one_character() {
        assert_eq!(collapse_repeated("shii"), "shi");
        assert_eq!(collapse_repeated("beshiiito"), "beshito");
        assert_eq!(collapse_repeated("hola"), "hola");
    }

    #[test]
    fn detects_trailing_elongated_vowels() {
        assert_eq!(trailing_elongated_vowel("shii"), Some('i'));
        assert_eq!(trailing_elongated_vowel("shiii"), Some('i'));
        assert_eq!(trailing_elongated_vowel("shi"), None);
        assert_eq!(trailing_elongated_vowel("shiiito"), None);
    }
}
