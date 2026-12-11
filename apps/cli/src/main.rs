//! Sonovia CLI entry point.
//!
//! This binary only wires clap, tracing, the Edge engine and the synthesis
//! runner. All testable logic lives in the crate library.

use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser;
use sonovia_cli::cli::{Cli, Command, TtsArgs};
use sonovia_cli::config::{self, TtsJob, TtsSettings};
use sonovia_cli::{exit, runner};
use sonovia_domain::{TtsEngine, TtsError, TtsResult};
use sonovia_tts::{EdgeTtsEngine, RetryingEngine};

#[tokio::main]
async fn main() -> ExitCode {
    init_tracing();
    let cli = Cli::parse();
    match cli.command {
        Command::Tts(args) => run_tts(args).await,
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

fn build_engine(settings: &TtsSettings) -> TtsResult<Arc<dyn TtsEngine>> {
    let edge = EdgeTtsEngine::new(settings.edge_config())?;
    let retrying = RetryingEngine::new(edge, settings.retry_config())?;
    Ok(Arc::new(retrying))
}

fn fail(error: &TtsError) -> ExitCode {
    eprintln!("error [{}]: {error}", error.code());
    ExitCode::from(exit::code_for(error))
}

fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn"));
    // Logs must never share stdout with the MP3 bytes.
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(filter)
        .try_init();
}
