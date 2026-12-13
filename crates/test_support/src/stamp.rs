//! Render stamps used by the persistence and assembly tests.

use sonovia_domain::{EngineChoice, RenderStamp, VoiceId};

/// Stamp recorded by the tests that do not care which voice produced the
/// audio: the Edge engine with the default Spanish voice.
pub fn edge_stamp() -> RenderStamp {
    RenderStamp::new(EngineChoice::Edge, VoiceId::spanish_default())
}
