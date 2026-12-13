//! Command-line shape. Only the binary depends on clap; the rest of the crate
//! receives plain [`CliOverrides`].

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

use crate::{CliOverrides, JobPaths};

/// Sonovia: convierte libros digitales en audiolibros.
#[derive(Debug, Parser)]
#[command(name = "sonovia", version, about, propagate_version = true)]
pub struct Cli {
    /// Subcommand to execute.
    #[command(subcommand)]
    pub command: Command,
}

/// Available commands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Synthesize text into MP3 audio.
    Tts(Box<TtsArgs>),
    /// List metadata and chapters of an EPUB or PDF book.
    Inspect(InspectArgs),
    /// Extract one chapter as plain text.
    Extract(ExtractArgs),
    /// Render one chapter into resumable fragments in a SQLite store.
    Render(Box<RenderArgs>),
    /// Join rendered chapters into MP3 files plus a manifest.
    Assemble(Box<AssembleArgs>),
    /// Show, set or clear the resume point of a rendered chapter.
    Progress(Box<ProgressArgs>),
}

/// Arguments for `sonovia inspect`.
#[derive(Debug, Args)]
pub struct InspectArgs {
    /// EPUB or PDF file to inspect.
    #[arg(long, value_name = "FILE")]
    pub input: PathBuf,

    /// Pretty-print the JSON output.
    #[arg(long)]
    pub pretty: bool,
}

/// Arguments for `sonovia extract`.
#[derive(Debug, Args)]
pub struct ExtractArgs {
    /// EPUB or PDF file to read.
    #[arg(long, value_name = "FILE")]
    pub input: PathBuf,

    /// One-based chapter index shown by `sonovia inspect`.
    #[arg(long, value_name = "N")]
    pub chapter: usize,

    /// Write text to this file instead of standard output.
    #[arg(long, value_name = "FILE")]
    pub output: Option<PathBuf>,
}

/// Synthesis settings shared by `tts` and `render`.
///
/// Every setting is optional: when omitted, the value comes from the
/// environment, then `sonovia.toml`, then the built-in default.
#[derive(Debug, Args)]
pub struct SynthesisOptions {
    /// Configuration file. Defaults to `sonovia.toml` when it exists.
    #[arg(long, value_name = "FILE")]
    pub config: Option<PathBuf>,

    /// Engine: `edge` (online) or `local` (offline, CPU). Defaults to `edge`.
    #[arg(long, value_name = "ENGINE")]
    pub engine: Option<String>,

    /// Directory with one subdirectory per offline voice, named after the
    /// voice. Only used with `--engine local`; defaults to
    /// `$SONOVIA_LOCAL_MODELS`.
    #[arg(long = "local-models", value_name = "DIR")]
    pub local_models: Option<PathBuf>,

    /// Normalization profile: `book` or `technical`.
    #[arg(long, value_name = "PROFILE")]
    pub profile: Option<String>,

    /// Language: `auto`, `es` or `en`.
    #[arg(long, value_name = "LANGUAGE")]
    pub language: Option<String>,

    /// Voice used for Spanish text.
    #[arg(long, value_name = "VOICE")]
    pub voice: Option<String>,

    /// Voice used for English text.
    #[arg(long, value_name = "VOICE")]
    pub english_voice: Option<String>,

    /// Audio format: `mp3-24k-48k`, `mp3-24k-96k`, `mp3-48k-96k`,
    /// `mp3-48k-192k` (online) or `mp3-22k-96k` (offline).
    #[arg(long, value_name = "FORMAT")]
    pub format: Option<String>,

    /// Prosody rate, for example `+0%`.
    #[arg(long, value_name = "RATE")]
    pub rate: Option<String>,

    /// Prosody pitch, for example `+0Hz`.
    #[arg(long, value_name = "PITCH")]
    pub pitch: Option<String>,

    /// Prosody volume, for example `+0%`.
    #[arg(long, value_name = "VOLUME")]
    pub volume: Option<String>,

    /// Boundary granularity: `sentence` or `word`.
    #[arg(long, value_name = "BOUNDARY")]
    pub boundary: Option<String>,

    /// Hard timeout for one synthesis request, in milliseconds.
    #[arg(long = "timeout-ms", value_name = "MS")]
    pub request_timeout_ms: Option<u64>,

    /// TCP/TLS connection timeout, in milliseconds.
    #[arg(long = "connect-timeout-ms", value_name = "MS")]
    pub connect_timeout_ms: Option<u64>,

    /// Per-message receive timeout, in milliseconds.
    #[arg(long = "receive-timeout-ms", value_name = "MS")]
    pub receive_timeout_ms: Option<u64>,

    /// Retries after the first failed attempt.
    #[arg(long, value_name = "N")]
    pub retries: Option<u32>,

    /// Delay before the first retry, in milliseconds.
    #[arg(long = "retry-delay-ms", value_name = "MS")]
    pub retry_delay_ms: Option<u64>,

    /// English-word ratio above which the English voice is used.
    #[arg(long = "english-ratio-threshold", value_name = "RATIO")]
    pub english_ratio_threshold: Option<f64>,

