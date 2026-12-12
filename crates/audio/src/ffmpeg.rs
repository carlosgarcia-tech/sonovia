//! FFmpeg and ffprobe adapters.

use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use async_trait::async_trait;
use sonovia_domain::{AssembledAudio, AudioAssembler, AudioError, AudioFragment, AudioResult};
use tempfile::TempDir;
use tokio::process::Command;

/// Names of the environment variables used to override the binaries.
pub const FFMPEG_ENV: &str = "SONOVIA_FFMPEG";
/// Names of the environment variables used to override the binaries.
pub const FFPROBE_ENV: &str = "SONOVIA_FFPROBE";

const DEFAULT_FFMPEG: &str = "ffmpeg";
const DEFAULT_FFPROBE: &str = "ffprobe";
const MAX_STDERR_CHARS: usize = 2_000;

/// Assembles fragments by invoking the configured FFmpeg binaries.
#[derive(Debug, Clone)]
pub struct FfmpegAudio {
    ffmpeg: PathBuf,
    ffprobe: PathBuf,
}

impl Default for FfmpegAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl FfmpegAudio {
    /// Uses `ffmpeg` and `ffprobe` from `PATH`.
    pub fn new() -> Self {
        Self::with_binaries(DEFAULT_FFMPEG, DEFAULT_FFPROBE)
    }

    /// Uses `SONOVIA_FFMPEG` and `SONOVIA_FFPROBE` when set.
    ///
    /// The overrides exist so tests and packaged deployments can point at a
    /// specific binary without changing the command line contract.
    pub fn from_env() -> Self {
        let ffmpeg = std::env::var(FFMPEG_ENV).unwrap_or_else(|_| DEFAULT_FFMPEG.to_owned());
        let ffprobe = std::env::var(FFPROBE_ENV).unwrap_or_else(|_| DEFAULT_FFPROBE.to_owned());
        Self::with_binaries(ffmpeg, ffprobe)
    }

    /// Uses explicit binary paths.
    pub fn with_binaries(ffmpeg: impl Into<PathBuf>, ffprobe: impl Into<PathBuf>) -> Self {
        Self {
            ffmpeg: ffmpeg.into(),
            ffprobe: ffprobe.into(),
        }
    }
}

#[async_trait]
impl AudioAssembler for FfmpegAudio {
    async fn assemble(
        &self,
        fragments: &[AudioFragment],
        output: &Path,
    ) -> AudioResult<AssembledAudio> {
        if fragments.is_empty() {
            return Err(AudioError::NoFragments);
        }
        let directory = TempDir::new().map_err(|error| AudioError::Io {
            context: "create temporary assembly directory",
            reason: error.to_string(),
        })?;
        let list = write_fragments(&directory, fragments).await?;
        create_parent(output).await?;

        let list = list.to_string_lossy().into_owned();
        let output_text = output.to_string_lossy().into_owned();
        run(
            &self.ffmpeg,
            &[
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "concat",
                "-safe",
                "0",
                "-i",
                &list,
                "-c",
                "copy",
                &output_text,
            ],
        )
        .await?;

        let duration_ms = probe(&self.ffprobe, output).await?;
        let bytes = tokio::fs::metadata(output)
            .await
            .map_err(|error| AudioError::Io {
                context: "read assembled file",
                reason: error.to_string(),
            })?
            .len();
        Ok(AssembledAudio { bytes, duration_ms })
    }

    async fn probe_duration(&self, path: &Path) -> AudioResult<u64> {
        probe(&self.ffprobe, path).await
    }
}

async fn write_fragments(directory: &TempDir, fragments: &[AudioFragment]) -> AudioResult<PathBuf> {
    let mut list = String::new();
    for fragment in fragments {
        if fragment.audio.is_empty() {
            return Err(AudioError::EmptyFragment {
                index: fragment.index,
            });
        }
        let path = directory
            .path()
            .join(format!("fragment-{:06}.mp3", fragment.index));
        tokio::fs::write(&path, &fragment.audio)
            .await
            .map_err(|error| AudioError::Io {
                context: "write temporary fragment",
                reason: error.to_string(),
            })?;
        list.push_str(&format!("file '{}'\n", concat_path(&path)));
    }
    let list_path = directory.path().join("fragments.txt");
    tokio::fs::write(&list_path, list)
        .await
        .map_err(|error| AudioError::Io {
            context: "write concat list",
            reason: error.to_string(),
        })?;
    Ok(list_path)
}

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

async fn probe(ffprobe: &Path, path: &Path) -> AudioResult<u64> {
    let path_text = path.to_string_lossy();
    let output = run(
        ffprobe,
        &[
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
            path_text.as_ref(),
        ],
    )
    .await?;
    parse_duration_ms(&String::from_utf8_lossy(&output.stdout)).map_err(|reason| {
        AudioError::Probe {
            path: path.display().to_string(),
            reason,
        }
    })
}

async fn run(binary: &Path, arguments: &[&str]) -> AudioResult<std::process::Output> {
    let tool = binary
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| binary.display().to_string());
    let output = Command::new(binary)
        .args(arguments)
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied => {
                AudioError::Unavailable {
                    tool: tool.clone(),
                    reason: error.to_string(),
                }
            }
            _ => AudioError::Io {
                context: "run audio tool",
                reason: error.to_string(),
            },
        })?;

    if output.status.success() {
        return Ok(output);
    }
    Err(AudioError::Process {
        tool,
        status: output.status.code(),
        stderr: trim_stderr(&String::from_utf8_lossy(&output.stderr)),
    })
}

