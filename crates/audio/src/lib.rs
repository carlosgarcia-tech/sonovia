//! Audio assembly adapters for Sonovia.
//!
//! The crate wraps external FFmpeg binaries behind the domain
//! [`sonovia_domain::AudioAssembler`] trait. Using the system tools keeps the
//! build free of native development packages and avoids shelling out through a
//! shell: arguments are passed as a program and a vector.

mod ffmpeg;

pub use ffmpeg::FfmpegAudio;
