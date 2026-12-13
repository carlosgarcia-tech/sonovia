use std::time::Duration;

/// Audio bytes and timing information returned by one synthesis call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioOutput {
    /// Encoded audio. The container is described by [`crate::AudioFormat`].
    pub audio: Vec<u8>,
    /// Word or sentence boundaries, relative to the start of this audio.
    pub boundaries: Vec<BoundaryEvent>,
}

/// Unit reported by a boundary event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryKind {
    /// One sentence.
    Sentence,
    /// One spoken word.
    Word,
}

impl BoundaryKind {
    /// Stable name used in JSON metadata.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sentence => "sentence",
            Self::Word => "word",
        }
    }
}

/// A timestamp inside the audio returned for one synthesis call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundaryEvent {
    /// Whether this boundary marks a sentence or a word.
    pub kind: BoundaryKind,
    /// Offset from the start of the audio.
    pub offset: Duration,
    /// Duration of the boundary unit.
    pub duration: Duration,
    /// Original text covered by the boundary.
    pub text: String,
}

/// Supported MP3 output profiles.
///
/// The variants are named after their intended use instead of repeating the
/// sampling rate in the type. Edge maps most of them to its own output
/// formats; the offline engine has a single, fixed profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AudioFormat {
    /// 24 kHz, 48 kbps. The size of a WhatsApp voice note.
    Mp3Voice,
    /// 24 kHz, 96 kbps. Balanced default for audiobooks.
    #[default]
    Mp3Balanced,
    /// 48 kHz, 96 kbps. Higher fidelity for music-like or dramatic readings.
    Mp3High,
    /// 48 kHz, 192 kbps. Largest files; useful for editing.
    Mp3Studio,
    /// 22.05 kHz, 96 kbps. Fixed profile of the offline CPU engine.
    Mp3Local,
}

impl AudioFormat {
    /// Edge TTS `outputFormat` string for this profile.
    ///
    /// Returns `None` for profiles only the offline engine can produce, so the
    /// Edge adapter can reject them instead of silently using another quality.
    pub const fn edge_output_format(self) -> Option<&'static str> {
        match self {
            Self::Mp3Voice => Some("audio-24khz-48kbitrate-mono-mp3"),
            Self::Mp3Balanced => Some("audio-24khz-96kbitrate-mono-mp3"),
            Self::Mp3High => Some("audio-48khz-96kbitrate-mono-mp3"),
            Self::Mp3Studio => Some("audio-48khz-192kbitrate-mono-mp3"),
            Self::Mp3Local => None,
        }
    }

    /// Short, stable name used in configuration and metadata.
    pub const fn config_name(self) -> &'static str {
        match self {
            Self::Mp3Voice => "mp3-24k-48k",
            Self::Mp3Balanced => "mp3-24k-96k",
            Self::Mp3High => "mp3-48k-96k",
            Self::Mp3Studio => "mp3-48k-192k",
            Self::Mp3Local => "mp3-22k-96k",
        }
    }

    /// File extension for this audio container.
    pub const fn extension(self) -> &'static str {
        "mp3"
    }

    /// Parses either the short config name or the Edge output format string.
    ///
    /// Returns `None` for unsupported formats so callers can reject them with a
    /// typed configuration error instead of silently falling back.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "mp3-24k-48k" | "audio-24khz-48kbitrate-mono-mp3" => Some(Self::Mp3Voice),
            "mp3-24k-96k" | "audio-24khz-96kbitrate-mono-mp3" => Some(Self::Mp3Balanced),
            "mp3-48k-96k" | "audio-48khz-96kbitrate-mono-mp3" => Some(Self::Mp3High),
            "mp3-48k-192k" | "audio-48khz-192kbitrate-mono-mp3" => Some(Self::Mp3Studio),
            "mp3-22k-96k" => Some(Self::Mp3Local),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_short_and_edge_names() {
        assert_eq!(
            AudioFormat::parse("mp3-24k-48k"),
            Some(AudioFormat::Mp3Voice)
        );
        assert_eq!(
            AudioFormat::parse("audio-48khz-192kbitrate-mono-mp3"),
            Some(AudioFormat::Mp3Studio)
        );
        assert_eq!(
            AudioFormat::parse("  mp3-24k-96k  "),
            Some(AudioFormat::Mp3Balanced)
        );
    }

    #[test]
    fn rejects_unknown_formats() {
        assert_eq!(AudioFormat::parse("wav"), None);
        assert_eq!(AudioFormat::parse(""), None);
        assert_eq!(AudioFormat::parse("audio-24khz-32kbitrate-mono-mp3"), None);
    }

    #[test]
    fn maps_names_consistently() {
        for format in [
            AudioFormat::Mp3Voice,
            AudioFormat::Mp3Balanced,
            AudioFormat::Mp3High,
            AudioFormat::Mp3Studio,
        ] {
            assert_eq!(AudioFormat::parse(format.config_name()), Some(format));
            let edge_name = format
                .edge_output_format()
                .expect("edge can produce this profile");
            assert_eq!(AudioFormat::parse(edge_name), Some(format));
            assert_eq!(format.extension(), "mp3");
        }
        assert_eq!(
            AudioFormat::parse(AudioFormat::Mp3Local.config_name()),
            Some(AudioFormat::Mp3Local)
        );
        assert_eq!(AudioFormat::Mp3Local.extension(), "mp3");
    }

    #[test]
    fn only_the_offline_profile_is_missing_from_edge() {
        for format in [
            AudioFormat::Mp3Voice,
            AudioFormat::Mp3Balanced,
            AudioFormat::Mp3High,
            AudioFormat::Mp3Studio,
        ] {
            assert!(format.edge_output_format().is_some());
        }
        assert!(AudioFormat::Mp3Local.edge_output_format().is_none());
        assert_eq!(AudioFormat::Mp3Local.config_name(), "mp3-22k-96k");
    }

    #[test]
    fn defaults_to_balanced_audiobook_quality() {
        assert_eq!(AudioFormat::default(), AudioFormat::Mp3Balanced);
    }

    #[test]
    fn boundary_kinds_have_stable_names() {
        assert_eq!(BoundaryKind::Sentence.as_str(), "sentence");
        assert_eq!(BoundaryKind::Word.as_str(), "word");
    }
}
