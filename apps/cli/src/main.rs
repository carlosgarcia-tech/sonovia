//! Sonovia CLI entry point.
//!
//! This binary only wires clap, tracing, the Edge engine and the runners. All
//! testable logic lives in the crate library.

use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser;
use sonovia_cli::cli::{Cli, Command, ExtractArgs, InspectArgs, TtsArgs};
use sonovia_cli::config::{self, TtsJob, TtsSettings};
use sonovia_cli::{documents, exit, runner};
use sonovia_domain::{DocumentError, TtsEngine, TtsError, TtsResult};
use sonovia_tts::{EdgeTtsEngine, RetryingEngine};

#[tokio::main]
async fn main() -> ExitCode {
    init_tracing();
    let cli = Cli::parse();
    match cli.command {
        Command::Tts(args) => run_tts(*args).await,
        Command::Inspect(args) => run_inspect(args),
        Command::Extract(args) => run_extract(args),
    }
}

async fn run_tts(args: TtsArgs) -> ExitCode {
    let config_path = match config::discover_config(args.config.clone()) {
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

fn build_engine(settings: &TtsSettings) -> TtsResult<Arc<dyn TtsEngine>> {
    let edge = EdgeTtsEngine::new(settings.edge_config())?;
    let retrying = RetryingEngine::new(edge, settings.retry_config())?;
    Ok(Arc::new(retrying))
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

fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn"));
    // Logs must never share stdout with the MP3 bytes or extracted text.
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(filter)
        .try_init();
}
