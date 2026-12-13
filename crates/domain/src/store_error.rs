//! Typed failures produced by the persistence layer.

/// Failure returned by an [`crate::AudiobookStore`] implementation.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// The storage engine rejected an operation or the file is unusable.
    #[error("storage error in {context}: {reason}")]
    Storage {
        /// Operation that failed, for logs and debugging.
        context: &'static str,
        /// Underlying driver or filesystem explanation.
        reason: String,
    },

    /// A record referenced by the caller does not exist.
    #[error("{entity} {id} was not found in the store")]
    NotFound {
        /// Entity name, for example `fragment`.
        entity: &'static str,
        /// Identifier that was not found.
        id: i64,
    },

    /// The database was written by a newer, incompatible schema.
    #[error("incompatible store schema: found version {found}, expected {expected}")]
    IncompatibleSchema {
        /// Version found in the database file.
        found: u32,
        /// Version this build understands.
        expected: u32,
    },

    /// A stored value does not match any value this build understands.
    #[error("corrupt store value in {context}: {reason}")]
    Corrupt {
        /// Operation that read the value.
        context: &'static str,
        /// What was found and why it cannot be used.
        reason: String,
    },
}

impl StoreError {
    /// Stable machine-readable code, suitable for logs and integrations.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Storage { .. } => "E_STORE",
            Self::NotFound { .. } => "E_STORE_NOT_FOUND",
            Self::IncompatibleSchema { .. } => "E_STORE_SCHEMA",
            Self::Corrupt { .. } => "E_STORE_CORRUPT",
        }
    }
}

/// Convenience alias used by the persistence layer.
pub type StoreResult<T> = Result<T, StoreError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_stable() {
        assert_eq!(
            StoreError::Storage {
                context: "open",
                reason: "disk full".to_owned(),
            }
            .code(),
            "E_STORE"
        );
        assert_eq!(
            StoreError::NotFound {
                entity: "fragment",
                id: 7,
            }
            .code(),
            "E_STORE_NOT_FOUND"
        );
        assert_eq!(
            StoreError::IncompatibleSchema {
                found: 2,
                expected: 1,
            }
            .code(),
            "E_STORE_SCHEMA"
        );
        assert_eq!(
            StoreError::Corrupt {
                context: "read engine setting",
                reason: "unknown engine \"magic\"".to_owned(),
            }
            .code(),
            "E_STORE_CORRUPT"
        );
    }
}
