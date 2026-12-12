//! Audio assembly adapters for Sonovia.
//!
//! An MP3 file is a sequence of self-describing MPEG frames, so the crate joins
//! validated fragments natively instead of invoking an external muxer. That
//! keeps assembly offline, deterministic and identical on every platform, and
//! removes the FFmpeg runtime dependency from the app and the CLI.

mod mp3;

pub use mp3::Mp3Assembler;
