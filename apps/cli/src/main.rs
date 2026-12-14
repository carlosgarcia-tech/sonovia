//! Sonovia CLI entry point.
//!
//! This binary only wires clap, tracing, the selected engine and the runners.
//! All
//! testable logic lives in the crate library.

use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser;
use sonovia_application::{
    assemble_book, render_document_chapter, AssemblyError, AssemblyJob, DocumentRenderJob,
    RenderConfig, RenderError, RenderMode, SpeechSynthesizer,
};
use sonovia_audio::Mp3Assembler;
use sonovia_cli::cli::{
    AssembleArgs, Cli, Command, ExtractArgs, InspectArgs, ProgressArgs, RenderArgs, TtsArgs,
};
use sonovia_cli::config::{self, TtsJob, TtsSettings};
use sonovia_cli::progress::{ProgressAction, ProgressError, ProgressOutput};
use sonovia_cli::{documents, exit, json, runner};
use sonovia_domain::{
    AudiobookStore, DocumentError, EngineChoice, LibraryStore, PlaybackPosition, PlaybackStore,
    TtsEngine, TtsError, TtsResult,
};
use sonovia_persistence::SqliteStore;
use sonovia_tts::{EdgeTtsEngine, RetryingEngine};

#[tokio::main]
async fn main() -> ExitCode {
    init_tracing();
    let cli = Cli::parse();
    match cli.command {
        Command::Tts(args) => run_tts(*args).await,
        Command::Inspect(args) => run_inspect(args),
        Command::Extract(args) => run_extract(args),
        Command::Render(args) => run_render(*args).await,
        Command::Assemble(args) => run_assemble(*args).await,
        Command::Progress(args) => run_progress(*args),
    }
}

async fn run_tts(args: TtsArgs) -> ExitCode {
    let config_path = match config::discover_config(args.synthesis.config.clone()) {
        Ok(path) => path,
        Err(error) => return fail(&error),
    };
    let settings = match config::resolve(args.overrides(), config_path) {
        Ok(settings) => settings,
        Err(error) => return fail(&error),
    };
    let engine = match build_engine(&settings) {
        Ok(engine) => engine,
        Err(error) => return fail(&error),
    };

    let job = TtsJob {
        paths: args.paths(),
        settings,
    };
    match runner::run(&job, engine).await {
        Ok(_report) => ExitCode::from(exit::OK),
        Err(error) => fail(&error),
    }
}

fn run_inspect(args: InspectArgs) -> ExitCode {
    let report = match documents::inspect(&args.input, args.pretty) {
        Ok(report) => report,
        Err(error) => return fail_document(&error),
    };
    tracing::info!(
        chapters = report.chapters,
        warnings = report.warnings,
        "document inspected"
    );

    match write_all(None, &report.json) {
        Ok(()) => ExitCode::from(exit::OK),
        Err(error) => fail_document(&DocumentError::Io(error)),
    }
}

fn run_extract(args: ExtractArgs) -> ExitCode {
    let report = match documents::extract(&args.input, args.chapter) {
        Ok(report) => report,
        Err(error) => return fail_document(&error),
    };
    tracing::info!(
        chapter = args.chapter,
        title = %report.title,
        chars = report.chars,
        "chapter extracted"
    );

    let mut text = report.text.into_bytes();
    if !text.ends_with(b"\n") {
        text.push(b'\n');
    }

    match write_all(args.output.as_deref(), &text) {
        Ok(()) => ExitCode::from(exit::OK),
        Err(error) => fail_document(&DocumentError::Io(error)),
    }
}

