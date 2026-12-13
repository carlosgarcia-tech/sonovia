//! SQLite persistence for Sonovia.
//!
//! This is the only crate that knows SQL or `rusqlite`. The domain defines the
//! [`sonovia_domain::AudiobookStore`] contract; the application layer renders
//! fragments through that contract, so swapping the storage engine later does
//! not touch business code.

mod library;
mod playback;
mod row;
mod schema;
mod settings;
mod store;

pub use schema::SCHEMA_VERSION;
pub use store::SqliteStore;
