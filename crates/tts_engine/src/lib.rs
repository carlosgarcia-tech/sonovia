//! Concrete TTS engines for Sonovia.
//!
//! [`EdgeTtsEngine`] is the first adapter: it talks to the public Edge TTS
//! endpoint through `edge-tts-rust` and maps every failure to a typed
//! [`sonovia_domain::TtsError`]. [`RetryingEngine`] decorates any engine with
//! bounded retries for transient failures.
//!
//! Symmetry with the rest of the workspace: only this crate depends on
//! `edge-tts-rust`. Replacing or adding engines does not touch the application
//! layer.

mod config;
mod edge;
mod retry;

pub use config::{EdgeConfig, RetryConfig};
pub use edge::EdgeTtsEngine;
pub use retry::RetryingEngine;
