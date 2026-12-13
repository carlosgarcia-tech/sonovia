//! Stable process exit codes.
//!
//! Codes are part of the CLI contract, so they live in one place and are
//! mapped from typed errors instead of being chosen ad hoc.

use crate::progress::ProgressError;
use sonovia_application::{AssemblyError, RenderError};
use sonovia_domain::{DocumentError, TtsError};

/// Success.
pub const OK: u8 = 0;
/// Usage error (unknown flag, missing value, bad argument type).
pub const USAGE: u8 = 2;
/// Invalid configuration or unsupported language.
pub const CONFIG: u8 = 3;
/// The text is empty after normalization.
pub const EMPTY_TEXT: u8 = 4;
/// The engine is unavailable, the network failed or the request timed out.
pub const ENGINE: u8 = 5;
/// The engine failed while producing audio.
pub const SYNTHESIS: u8 = 6;
/// Reading or writing local data failed.
pub const IO: u8 = 7;
/// The book could not be imported, parsed or selected.
pub const DOCUMENT: u8 = 8;
/// The persistent store could not be read or written.
pub const STORE: u8 = 9;
/// Audio assembly failed: invalid fragment or write error.
pub const AUDIO: u8 = 10;
/// The book has not been rendered or has no assembliable chapters.
pub const ASSEMBLY: u8 = 11;

/// Maps a document import error to its documented exit code.
pub fn code_for_document(error: &DocumentError) -> u8 {
    match error {
        DocumentError::Io(_) => IO,
        DocumentError::UnsupportedFormat(_)
        | DocumentError::Encrypted
        | DocumentError::Parse(_)
        | DocumentError::Empty
        | DocumentError::ChapterNotFound { .. } => DOCUMENT,
    }
}

/// Maps a render error to its documented exit code.
pub fn code_for_render(error: &RenderError) -> u8 {
    match error {
        RenderError::EmptyChapter => EMPTY_TEXT,
        RenderError::Tts(error) => code_for(error),
        RenderError::Store(_) => STORE,
        RenderError::Document(error) => code_for_document(error),
        RenderError::ProfileMismatch { .. } => CONFIG,
        RenderError::Worker(_) => SYNTHESIS,
    }
}

/// Maps an assembly error to its documented exit code.
pub fn code_for_assembly(error: &AssemblyError) -> u8 {
    match error {
        AssemblyError::BookNotRendered { .. } | AssemblyError::NoChapters { .. } => ASSEMBLY,
        AssemblyError::Store(_) => STORE,
        AssemblyError::Audio(_) => AUDIO,
        AssemblyError::Io { .. } => IO,
    }
}

/// Maps a progress error to its documented exit code.
pub fn code_for_progress(error: &ProgressError) -> u8 {
    match error {
        ProgressError::BookNotRendered { .. } | ProgressError::ChapterNotFound { .. } => ASSEMBLY,
        ProgressError::Store(_) => STORE,
    }
}

/// Maps a typed error to its documented exit code.
pub fn code_for(error: &TtsError) -> u8 {
    match error {
        TtsError::EmptyText => EMPTY_TEXT,
        TtsError::InvalidConfig { .. } | TtsError::UnsupportedLanguage(_) => CONFIG,
        TtsError::EngineUnavailable(_) | TtsError::Network(_) | TtsError::Timeout(_) => ENGINE,
        TtsError::LocalModelUnavailable { .. } => ENGINE,
        TtsError::Synthesis(_) => SYNTHESIS,
        TtsError::Io(_) => IO,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use sonovia_domain::Language;

    #[test]
    fn matches_the_documented_table() {
        assert_eq!(code_for(&TtsError::EmptyText), 4);
        assert_eq!(
            code_for(&TtsError::InvalidConfig {
                field: "x",
                reason: "y".to_owned()
            }),
            3
        );
        assert_eq!(
            code_for(&TtsError::UnsupportedLanguage(Language::English)),
            3
        );
        assert_eq!(code_for(&TtsError::EngineUnavailable("x".to_owned())), 5);
        assert_eq!(
            code_for(&TtsError::LocalModelUnavailable {
                voice: "es_MX-claude-high".to_owned(),
                reason: "missing model.onnx".to_owned()
            }),
            5
        );
        assert_eq!(code_for(&TtsError::Network("x".to_owned())), 5);
        assert_eq!(code_for(&TtsError::Timeout(Duration::from_secs(1))), 5);
        assert_eq!(code_for(&TtsError::Synthesis("x".to_owned())), 6);
        assert_eq!(code_for(&TtsError::Io(std::io::Error::other("x"))), 7);
    }

    #[test]
    fn matches_the_document_exit_table() {
        assert_eq!(
            code_for_document(&DocumentError::UnsupportedFormat("x".to_owned())),
            8
        );
        assert_eq!(code_for_document(&DocumentError::Encrypted), 8);
        assert_eq!(code_for_document(&DocumentError::Parse("x".to_owned())), 8);
        assert_eq!(code_for_document(&DocumentError::Empty), 8);
        assert_eq!(
            code_for_document(&DocumentError::ChapterNotFound {
                requested: 3,
                available: 1
            }),
            8
        );
        assert_eq!(
            code_for_document(&DocumentError::Io(std::io::Error::other("x"))),
            7
        );
    }

    #[test]
    fn matches_the_render_exit_table() {
        assert_eq!(code_for_render(&RenderError::EmptyChapter), 4);
        assert_eq!(code_for_render(&RenderError::Tts(TtsError::EmptyText)), 4);
        assert_eq!(
            code_for_render(&RenderError::Store(sonovia_domain::StoreError::NotFound {
                entity: "fragment",
                id: 1,
            })),
            9
        );
        assert_eq!(code_for_render(&RenderError::Worker("x".to_owned())), 6);
        assert_eq!(
            code_for_render(&RenderError::ProfileMismatch {
                field: "engine",
                stored: "edge".to_owned(),
                requested: "local".to_owned(),
            }),
            3,
            "changing the engine mid-chapter is a configuration error"
        );
        assert_eq!(
            code_for_render(&RenderError::Document(
                sonovia_domain::DocumentError::UnsupportedFormat("x".to_owned())
            )),
            8
        );
    }

    #[test]
    fn matches_the_assembly_exit_table() {
        use sonovia_domain::AudioError;

        assert_eq!(
            code_for_assembly(&AssemblyError::BookNotRendered {
                path: "book.epub".to_owned()
            }),
            11
        );
        assert_eq!(
            code_for_assembly(&AssemblyError::NoChapters {
                book: "book.epub".to_owned()
            }),
            11
        );
        assert_eq!(
            code_for_assembly(&AssemblyError::Audio(AudioError::NoFragments)),
            10
        );
        assert_eq!(
            code_for_assembly(&AssemblyError::Store(
                sonovia_domain::StoreError::NotFound {
                    entity: "book",
                    id: 1,
                }
            )),
            9
        );
        assert_eq!(
            code_for_assembly(&AssemblyError::Io {
                context: "write",
                reason: "denied".to_owned(),
            }),
            7
        );
    }

    #[test]
    fn matches_the_progress_exit_table() {
        assert_eq!(
            code_for_progress(&ProgressError::BookNotRendered {
                path: "book.epub".to_owned()
            }),
            11
        );
        assert_eq!(
            code_for_progress(&ProgressError::ChapterNotFound {
                book: "book.epub".to_owned(),
                index: 9,
            }),
            11
        );
        assert_eq!(
            code_for_progress(&ProgressError::Store(
                sonovia_domain::StoreError::NotFound {
                    entity: "chapter",
                    id: 1,
                }
            )),
            9
        );
    }
}
