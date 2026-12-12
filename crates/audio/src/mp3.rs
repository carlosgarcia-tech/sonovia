//! Native MP3 assembly.
//!
//! Sonovia only needs to join the MP3 fragments produced by the TTS engine and
//! know the resulting duration. An MP3 file is a sequence of self-describing
//! MPEG audio frames, so concatenating valid frames yields a valid file; no
//! external encoder or muxer is involved.
//!
//! This removes the FFmpeg dependency from the desktop app and the CLI: the
//! installer no longer needs a system tool, nothing is downloaded at runtime
//! and the same code runs on every supported platform.

use std::path::Path;

use async_trait::async_trait;
use sonovia_domain::{AssembledAudio, AudioAssembler, AudioError, AudioFragment, AudioResult};
use tokio::io::AsyncWriteExt;

/// Bitrates, in kbps, for MPEG-1 Layer III. Index 0 is free format and index
/// 15 is invalid, so both are rejected before this table is read.
const MPEG1_LAYER3_KBPS: [u32; 16] = [
    0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0,
];
/// Bitrates, in kbps, for MPEG-2 and MPEG-2.5 Layer III.
const MPEG2_LAYER3_KBPS: [u32; 16] = [
    0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0,
];
/// Sample rates for MPEG-1 Layer III.
const MPEG1_RATES: [u32; 3] = [44_100, 48_000, 32_000];
/// Sample rates for MPEG-2 Layer III.
const MPEG2_RATES: [u32; 3] = [22_050, 24_000, 16_000];
/// Sample rates for MPEG-2.5 Layer III.
const MPEG25_RATES: [u32; 3] = [11_025, 12_000, 8_000];
/// Samples a Layer III frame carries, by MPEG version.
const MPEG1_SAMPLES_PER_FRAME: u32 = 1_152;
const MPEG2_SAMPLES_PER_FRAME: u32 = 576;
/// Length of an ID3v1 trailer, which is not audio.
const ID3V1_LENGTH: usize = 128;

/// Assembles MP3 fragments by concatenating their MPEG audio frames.
///
/// The result is a plain MP3 stream in the same order as the fragments; ID3
/// tags are excluded because they are metadata, not audio, and interleaving
/// them would corrupt the stream for most players.
#[derive(Debug, Default, Clone, Copy)]
pub struct Mp3Assembler;

impl Mp3Assembler {
    /// Creates an assembler. It holds no state; the method exists for callers
    /// that prefer explicit construction over the unit value.
    pub const fn new() -> Self {
        Self
    }
}

#[async_trait]
impl AudioAssembler for Mp3Assembler {
    async fn assemble(
        &self,
        fragments: &[AudioFragment],
        output: &Path,
    ) -> AudioResult<AssembledAudio> {
        let scans = scan_fragments(fragments)?;
        create_parent(output).await?;
        write_frames(fragments, &scans, output).await?;
        let bytes = tokio::fs::metadata(output)
            .await
            .map_err(|error| AudioError::Io {
                context: "read assembled file",
                reason: error.to_string(),
            })?
            .len();
        Ok(AssembledAudio {
            bytes,
            duration_ms: total_duration_ms(&scans),
        })
    }
}

/// Byte range and duration carried by one fragment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FrameScan {
    /// First audio byte, after any ID3v2 header.
    start: usize,
    /// End of the last complete frame, before any ID3v1 trailer.
    end: usize,
    /// Duration of the frames in microseconds.
    duration_us: u128,
}

/// Scans every fragment before writing so a bad fragment cannot leave a
/// partially written chapter on disk.
fn scan_fragments(fragments: &[AudioFragment]) -> AudioResult<Vec<FrameScan>> {
    if fragments.is_empty() {
        return Err(AudioError::NoFragments);
    }
    fragments
        .iter()
        .map(|fragment| {
            if fragment.audio.is_empty() {
                return Err(AudioError::EmptyFragment {
                    index: fragment.index,
                });
            }
            scan_fragment(&fragment.audio).map_err(|reason| AudioError::Format {
                index: fragment.index,
                reason,
            })
        })
        .collect()
}