fn parse_duration_ms(raw: &str) -> Result<u64, String> {
    let value = raw.trim();
    if value.is_empty() {
        return Err("the probe returned an empty duration".to_owned());
    }
    let seconds = value
        .parse::<f64>()
        .map_err(|_| format!("unparsable duration {value:?}"))?;
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(format!("invalid duration {value:?}"));
    }
    let duration = Duration::try_from_secs_f64(seconds)
        .map_err(|_| format!("duration {value:?} is out of range"))?;
    u64::try_from(duration.as_millis()).map_err(|_| format!("duration {value:?} is out of range"))
}

fn trim_stderr(stderr: &str) -> String {
    let trimmed = stderr.trim();
    if trimmed.chars().count() <= MAX_STDERR_CHARS {
        return trimmed.to_owned();
    }
    let cut: String = trimmed.chars().take(MAX_STDERR_CHARS).collect();
    format!("{cut}...")
}

/// Renders one fragment path for an FFmpeg concat list.
///
/// The list is read by FFmpeg on every platform, so separators are normalized
/// to `/`: a backslash would be consumed as an escape character there, and the
/// native separator is not portable. Rebuilding from path components (instead
/// of replacing backslashes in the text) keeps Unix file names that legitimately
/// contain a backslash intact. Single quotes are escaped with FFmpeg's
/// `'\''` form because the entry is wrapped in single quotes.
fn concat_path(path: &Path) -> String {
    let mut text = String::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => text.push_str(&portable_prefix(prefix)),
            Component::RootDir => text.push('/'),
            Component::CurDir => {}
            Component::ParentDir => {
                push_separator(&mut text);
                text.push_str("..");
            }
            Component::Normal(part) => {
                push_separator(&mut text);
                text.push_str(&part.to_string_lossy());
            }
        }
    }
    text.replace('\'', "'\\''")
}

/// Converts a Windows path prefix to the portable form FFmpeg understands.
///
/// Drive paths (`C:`) are already portable. UNC and verbatim prefixes carry
/// backslashes that FFmpeg would treat as escapes, so they are rewritten to
/// `//server/share` and `C:` respectively.
#[cfg(windows)]
fn portable_prefix(prefix: std::path::PrefixComponent<'_>) -> String {
    let text = prefix.as_os_str().to_string_lossy().replace('\\', "/");
    if let Some(rest) = text.strip_prefix("//?/UNC/") {
        return format!("//{rest}");
    }
    if let Some(rest) = text.strip_prefix("//?/") {
        return rest.to_owned();
    }
    text
}

/// Unix paths never carry a prefix; the arm exists so the match is total.
#[cfg(not(windows))]
fn portable_prefix(prefix: std::path::PrefixComponent<'_>) -> String {
    prefix.as_os_str().to_string_lossy().into_owned()
}

/// Appends `/` unless the text is empty or already ends with one.
fn push_separator(text: &mut String) {
    if !text.is_empty() && !text.ends_with('/') {
        text.push('/');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_seconds_with_fraction() {
        assert_eq!(parse_duration_ms("1.5\n"), Ok(1_500));
        assert_eq!(parse_duration_ms("0"), Ok(0));
        assert_eq!(parse_duration_ms("12.3456"), Ok(12_345));
    }

    #[test]
    fn rejects_unusable_durations() {
        for raw in ["", "N/A", "-1", "nan", "inf"] {
            assert!(parse_duration_ms(raw).is_err(), "{raw:?} must fail");
        }
    }

    #[test]
    fn escapes_single_quotes_in_the_concat_list() {
        let path = Path::new("/tmp/o'hara/fragment.mp3");
        assert_eq!(concat_path(path), "/tmp/o'\\''hara/fragment.mp3");
    }

    #[test]
    fn skips_current_directory_components() {
        assert_eq!(concat_path(Path::new("./a/./b.mp3")), "a/b.mp3");
    }

    #[cfg(unix)]
    #[test]
    fn keeps_a_backslash_inside_a_unix_file_name() {
        assert_eq!(concat_path(Path::new("/tmp/a\\b.mp3")), "/tmp/a\\b.mp3");
    }

    #[cfg(windows)]
    #[test]
    fn renders_a_windows_path_with_forward_slashes() {
        let path = Path::new(r"C:\Users\Ana\Mi libro\fragment.mp3");
        assert_eq!(concat_path(path), "C:/Users/Ana/Mi libro/fragment.mp3");
    }

    #[cfg(windows)]
    #[test]
    fn renders_unc_paths_with_forward_slashes() {
        let path = Path::new(r"\\server\share\Mi libro\fragment.mp3");
        assert_eq!(concat_path(path), "//server/share/Mi libro/fragment.mp3");
    }

    #[cfg(windows)]
    #[test]
    fn drops_the_verbatim_prefix() {
        let path = Path::new(r"\\?\C:\Users\Ana\fragment.mp3");
        assert_eq!(concat_path(path), "C:/Users/Ana/fragment.mp3");
    }

    #[test]
    fn trims_long_stderr_to_a_bounded_message() {
        let long = "x".repeat(MAX_STDERR_CHARS + 10);
        let trimmed = trim_stderr(&long);
        assert!(trimmed.ends_with("..."));
        assert_eq!(trimmed.chars().count(), MAX_STDERR_CHARS + 3);
    }
}
