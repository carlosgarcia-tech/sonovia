//! Builds valid MPEG audio frames for assembly tests.
//!
//! The fixtures are generated in code so tests stay deterministic and do not
//! commit binary audio files. Every frame is a MPEG-2 Layer III frame at
//! 24 kHz, 96 kbps and mono: the same shape Edge TTS returns.

/// Duration of one frame in milliseconds (576 samples at 24 kHz).
pub const FRAME_DURATION_MS: u64 = 24;
/// Length of one generated frame in bytes.
pub const FRAME_BYTES: usize = 288;
/// Sample rate declared by the generated frames.
pub const SAMPLE_RATE: u32 = 24_000;
/// Samples carried by one generated frame.
pub const SAMPLES_PER_FRAME: u32 = 576;

/// Returns `count` consecutive MPEG-2 Layer III frames.
///
/// # Arguments
///
/// * `count` - number of frames to generate; `0` returns an empty vector.
///
/// # Examples
///
/// ```
/// let audio = sonovia_test_support::mp3_frames(2);
/// assert_eq!(audio.len(), 2 * sonovia_test_support::FRAME_BYTES);
/// ```
pub fn mp3_frames(count: usize) -> Vec<u8> {
    frame().repeat(count)
}

/// Returns how long `count` generated frames last, in milliseconds.
pub fn mp3_duration_ms(count: usize) -> u64 {
    u64::try_from(count).unwrap_or(u64::MAX) * FRAME_DURATION_MS
}

/// One frame with a silent payload.
fn frame() -> Vec<u8> {
    let mut frame = vec![0xFF, 0xF3, 0xA4, 0xC0];
    frame.resize(FRAME_BYTES, 0);
    frame
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_the_requested_number_of_frames() {
        assert!(mp3_frames(0).is_empty());
        assert_eq!(mp3_frames(3).len(), 3 * FRAME_BYTES);
    }

    #[test]
    fn duration_matches_the_frame_rate() {
        assert_eq!(mp3_duration_ms(0), 0);
        assert_eq!(mp3_duration_ms(21), 504);
        assert_eq!(
            FRAME_DURATION_MS,
            u64::from(SAMPLES_PER_FRAME) * 1_000 / u64::from(SAMPLE_RATE)
        );
    }

    #[test]
    fn frames_start_with_the_documented_header() {
        assert_eq!(&mp3_frames(1)[..4], &[0xFF, 0xF3, 0xA4, 0xC0]);
    }
}
