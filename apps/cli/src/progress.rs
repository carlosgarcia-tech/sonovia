//! JSON contract and typed errors for `sonovia progress`.

use std::io;

use serde::{Deserialize, Serialize};
use sonovia_domain::{ChapterMeta, PlaybackPosition, StoreError};

/// Version of the `progress` JSON contract.
pub const PROGRESS_SCHEMA_VERSION: u32 = 1;

/// Operation performed by the command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProgressAction {
    /// Read the current resume point.
    Show,
    /// Save a new resume point.
    Set,
    /// Remove the resume point.
    Clear,
}

/// JSON document emitted by `sonovia progress`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgressOutput {
    /// Schema version, so consumers can evolve safely.
    pub schema_version: u32,
    /// Operation that was performed.
    pub action: ProgressAction,
    /// Absolute source path.
    pub book: String,
    /// Chapter affected by the operation.
    pub chapter: ProgressChapter,
    /// Stored resume point, or `null` when there is none.
    pub position: Option<ProgressPosition>,
}

/// Chapter block of the progress contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgressChapter {
    /// One-based chapter index.
    pub index: usize,
    /// Stable parser key.
    pub id: String,
    /// Human-readable title.
    pub title: String,
}

/// Resume point block of the progress contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgressPosition {
    /// Zero-based fragment where playback should start.
    pub fragment_index: usize,
    /// Offset inside that fragment, in milliseconds.
    pub offset_ms: u64,
}

impl ProgressOutput {
    /// Builds the serializable view.
    pub fn new(
        action: ProgressAction,
        book: &str,
        chapter: &ChapterMeta,
        position: Option<PlaybackPosition>,
    ) -> Self {
        Self {
            schema_version: PROGRESS_SCHEMA_VERSION,
            action,
            book: book.to_owned(),
            chapter: ProgressChapter {
                index: chapter.index,
                id: chapter.parser_id.clone(),
                title: chapter.title.clone(),
            },
            position: position.map(|position| ProgressPosition {
                fragment_index: position.fragment_index,
                offset_ms: position.offset_ms,
            }),
        }
    }

    /// Serializes the contract, always with a trailing newline.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if serialization fails.
    pub fn to_json(&self, pretty: bool) -> io::Result<Vec<u8>> {
        crate::json::to_bytes(self, pretty)
    }
}

/// Failure that aborts a progress command.
#[derive(Debug, thiserror::Error)]
pub enum ProgressError {
    /// The source path was never rendered into the store.
    #[error("book {path} has not been rendered into this store")]
    BookNotRendered {
        /// Absolute path that was looked up.
        path: String,
    },

    /// The book does not contain the requested chapter.
    #[error("chapter {index} was not found for book {book}")]
    ChapterNotFound {
        /// Book path, for logs.
        book: String,
        /// Requested one-based index.
        index: usize,
    },

    /// Persistence failure.
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl ProgressError {
    /// Stable machine-readable code, suitable for logs and integrations.
    pub fn code(&self) -> &'static str {
        match self {
            Self::BookNotRendered { .. } => "E_PROGRESS_NO_BOOK",
            Self::ChapterNotFound { .. } => "E_PROGRESS_NO_CHAPTER",
            Self::Store(error) => error.code(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chapter() -> ChapterMeta {
        ChapterMeta {
            id: sonovia_domain::ChapterId::new(1),
            index: 2,
            parser_id: "epub:ch2".to_owned(),
            title: "Capítulo 2".to_owned(),
            level: 1,
        }
    }

    #[test]
    fn serializes_the_documented_progress_schema() {
        let output = ProgressOutput::new(
            ProgressAction::Set,
            "/tmp/book.epub",
            &chapter(),
            Some(PlaybackPosition {
                fragment_index: 4,
                offset_ms: 900,
            }),
        );
        let json = serde_json::to_value(&output).expect("progress output serializes");
        assert_eq!(json["schema_version"], 1);
        assert_eq!(json["action"], "set");
        assert_eq!(json["chapter"]["index"], 2);
        assert_eq!(json["position"]["fragment_index"], 4);
        assert_eq!(json["position"]["offset_ms"], 900);

        let bytes = output.to_json(false).expect("json bytes");
        assert!(bytes.ends_with(b"\n"));
    }

    #[test]
    fn serializes_a_missing_position_as_null() {
        let output = ProgressOutput::new(ProgressAction::Clear, "/tmp/book.epub", &chapter(), None);
        let json = serde_json::to_value(&output).expect("serialize");
        assert!(json["position"].is_null());
    }

    #[test]
    fn codes_are_stable() {
        assert_eq!(
            ProgressError::BookNotRendered {
                path: "book.epub".to_owned()
            }
            .code(),
            "E_PROGRESS_NO_BOOK"
        );
        assert_eq!(
            ProgressError::ChapterNotFound {
                book: "book.epub".to_owned(),
                index: 9,
            }
            .code(),
            "E_PROGRESS_NO_CHAPTER"
        );
        assert_eq!(
            ProgressError::Store(StoreError::NotFound {
                entity: "chapter",
                id: 1,
            })
            .code(),
            "E_STORE_NOT_FOUND"
        );
    }
}
