/// Normalization profile applied before narration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextProfile {
    /// General books: prose, dialogue, references.
    Book,
    /// Technical books: preserves code identifiers and strips Markdown noise.
    Technical,
}

impl TextProfile {
    /// Stable name used in configuration and metadata.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Book => "book",
            Self::Technical => "technical",
        }
    }

    /// Parses a configuration value.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "book" => Some(Self::Book),
            "technical" => Some(Self::Technical),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_profiles_case_insensitively() {
        assert_eq!(TextProfile::parse("book"), Some(TextProfile::Book));
        assert_eq!(
            TextProfile::parse(" Technical "),
            Some(TextProfile::Technical)
        );
        assert_eq!(TextProfile::parse("chat"), None);
    }

    #[test]
    fn exposes_stable_names() {
        assert_eq!(TextProfile::Book.as_str(), "book");
        assert_eq!(TextProfile::Technical.as_str(), "technical");
    }
}
