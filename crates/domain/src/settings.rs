//! Contract for the small set of application settings persisted with the
//! library.
//!
//! Only known settings are exposed here. A generic key/value API would let any
//! layer store values that no validator understands, and the corruption would
//! only surface much later, when the audio is being rendered.

use crate::store_error::StoreResult;
use crate::EngineChoice;

/// Reads and writes the engine selection.
pub trait SettingsStore {
    /// Engine used for new renders.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError::Storage`] when the database cannot be read
    /// and [`crate::StoreError::Corrupt`] when the stored value is not an
    /// engine this build understands.
    fn engine(&self) -> StoreResult<EngineChoice>;

    /// Stores the engine used for new renders.
    ///
    /// # Errors
    ///
    /// Returns [`crate::StoreError::Storage`] when the database cannot be
    /// written.
    fn set_engine(&self, engine: EngineChoice) -> StoreResult<()>;
}
