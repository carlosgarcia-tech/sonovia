//! Sonovia CLI entry point.
//!
//! This binary only wires clap, tracing, the Edge engine and the runners. All
//! testable logic lives in the crate library.

use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser;
use sonovia_application::{
    assemble_book, extract_document_chapter, inspect_document, render_chapter, AssemblyError,
    AssemblyJob, RenderConfig, RenderError, SpeechSynthesizer,
};
use sonovia_audio::FfmpegAudio;
use sonovia_cli::cli::{
    AssembleArgs, Cli, Command, ExtractArgs, InspectArgs, ProgressArgs, RenderArgs, TtsArgs,
};
use sonovia_cli::config::{self, TtsJob, TtsSettings};
use sonovia_cli::progress::{ProgressAction, ProgressError, ProgressOutput};
use sonovia_cli::{documents, exit, json, runner};
use sonovia_domain::{
    AudiobookStore, BookRecord, ChapterRecord, DocumentError, LibraryStore, PlaybackPosition,
    PlaybackStore, TtsEngine, TtsError, TtsResult,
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

    let outline = match inspect_document(&args.input) {
        Ok(outline) => outline,
        Err(error) => return fail_document(&error),
    };
    let content = match extract_document_chapter(&args.input, args.chapter) {
        Ok(content) => content,
        Err(error) => return fail_document(&error),
    };
    let source_path = match canonical_input(&args.input) {
        Ok(path) => path,
        Err(error) => return fail_document(&error),
    };

    let book = BookRecord {
        path: source_path,
        format: outline.format,
        title: outline.metadata.title,
        authors: outline.metadata.authors,
        language: outline.metadata.language,
        publisher: outline.metadata.publisher,
    };
    let summary = content.chapter;
    let chapter = ChapterRecord {
        index: summary.index,
        parser_id: summary.id,
        title: summary.title,
        level: summary.level,
        text: content.text,
    };

    let store: Arc<dyn AudiobookStore> = match SqliteStore::open(&args.store) {
        Ok(store) => Arc::new(store),
        Err(error) => return fail_render(&RenderError::Store(error)),
    };
    let book_id = match store.upsert_book(&book) {
        Ok(book_id) => book_id,
        Err(error) => return fail_render(&RenderError::Store(error)),
    };
    let chapter_id = match store.upsert_chapter(book_id, &chapter) {
        Ok(chapter_id) => chapter_id,
        Err(error) => return fail_render(&RenderError::Store(error)),
    };

    let synthesizer = match SpeechSynthesizer::new(engine, settings.synthesis_config()) {
        Ok(synthesizer) => Arc::new(synthesizer),
        Err(error) => return fail(&error),
    };

    let report = match render_chapter(
        store,
        synthesizer,
        chapter_id,
        &chapter.text,
        &render_config,
    )
    .await
    {
        Ok(report) => report,
        Err(error) => return fail_render(&error),
    };

    let output = documents::RenderOutput::new(&book, &chapter, &report, &args.store);
    let json = match output.to_json(false) {
        Ok(json) => json,
        Err(error) => return fail_document(&error),
    };
    tracing::info!(
        fragments = report.fragments,
        newly_validated = report.newly_validated,
        failed = report.failed,
        "chapter rendered"
    );

    match write_all(None, &json) {
        Ok(()) => ExitCode::from(exit::OK),
        Err(error) => fail_document(&DocumentError::Io(error)),
    }
}

fn build_engine(settings: &TtsSettings) -> TtsResult<Arc<dyn TtsEngine>> {
    let edge = EdgeTtsEngine::new(settings.edge_config())?;
    let retrying = RetryingEngine::new(edge, settings.retry_config())?;
    Ok(Arc::new(retrying))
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
    let assembler = FfmpegAudio::from_env();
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
    if let Some(fragment_index) = args.fragment {
        let position = PlaybackPosition {
            fragment_index,
            offset_ms: args.offset_ms.unwrap_or(0),
        };
        store.save_position(chapter.id, &position)?;
        return Ok((ProgressAction::Set, Some(position)));
    }
    Ok((ProgressAction::Show, store.position(chapter.id)?))
}

fn canonical_input(input: &Path) -> Result<String, DocumentError> {
    std::fs::canonicalize(input)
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
