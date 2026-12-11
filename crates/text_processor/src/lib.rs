//! Text processing for book narration.
//!
//! The pipeline is intentionally separate from the WhatsApp-oriented rules used
//! by OrbitBot: books keep their punctuation, references and repeated letters,
//! and chat abbreviations are not expanded. Every rule is pure and unit-tested.

mod language;
mod lexicon;
mod normalizer;
mod respell;
mod segmenter;

pub use language::{
    detect_language, detect_language_with_threshold, english_ratio, LanguageDetection,
};
pub use normalizer::{normalizer_for, BookTextNormalizer, TechnicalTextNormalizer, TextNormalizer};
pub use respell::{to_english_voice_text, to_latin_spanglish, RespellMode};
pub use segmenter::{TextSegment, TextSegmenter, DEFAULT_MAX_SEGMENT_CHARS};