    /// Maximum normalized characters accepted in one run.
    #[arg(long = "max-text-chars", value_name = "N")]
    pub max_text_chars: Option<usize>,
}

impl SynthesisOptions {
    /// Converts the CLI layer into the uniform override shape.
    pub fn overrides(&self) -> CliOverrides {
        CliOverrides {
            engine: self.engine.clone(),
            local_models: self.local_models.clone(),
            profile: self.profile.clone(),
            language: self.language.clone(),
            spanish_voice: self.voice.clone(),
            english_voice: self.english_voice.clone(),
            format: self.format.clone(),
            rate: self.rate.clone(),
            pitch: self.pitch.clone(),
            volume: self.volume.clone(),
            boundary: self.boundary.clone(),
            connect_timeout_ms: self.connect_timeout_ms,
            receive_timeout_ms: self.receive_timeout_ms,
            request_timeout_ms: self.request_timeout_ms,
            retries: self.retries,
            retry_delay_ms: self.retry_delay_ms,
            english_ratio_threshold: self.english_ratio_threshold,
            max_text_chars: self.max_text_chars,
        }
    }
}

/// Arguments for `sonovia tts`.
#[derive(Debug, Args)]
pub struct TtsArgs {
    /// Read text from this file instead of standard input.
    #[arg(long, value_name = "FILE")]
    pub input: Option<PathBuf>,

    /// Write MP3 audio to this file instead of standard output.
    #[arg(long, value_name = "FILE")]
    pub audio_out: Option<PathBuf>,

    /// Write metadata JSON to this file. Without it, no metadata is written.
    #[arg(long, value_name = "FILE")]
    pub metadata_out: Option<PathBuf>,

    /// Synthesis settings shared with `render`.
    #[command(flatten)]
    pub synthesis: SynthesisOptions,
}

impl TtsArgs {
    /// Paths for this run.
    pub fn paths(&self) -> JobPaths {
        JobPaths {
            input: self.input.clone(),
            audio_out: self.audio_out.clone(),
            metadata_out: self.metadata_out.clone(),
        }
    }

    /// Converts the CLI layer into the uniform override shape.
    pub fn overrides(&self) -> CliOverrides {
        self.synthesis.overrides()
    }
}

/// Arguments for `sonovia render`.
#[derive(Debug, Args)]
pub struct RenderArgs {
    /// EPUB or PDF file to render.
    #[arg(long, value_name = "FILE")]
    pub input: PathBuf,

    /// One-based chapter index shown by `sonovia inspect`.
    #[arg(long, value_name = "N")]
    pub chapter: usize,

    /// SQLite database used to persist books, chapters and fragments.
    #[arg(long, value_name = "FILE", default_value = "sonovia.db")]
    pub store: PathBuf,

    /// Fragments synthesized at the same time. Defaults to 4; the offline
    /// engine always uses one.
    #[arg(long, value_name = "N")]
    pub concurrency: Option<usize>,

    /// Maximum characters per fragment. Defaults to 1200.
    #[arg(long = "max-segment-chars", value_name = "N")]
    pub max_segment_chars: Option<usize>,

    /// Attempts allowed per fragment across runs. Defaults to 3.
    #[arg(long = "max-attempts", value_name = "N")]
    pub max_attempts: Option<u32>,

    /// Synthesis settings shared with `tts`.
    #[command(flatten)]
    pub synthesis: SynthesisOptions,
}

/// Arguments for `sonovia assemble`.
#[derive(Debug, Args)]
pub struct AssembleArgs {
    /// EPUB or PDF file that was rendered into the store.
    #[arg(long, value_name = "FILE")]
    pub input: PathBuf,

    /// SQLite database that contains the rendered fragments.
    #[arg(long, value_name = "FILE", default_value = "sonovia.db")]
    pub store: PathBuf,

    /// Directory that receives the chapter MP3 files and the manifest.
    #[arg(long, value_name = "DIR", default_value = "audiobook")]
    pub output: PathBuf,

    /// Allowed difference between expected and measured duration.
    #[arg(long = "tolerance-ms", value_name = "MS", default_value_t = 1_000)]
    pub tolerance_ms: u64,

    /// Pretty-print the JSON output.
    #[arg(long)]
    pub pretty: bool,
}

/// Arguments for `sonovia progress`.
#[derive(Debug, Args)]
pub struct ProgressArgs {
    /// EPUB or PDF file that was rendered into the store.
    #[arg(long, value_name = "FILE")]
    pub input: PathBuf,

    /// One-based chapter index shown by `sonovia inspect`.
    #[arg(long, value_name = "N")]
    pub chapter: usize,

    /// SQLite database that contains the chapter.
    #[arg(long, value_name = "FILE", default_value = "sonovia.db")]
    pub store: PathBuf,

    /// Resume point inside the assembled chapter, in milliseconds.
    ///
    /// Omit it to read the stored value instead of writing.
    #[arg(long = "position-ms", value_name = "MS")]
    pub position_ms: Option<u64>,

    /// Remove the resume point instead of reading or writing it.
    #[arg(long, conflicts_with = "position_ms")]
    pub clear: bool,