/// Finds the audio range and duration of a single fragment.
///
/// # Errors
///
/// Returns a human-readable reason when the bytes are not a sequence of MPEG
/// Layer III frames, which keeps the caller from writing a broken chapter.
fn scan_fragment(bytes: &[u8]) -> Result<FrameScan, String> {
    let start = id3v2_end(bytes)?;
    let end = id3v1_start(bytes);
    let mut position = start;
    let mut duration_us = 0_u128;
    let mut frames = 0_usize;
    while position < end {
        let header = frame_header(bytes, position, end)?;
        let info = frame_info(header)
            .ok_or_else(|| format!("invalid MPEG Layer III frame at byte {position}"))?;
        let next = position + info.length;
        if next > end {
            return Err(format!("truncated MPEG frame at byte {position}"));
        }
        duration_us += u128::from(info.samples) * 1_000_000 / u128::from(info.sample_rate);
        frames += 1;
        position = next;
    }
    if frames == 0 {
        return Err("the fragment has no MPEG audio frames".to_owned());
    }
    Ok(FrameScan {
        start,
        end,
        duration_us,
    })
}

/// Copies the audio range of every fragment to `output`.
async fn write_frames(
    fragments: &[AudioFragment],
    scans: &[FrameScan],
    output: &Path,
) -> AudioResult<()> {
    let mut file = tokio::fs::File::create(output)
        .await
        .map_err(|error| AudioError::Io {
            context: "create assembled audio file",
            reason: error.to_string(),
        })?;
    for (fragment, scan) in fragments.iter().zip(scans) {
        file.write_all(&fragment.audio[scan.start..scan.end])
            .await
            .map_err(|error| AudioError::Io {
                context: "write assembled audio",
                reason: error.to_string(),
            })?;
    }
    file.flush().await.map_err(|error| AudioError::Io {
        context: "flush assembled audio",
        reason: error.to_string(),
    })
}

/// Rounds the accumulated microseconds once, so per-fragment truncation does
/// not build up into a visible difference.
fn total_duration_ms(scans: &[FrameScan]) -> u64 {
    let total_us: u128 = scans.iter().map(|scan| scan.duration_us).sum();
    u64::try_from((total_us + 500) / 1_000).unwrap_or(u64::MAX)
}

/// Creates the output directory when the caller passed one.
async fn create_parent(output: &Path) -> AudioResult<()> {
    let Some(parent) = output.parent().filter(|path| !path.as_os_str().is_empty()) else {
        return Ok(());
    };
    tokio::fs::create_dir_all(parent)
        .await
        .map_err(|error| AudioError::Io {
            context: "create audio output directory",
            reason: error.to_string(),
        })
}

/// Returns the first 4 bytes at `position`, or an error when they are missing.
fn frame_header(bytes: &[u8], position: usize, end: usize) -> Result<[u8; 4], String> {
    let truncated = || format!("truncated MPEG frame header at byte {position}");
    if position + 4 > end {
        return Err(truncated());
    }
    let header = bytes.get(position..position + 4).ok_or_else(truncated)?;
    let mut header_bytes = [0_u8; 4];
    header_bytes.copy_from_slice(header);
    Ok(header_bytes)
}

