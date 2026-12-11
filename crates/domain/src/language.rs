/// Language a book fragment is read in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    /// Spanish.
    Spanish,
    /// English.
    English,
}

impl Language {
    /// Stable two-letter code used in metadata.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Spanish => "es",
            Self::English => "en",
        }
    }

    /// BCP-47 tag useful for future voices and subtitles.
    pub const fn bcp47(self) -> &'static str {
        match self {
            Self::Spanish => "es-MX",
            Self::English => "en-US",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_stable_codes() {
        assert_eq!(Language::Spanish.code(), "es");
        assert_eq!(Language::English.code(), "en");
        assert_eq!(Language::Spanish.bcp47(), "es-MX");
        assert_eq!(Language::English.bcp47(), "en-US");
    }
}
