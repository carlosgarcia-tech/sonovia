//! Engine and voices a chapter is bound to.
//!
//! Mixing engines or voices inside one chapter would make the audio change
//! voice halfway through, so the first render records the profile and later
//! runs must match it.

use crate::{EngineChoice, VoiceId};

/// Engine and voices a chapter was started with.
///
/// The voices are optional because chapters rendered before schema v4 have no
/// record of the voice that produced their audio; their engine is known to be
/// Edge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderProfile {
    /// Engine that produced, or will produce, the chapter audio.
    pub engine: EngineChoice,
    /// Voice used for Spanish fragments.
    pub spanish_voice: Option<VoiceId>,
    /// Voice used for English fragments.
    pub english_voice: Option<VoiceId>,
}

impl RenderProfile {
    /// Profile for a chapter that starts rendering now.
    pub fn new(engine: EngineChoice, spanish_voice: VoiceId, english_voice: VoiceId) -> Self {
        Self {
            engine,
            spanish_voice: Some(spanish_voice),
            english_voice: Some(english_voice),
        }
    }

    /// Profile inferred for audio rendered before schema v4.
    ///
    /// The engine is Edge because that was the only engine. The voice cannot
    /// be recovered, so it is left unknown and is not compared.
    pub fn legacy_edge() -> Self {
        Self {
            engine: EngineChoice::Edge,
            spanish_voice: None,
            english_voice: None,
        }
    }
}

/// Engine and voice that produced one fragment, recorded for audit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderStamp {
    /// Engine that synthesized the fragment.
    pub engine: EngineChoice,
    /// Voice that read it.
    pub voice: VoiceId,
}

impl RenderStamp {
    /// Creates a stamp.
    pub fn new(engine: EngineChoice, voice: VoiceId) -> Self {
        Self { engine, voice }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_profile_records_both_voices() {
        let profile = RenderProfile::new(
            EngineChoice::Local,
            VoiceId::spanish_local(),
            VoiceId::english_local(),
        );
        assert_eq!(profile.engine, EngineChoice::Local);
        assert_eq!(profile.spanish_voice, Some(VoiceId::spanish_local()));
        assert_eq!(profile.english_voice, Some(VoiceId::english_local()));
    }

    #[test]
    fn the_legacy_profile_is_edge_without_voices() {
        let profile = RenderProfile::legacy_edge();
        assert_eq!(profile.engine, EngineChoice::Edge);
        assert_eq!(profile.spanish_voice, None);
        assert_eq!(profile.english_voice, None);
    }
}