/// Reads one MPEG Layer III header.
///
/// Returns `None` for anything that cannot be framed unambiguously (reserved
/// version, another layer, free or invalid bitrate, invalid sample rate), so
/// the caller reports the offset instead of writing garbage.
fn frame_info(header: [u8; 4]) -> Option<FrameInfo> {
    let bits = u32::from_be_bytes(header);
    if bits >> 21 != 0x7ff {
        return None;
    }
    let version = (bits >> 19) & 0b11;
    let layer = (bits >> 17) & 0b11;
    let bitrate_index = usize::try_from((bits >> 12) & 0b1111).ok()?;
    let rate_index = usize::try_from((bits >> 10) & 0b11).ok()?;
    let padding = (bits >> 9) & 0b1;
    if version == 0b01 || layer != 0b01 || rate_index == 0b11 {
        return None;
    }
    let table = if version == 0b11 {
        MPEG1_LAYER3_KBPS
    } else {
        MPEG2_LAYER3_KBPS
    };
    let bitrate = table
        .get(bitrate_index)
        .copied()
        .filter(|value| *value > 0)?
        * 1_000;
    let (sample_rate, samples, coefficient) = match version {
        0b11 => (MPEG1_RATES[rate_index], MPEG1_SAMPLES_PER_FRAME, 144),
        0b10 => (MPEG2_RATES[rate_index], MPEG2_SAMPLES_PER_FRAME, 72),
        _ => (MPEG25_RATES[rate_index], MPEG2_SAMPLES_PER_FRAME, 72),
    };
    let length = coefficient * bitrate / sample_rate + padding;
    Some(FrameInfo {
        length: usize::try_from(length).ok()?,
        samples,
        sample_rate,
    })
}

/// A parsed MPEG Layer III frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FrameInfo {
    /// Frame size in bytes, header included.
    length: usize,
    /// Audio samples the frame decodes to.
    samples: u32,
    /// Sample rate the frame declares.
    sample_rate: u32,
}

/// Returns where audio starts, skipping an ID3v2 header when present.
///
/// # Errors
///
/// Returns a reason when the ID3v2 header is truncated or declares a length
/// beyond the fragment, which means the fragment is not trustworthy.
fn id3v2_end(bytes: &[u8]) -> Result<usize, String> {
    if !bytes.starts_with(b"ID3") {
        return Ok(0);
    }
    let header = bytes
        .get(..10)
        .ok_or_else(|| "truncated ID3v2 header".to_owned())?;
    let size =
        syncsafe_size(&header[6..10]).ok_or_else(|| "invalid ID3v2 size field".to_owned())?;
    let footer = if header[5] & 0x10 != 0 { 10 } else { 0 };
    let end = 10 + size + footer;
    if end > bytes.len() {
        return Err("the ID3v2 tag exceeds the fragment".to_owned());
    }
    Ok(end)
}

/// Reads the 28-bit "syncsafe" integer ID3v2 uses for tag sizes.
fn syncsafe_size(bytes: &[u8]) -> Option<usize> {
    let [a, b, c, d] = bytes else {
        return None;
    };
    if bytes.iter().any(|byte| byte & 0x80 != 0) {
        return None;
    }
    Some(
        (usize::from(*a) << 21)
            | (usize::from(*b) << 14)
            | (usize::from(*c) << 7)
            | usize::from(*d),
    )
}

