//! Concrete TTS engines for Sonovia.
//!
//! [`EdgeTtsEngine`] is the first adapter: it talks to the public Edge TTS
//! endpoint through `edge-tts-rust` and maps every failure to a typed
//! [`sonovia_domain::TtsError`]. [`RetryingEngine`] decorates any engine with
//! bounded retries for transient failures.
//!
//! With the `local` feature, [`LocalTtsEngine`] reads the text with the VITS
//! models on the CPU and needs no network. The applications enable the feature
//! by default; the library keeps it opt-in because it links `espeak-ng`
//! (GPLv3). Sonovia as a whole is distributed under GPL-3.0-or-later.
//!
//! Symmetry with the rest of the workspace: only this crate depends on
//! `edge-tts-rust` and on the offline engine. Replacing or adding engines does
//! not touch the application layer.

mod config;
mod edge;
#[cfg(feature = "local")]
mod local;
mod retry;

pub use config::{EdgeConfig, RetryConfig};
pub use edge::EdgeTtsEngine;
#[cfg(feature = "local")]
pub use local::{
    LocalConfig, LocalTtsEngine, LocalVoice, BITRATE_KBPS, DEFAULT_THREADS, SAMPLE_RATE,
};
pub use retry::RetryingEngine;