async fn run_render(args: RenderArgs) -> ExitCode {
    let config_path = match config::discover_config(args.synthesis.config.clone()) {
        Ok(path) => path,
        Err(error) => return fail(&error),
    };
    let settings = match config::resolve(args.synthesis.overrides(), config_path) {
        Ok(settings) => settings,
        Err(error) => return fail(&error),
    };
    let defaults = RenderConfig::default();
    let render_config = RenderConfig {
        concurrency: args.concurrency.unwrap_or(defaults.concurrency),
        max_segment_chars: args.max_segment_chars.unwrap_or(defaults.max_segment_chars),
        max_attempts: args.max_attempts.unwrap_or(defaults.max_attempts),
    };
    // Validate before reading the book or creating the database: an invalid
    // flag must not leave artifacts behind.
    if let Err(error) = render_config.validate() {
        return fail(&error);
    }
    let engine = match build_engine(&settings) {
        Ok(engine) => engine,
        Err(error) => return fail(&error),
    };
    let synthesizer = match SpeechSynthesizer::new(engine, settings.synthesis_config()) {
        Ok(synthesizer) => Arc::new(synthesizer),
        Err(error) => return fail(&error),
    };
    let store: Arc<dyn AudiobookStore> = match SqliteStore::open(&args.store) {
        Ok(store) => Arc::new(store),
        Err(error) => return fail_render(&RenderError::Store(error)),
    };

    let outcome = match render_document_chapter(DocumentRenderJob {
        store,
        synthesizer,
        path: &args.input,
        chapter: args.chapter,
        config: &render_config,
        mode: RenderMode::Current,
    })
    .await
    {
        Ok(outcome) => outcome,
        Err(error) => return fail_render(&error),
    };

    let output = documents::RenderOutput::new(
        &outcome.book,
        &outcome.chapter,
        &outcome.report,
        &args.store,
    );
    let json = match output.to_json(false) {
        Ok(json) => json,
        Err(error) => return fail_document(&error),
    };
    tracing::info!(
        fragments = outcome.report.fragments,
        newly_validated = outcome.report.newly_validated,
        failed = outcome.report.failed,
        "chapter rendered"
    );

    match write_all(None, &json) {
        Ok(()) => ExitCode::from(exit::OK),
        Err(error) => fail_document(&DocumentError::Io(error)),
    }
}

fn build_engine(settings: &TtsSettings) -> TtsResult<Arc<dyn TtsEngine>> {
    match settings.engine {
        EngineChoice::Edge => {
            let edge = EdgeTtsEngine::new(settings.edge_config())?;
            let retrying = RetryingEngine::new(edge, settings.retry_config())?;
            Ok(Arc::new(retrying))
        }
        EngineChoice::Local => build_local_engine(settings),
    }
}

/// Builds the offline engine from the configured model directory.
#[cfg(feature = "local")]
fn build_local_engine(settings: &TtsSettings) -> TtsResult<Arc<dyn TtsEngine>> {
    use sonovia_tts::{LocalConfig, LocalTtsEngine};

    let root = settings
        .local_models
        .clone()
        .ok_or_else(|| TtsError::InvalidConfig {
            field: "local_models",
            reason: "the offline engine needs --local-models or SONOVIA_LOCAL_MODELS".to_owned(),
        })?;
    let config = LocalConfig::with_model_root(root);
    config.require_available()?;
    Ok(Arc::new(LocalTtsEngine::new(config)?))
}

/// Builds the offline engine, which this build does not include.
///
/// The feature is enabled by default in the normal build, which means the
/// binary links espeak-ng (GPLv3). A build made with `--no-default-features`
/// can still use this fallback.
#[cfg(not(feature = "local"))]
fn build_local_engine(_settings: &TtsSettings) -> TtsResult<Arc<dyn TtsEngine>> {
    Err(TtsError::InvalidConfig {
        field: "engine",
        reason: "this build has no offline engine; use a build compiled with the `local` feature"
            .to_owned(),
    })
}

async fn run_assemble(args: AssembleArgs) -> ExitCode {
    let book_path = match canonical_input(&args.input) {
        Ok(path) => path,
        Err(error) => return fail_document(&error),
    };
    let store = match SqliteStore::open(&args.store) {
        Ok(store) => store,
        Err(error) => return fail_assembly(&AssemblyError::Store(error)),
    };
    let assembler = Mp3Assembler::new();
    let job = AssemblyJob {
        library: &store,
        store: &store,
        assembler: &assembler,
        book_path: &book_path,
        output_dir: &args.output,
        tolerance_ms: args.tolerance_ms,
    };
    let manifest = match assemble_book(job).await {
        Ok(manifest) => manifest,
        Err(error) => return fail_assembly(&error),
    };
    tracing::info!(
        assembled = manifest.chapters.len(),
        skipped = manifest.skipped.len(),
        output = %args.output.display(),
        "book assembled"
    );

    let json = match json::to_bytes(&manifest, args.pretty) {
        Ok(json) => json,
        Err(error) => return fail_document(&DocumentError::Io(error)),
    };
    match write_all(None, &json) {
        Ok(()) => ExitCode::from(exit::OK),
        Err(error) => fail_document(&DocumentError::Io(error)),
    }
}