/// Returns the end of the audio, excluding an ID3v1 trailer when present.
fn id3v1_start(bytes: &[u8]) -> usize {
    let length = bytes.len();
    if length >= ID3V1_LENGTH && bytes[length - ID3V1_LENGTH..].starts_with(b"TAG") {
        return length - ID3V1_LENGTH;
    }
    length
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonovia_test_support::{mp3_duration_ms, mp3_frames, FRAME_BYTES};

    fn fragment(index: usize, frames: usize) -> AudioFragment {
        AudioFragment {
            index,
            audio: mp3_frames(frames),
        }
    }

    #[test]
    fn parses_a_known_layer_three_frame() {
        let info = frame_info([0xFF, 0xF3, 0xA4, 0xC0]).expect("valid frame");
        assert_eq!(
            info,
            FrameInfo {
                length: 288,
                samples: 576,
                sample_rate: 24_000,
            }
        );
    }

    #[test]
    fn rejects_headers_that_cannot_be_framed() {
        for header in [
            [0x00, 0x00, 0x00, 0x00], // no sync
            [0xFF, 0xEB, 0xA4, 0xC0], // reserved version
            [0xFF, 0xF5, 0xA4, 0xC0], // Layer II, not MP3
            [0xFF, 0xF3, 0x04, 0xC0], // free bitrate
            [0xFF, 0xF3, 0xFC, 0xC0], // invalid bitrate
            [0xFF, 0xF3, 0xAC, 0xC0], // invalid sample rate
        ] {
            assert!(frame_info(header).is_none(), "{header:02x?} must fail");
        }
    }

    #[test]
    fn scans_frames_and_computes_their_duration() {
        let scan = scan_fragment(&mp3_frames(21)).expect("scan");
        assert_eq!(scan.start, 0);
        assert_eq!(scan.end, 21 * FRAME_BYTES);
        assert_eq!(scan.duration_us, u128::from(mp3_duration_ms(21)) * 1_000);
    }

    #[test]
    fn skips_id3v2_and_id3v1_tags() {
        let mut bytes = b"ID3\x04\x00\x00\x00\x00\x00\x03".to_vec();
        bytes.extend([0_u8; 3]);
        bytes.extend(mp3_frames(2));
        bytes.extend(b"TAG");
        bytes.extend([0_u8; 125]);

        let scan = scan_fragment(&bytes).expect("scan");
        assert_eq!(scan.start, 13);
        assert_eq!(scan.end, 13 + 2 * FRAME_BYTES);
        assert_eq!(scan.duration_us, u128::from(mp3_duration_ms(2)) * 1_000);
    }

    #[test]
    fn rejects_fragments_that_are_not_mp3() {
        assert!(scan_fragment(b"audio").is_err());
        assert!(scan_fragment(&[]).is_err());
        assert!(scan_fragment(&mp3_frames(1)[..100]).is_err());
    }

    #[test]
    fn rejects_truncated_id3v2_tags() {
        assert!(scan_fragment(b"ID3").is_err());
        let mut tag = b"ID3\x04\x00\x00\x00\x00\x01\x00".to_vec();
        tag.extend([0_u8; 4]);
        assert!(scan_fragment(&tag).is_err());
    }

    #[test]
    fn adds_duration_without_truncation_errors() {
        let scans = [
            FrameScan {
                start: 0,
                end: 0,
                duration_us: 24_000,
            },
            FrameScan {
                start: 0,
                end: 0,
                duration_us: 24_500,
            },
        ];
        assert_eq!(total_duration_ms(&scans), 49);
    }

    #[tokio::test]
    async fn assembles_fragments_in_order_and_reports_bytes() {
        let directory = tempfile::tempdir().expect("temp dir");
        let output = directory.path().join("chapter.mp3");
        let fragments = vec![fragment(0, 2), fragment(1, 3)];

        let assembled = Mp3Assembler::new()
            .assemble(&fragments, &output)
            .await
            .expect("assembly");

        assert_eq!(assembled.bytes, 5 * FRAME_BYTES as u64);
        assert_eq!(assembled.duration_ms, mp3_duration_ms(5));
        assert_eq!(std::fs::read(&output).expect("output"), mp3_frames(5));
    }

    #[tokio::test]
    async fn rejects_empty_input_and_invalid_fragments() {
        let directory = tempfile::tempdir().expect("temp dir");
        let output = directory.path().join("chapter.mp3");

        assert!(matches!(
            Mp3Assembler::new().assemble(&[], &output).await,
            Err(AudioError::NoFragments)
        ));
        assert!(matches!(
            Mp3Assembler::new()
                .assemble(
                    &[AudioFragment {
                        index: 3,
                        audio: Vec::new(),
                    }],
                    &output,
                )
                .await,
            Err(AudioError::EmptyFragment { index: 3 })
        ));
        let error = Mp3Assembler::new()
            .assemble(
                &[AudioFragment {
                    index: 4,
                    audio: b"audio".to_vec(),
                }],
                &output,
            )
            .await
            .expect_err("invalid fragment");
        assert_eq!(error.code(), "E_AUDIO_FORMAT");
    }
}
