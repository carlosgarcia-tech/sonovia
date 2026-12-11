//! Application use case: turn raw book text into audio plus metadata.
//!
//! This crate orchestrates the pure text pipeline and an injected
//! [`sonovia_domain::TtsEngine`]. It does not know about Edge, files or the CLI,
//! so the same use case will serve the future audiobook scheduler.

mod assembly;
mod config;
mod documents;
mod metadata;
mod render;
mod synthesizer;

pub use assembly::{
    assemble_book, manifest_path, AssemblyError, AssemblyJob, AssemblyManifest, ManifestBook,
    ManifestChapter, SkippedChapter, DEFAULT_TOLERANCE_MS, MANIFEST_FILE, MANIFEST_SCHEMA_VERSION,
};
pub use config::{LanguageChoice, SynthesisConfig};
pub use documents::{extract_document_chapter, inspect_document};
pub use metadata::{BoundaryMetadata, SynthesisMetadata, METADATA_SCHEMA_VERSION};
pub use render::{render_chapter, RenderConfig, RenderError, RenderReport};
pub use synthesizer::{SpeechSynthesizer, SynthesisReport};
