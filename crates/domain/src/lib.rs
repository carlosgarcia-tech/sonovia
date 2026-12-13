//! Pure domain contracts for Sonovia's text-to-speech pipeline.
//!
//! This crate deliberately has no network, filesystem or process dependencies.
//! Concrete engines (Edge TTS today, local engines later) implement
//! [`TtsEngine`] outside this crate, so the rest of the application only knows
//! the contract.
//!
//! ```
//! use sonovia_domain::{AudioFormat, TtsOptions, VoiceId};
//!
//! let voice = VoiceId::new("es-MX-DaliaNeural")?;
//! let options = TtsOptions::new(voice);
//! assert_eq!(options.format, AudioFormat::Mp3Balanced);
//! # Ok::<(), sonovia_domain::TtsError>(())
//! ```

mod assembly;
mod audio;
mod document;
mod document_error;
mod engine;
mod error;
mod language;
mod library;
mod playback;
mod render;
mod settings;
mod store;
mod store_error;
mod text;

pub use assembly::{AssembledAudio, AudioAssembler, AudioError, AudioFragment, AudioResult};
pub use audio::{AudioFormat, AudioOutput, BoundaryEvent, BoundaryKind};
pub use document::{
    ChapterContent, ChapterSummary, DocumentFormat, DocumentMetadata, DocumentOutline,
};
pub use document_error::{DocumentError, DocumentResult};
pub use engine::{EngineChoice, TtsEngine, TtsOptions, VoiceId};
pub use error::{TtsError, TtsResult};
pub use language::Language;
pub use library::{ChapterMeta, LibraryStore};
pub use playback::{PlaybackPosition, PlaybackStore};
pub use render::{RenderProfile, RenderStamp};
pub use settings::SettingsStore;
pub use store::{
    AudiobookStore, BookId, BookRecord, ChapterId, ChapterRecord, FragmentId, FragmentRecord,
    FragmentState,
};
pub use store_error::{StoreError, StoreResult};
pub use text::TextProfile;
