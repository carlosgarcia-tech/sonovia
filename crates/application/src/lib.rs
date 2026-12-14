//! Application use case: turn raw book text into audio plus metadata.
//!
//! This crate orchestrates the pure text pipeline and an injected
//! [`sonovia_domain::TtsEngine`]. It does not know about Edge, HTTP or the UI,
//! so the CLI and the desktop player share the same cases.

mod assembly;
mod config;
mod documents;
mod metadata;
pub mod paths;
mod pending;
mod player;
mod render;
mod render_document;
mod synthesizer;

pub use assembly::{
    assemble_book, manifest_path, AssemblyError, AssemblyJob, AssemblyManifest, ManifestBook,
    ManifestChapter, SkippedChapter, DEFAULT_TOLERANCE_MS, MANIFEST_FILE, MANIFEST_SCHEMA_VERSION,
};
pub use config::{LanguageChoice, SynthesisConfig};
pub use documents::{extract_document_chapter, inspect_document};
pub use metadata::{BoundaryMetadata, SynthesisMetadata, METADATA_SCHEMA_VERSION};
pub use pending::add_pending_chapters;
pub use player::{
    book_output_dir, book_view, clear_position, library_view, read_manifest, save_position,
    track_path, BookView, ChapterProfile, ChapterState, ChapterTrack, ChapterView, PlayerError,
    PlayerResult,
};
pub use render::{
    render_chapter, render_chapter_mode, RenderConfig, RenderError, RenderMode, RenderReport,
};
pub use render_document::{render_document_chapter, DocumentRenderJob, DocumentRenderReport};
pub use synthesizer::{SpeechSynthesizer, SynthesisReport};
