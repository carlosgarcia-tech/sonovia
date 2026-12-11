//! Typed failures produced while importing a book.

/// Failure returned by the document import layer.
#[derive(Debug, thiserror::Error)]
pub enum DocumentError {
    /// The file is neither an EPUB package nor a PDF document.
    #[error("unsupported document format: {0}")]
    UnsupportedFormat(String),

    /// The document is encrypted and no password was provided.
    #[error("the document is encrypted and requires a password")]
    Encrypted,

    /// The container was recognized but its contents are malformed.
    #[error("malformed document: {0}")]
    Parse(String),

    /// The document contains no readable chapters or text.
    #[error("the document has no readable content")]
    Empty,

    /// The requested chapter does not exist in the document.
    #[error("chapter {requested} does not exist; the document has {available} chapters")]
    ChapterNotFound {
        /// One-based chapter index requested by the caller.
        requested: usize,
        /// Number of chapters available in the parsed outline.
        available: usize,
    },

    /// Reading the document or writing its extracted text failed.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

impl DocumentError {
    /// Stable machine-readable code, suitable for logs and integrations.
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnsupportedFormat(_) => "E_DOC_FORMAT",
            Self::Encrypted => "E_DOC_ENCRYPTED",
            Self::Parse(_) => "E_DOC_PARSE",
            Self::Empty => "E_DOC_EMPTY",
            Self::ChapterNotFound { .. } => "E_DOC_CHAPTER",
            Self::Io(_) => "E_IO",
        }
    }
}

/// Convenience alias used by the document import layer.
pub type DocumentResult<T> = Result<T, DocumentError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_stable() {
        assert_eq!(
            DocumentError::UnsupportedFormat("x".to_owned()).code(),
            "E_DOC_FORMAT"
        );
        assert_eq!(DocumentError::Encrypted.code(), "E_DOC_ENCRYPTED");
        assert_eq!(DocumentError::Parse("x".to_owned()).code(), "E_DOC_PARSE");
        assert_eq!(DocumentError::Empty.code(), "E_DOC_EMPTY");
        assert_eq!(
            DocumentError::ChapterNotFound {
                requested: 9,
                available: 2
            }
            .code(),
            "E_DOC_CHAPTER"
        );
        assert_eq!(DocumentError::Io(std::io::Error::other("x")).code(), "E_IO");
    }

    #[test]
    fn chapter_error_explains_the_range() {
        let error = DocumentError::ChapterNotFound {
            requested: 9,
            available: 2,
        };
        assert_eq!(
            error.to_string(),
            "chapter 9 does not exist; the document has 2 chapters"
        );
    }
}