    /// Pretty-print the JSON output.
    #[arg(long)]
    pub pretty: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn parses_tts_paths_and_overrides() {
        let cli = Cli::parse_from([
            "sonovia",
            "tts",
            "--input",
            "in.txt",
            "--audio-out",
            "out.mp3",
            "--metadata-out",
            "out.json",
            "--profile",
            "technical",
            "--timeout-ms",
            "1500",
        ]);
        let Command::Tts(args) = cli.command else {
            panic!("expected tts command");
        };
        let paths = args.paths();
        assert_eq!(paths.input, Some(PathBuf::from("in.txt")));
        assert_eq!(paths.audio_out, Some(PathBuf::from("out.mp3")));
        assert_eq!(paths.metadata_out, Some(PathBuf::from("out.json")));
        let overrides = args.overrides();
        assert_eq!(overrides.profile.as_deref(), Some("technical"));
        assert_eq!(overrides.request_timeout_ms, Some(1_500));
        assert_eq!(overrides.retries, None);
    }

    #[test]
    fn parses_inspect_and_extract_arguments() {
        let cli = Cli::parse_from(["sonovia", "inspect", "--input", "book.epub", "--pretty"]);
        let Command::Inspect(args) = cli.command else {
            panic!("expected inspect command");
        };
        assert_eq!(args.input, PathBuf::from("book.epub"));
        assert!(args.pretty);

        let cli = Cli::parse_from([
            "sonovia",
            "extract",
            "--input",
            "book.pdf",
            "--chapter",
            "3",
            "--output",
            "chapter.txt",
        ]);
        let Command::Extract(args) = cli.command else {
            panic!("expected extract command");
        };
        assert_eq!(args.input, PathBuf::from("book.pdf"));
        assert_eq!(args.chapter, 3);
        assert_eq!(args.output, Some(PathBuf::from("chapter.txt")));
    }

    #[test]
    fn parses_render_arguments_and_defaults() {
        let cli = Cli::parse_from([
            "sonovia",
            "render",
            "--input",
            "book.epub",
            "--chapter",
            "3",
            "--store",
            "library.db",
            "--concurrency",
            "4",
            "--max-segment-chars",
            "900",
            "--max-attempts",
            "5",
            "--profile",
            "technical",
        ]);
        let Command::Render(args) = cli.command else {
            panic!("expected render command");
        };
        assert_eq!(args.input, PathBuf::from("book.epub"));
        assert_eq!(args.chapter, 3);
        assert_eq!(args.store, PathBuf::from("library.db"));
        assert_eq!(args.concurrency, Some(4));
        assert_eq!(args.max_segment_chars, Some(900));
        assert_eq!(args.max_attempts, Some(5));
        assert_eq!(
            args.synthesis.overrides().profile.as_deref(),
            Some("technical")
        );

        let cli = Cli::parse_from(["sonovia", "render", "--input", "b.pdf", "--chapter", "1"]);
        let Command::Render(args) = cli.command else {
            panic!("expected render command");
        };
        assert_eq!(args.store, PathBuf::from("sonovia.db"));
        assert_eq!(args.concurrency, None);
        assert_eq!(args.max_segment_chars, None);
        assert_eq!(args.max_attempts, None);
    }

    #[test]
    fn parses_assemble_arguments_and_defaults() {
        let cli = Cli::parse_from([
            "sonovia",
            "assemble",
            "--input",
            "book.epub",
            "--store",
            "library.db",
            "--output",
            "audio",
            "--tolerance-ms",
            "1500",
            "--pretty",
        ]);
        let Command::Assemble(args) = cli.command else {
            panic!("expected assemble command");
        };
        assert_eq!(args.input, PathBuf::from("book.epub"));
        assert_eq!(args.store, PathBuf::from("library.db"));
        assert_eq!(args.output, PathBuf::from("audio"));
        assert_eq!(args.tolerance_ms, 1_500);
        assert!(args.pretty);

        let cli = Cli::parse_from(["sonovia", "assemble", "--input", "book.pdf"]);
        let Command::Assemble(args) = cli.command else {
            panic!("expected assemble command");
        };
        assert_eq!(args.store, PathBuf::from("sonovia.db"));
        assert_eq!(args.output, PathBuf::from("audiobook"));
        assert_eq!(args.tolerance_ms, 1_000);
    }

    #[test]
    fn parses_progress_arguments() {
        let cli = Cli::parse_from([
            "sonovia",
            "progress",
            "--input",
            "book.epub",
            "--chapter",
            "2",
            "--position-ms",
            "900",
        ]);
        let Command::Progress(args) = cli.command else {
            panic!("expected progress command");
        };
        assert_eq!(args.chapter, 2);
        assert_eq!(args.position_ms, Some(900));

        let cli = Cli::parse_from([
            "sonovia",
            "progress",
            "--input",
            "book.epub",
            "--chapter",
            "2",
            "--clear",
        ]);
        let Command::Progress(args) = cli.command else {
            panic!("expected progress command");
        };
        assert!(args.clear);
    }
}