fn run_progress(args: ProgressArgs) -> ExitCode {
    let book_path = match canonical_input(&args.input) {
        Ok(path) => path,
        Err(error) => return fail_document(&error),
    };
    let store = match SqliteStore::open(&args.store) {
        Ok(store) => store,
        Err(error) => return fail_progress(&ProgressError::Store(error)),
    };
    let chapter = match resolve_chapter(&store, &book_path, args.chapter) {
        Ok(chapter) => chapter,
        Err(error) => return fail_progress(&error),
    };
    let (action, position) = match update_position(&store, &chapter, &args) {
        Ok(result) => result,
        Err(error) => return fail_progress(&error),
    };

    let output = ProgressOutput::new(action, &book_path, &chapter, position);
    let json = match output.to_json(args.pretty) {
        Ok(json) => json,
        Err(error) => return fail_document(&DocumentError::Io(error)),
    };
    match write_all(None, &json) {
        Ok(()) => ExitCode::from(exit::OK),
        Err(error) => fail_document(&DocumentError::Io(error)),
    }
}

fn resolve_chapter(
    store: &SqliteStore,
    book_path: &str,
    index: usize,
) -> Result<sonovia_domain::ChapterMeta, ProgressError> {
    let book_id = store
        .book_id(book_path)?
        .ok_or_else(|| ProgressError::BookNotRendered {
            path: book_path.to_owned(),
        })?;
    store
        .chapter(book_id, index)?
        .ok_or_else(|| ProgressError::ChapterNotFound {
            book: book_path.to_owned(),
            index,
        })
}

fn update_position(
    store: &SqliteStore,
    chapter: &sonovia_domain::ChapterMeta,
    args: &ProgressArgs,
) -> Result<(ProgressAction, Option<PlaybackPosition>), ProgressError> {
    if args.clear {
        store.clear_position(chapter.id)?;
        return Ok((ProgressAction::Clear, None));
    }
    if let Some(position_ms) = args.position_ms {
        let position = PlaybackPosition { position_ms };
        store.save_position(chapter.id, &position)?;
        return Ok((ProgressAction::Set, Some(position)));
    }
    Ok((ProgressAction::Show, store.position(chapter.id)?))
}

fn canonical_input(input: &Path) -> Result<String, DocumentError> {
    sonovia_application::paths::canonicalize(input)
        .map(|path| path.to_string_lossy().into_owned())
        .map_err(DocumentError::Io)
}

fn write_all(path: Option<&Path>, bytes: &[u8]) -> io::Result<()> {
    match path {
        Some(path) => std::fs::write(path, bytes),
        None => {
            let mut stdout = io::stdout().lock();
            stdout.write_all(bytes)?;
            stdout.flush()
        }
    }
}

fn fail(error: &TtsError) -> ExitCode {
    eprintln!("error [{}]: {error}", error.code());
    ExitCode::from(exit::code_for(error))
}

fn fail_document(error: &DocumentError) -> ExitCode {
    eprintln!("error [{}]: {error}", error.code());
    ExitCode::from(exit::code_for_document(error))
}

fn fail_render(error: &RenderError) -> ExitCode {
    eprintln!("error [{}]: {error}", error.code());
    ExitCode::from(exit::code_for_render(error))
}

fn fail_assembly(error: &AssemblyError) -> ExitCode {
    eprintln!("error [{}]: {error}", error.code());
    ExitCode::from(exit::code_for_assembly(error))
}

fn fail_progress(error: &ProgressError) -> ExitCode {
    eprintln!("error [{}]: {error}", error.code());
    ExitCode::from(exit::code_for_progress(error))
}

fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn"));
    // Logs must never share stdout with the MP3 bytes or extracted text.
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(filter)
        .try_init();
}
