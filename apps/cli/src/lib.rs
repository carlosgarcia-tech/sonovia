//! Command-line front end for Sonovia.
//!
//! The crate is split into a library and a thin binary so the configuration
//! merge, exit-code mapping and synthesis runner can be tested without a
//! network connection.

pub mod cli;
pub mod config;
pub mod documents;
pub mod exit;
pub mod json;
pub mod progress;
pub mod runner;

pub use config::{
    discover_config, resolve, resolve_with_env, CliOverrides, JobPaths, TtsJob, TtsSettings,
};
pub use progress::{ProgressAction, ProgressOutput};
pub use runner::{run, RunReport};
