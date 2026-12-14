//! IPC commands exposed to the webview.
//!
//! Every command validates its input and delegates to `sonovia-application`.
//! The shell contains no synthesis, assembly or persistence rules of its own.

use std::path::{Path, PathBuf};

use serde::Serialize;
use sonovia_application::{
    add_pending_chapters, assemble_book as run_assembly, book_output_dir, inspect_document,
    library_view as build_library, render_document_chapter as run_render, save_position,
    AssemblyJob, AssemblyManifest, BookView, DocumentRenderJob, RenderConfig, RenderMode,
    DEFAULT_TOLERANCE_MS,
};
use sonovia_audio::Mp3Assembler;
use sonovia_domain::{AudiobookStore, EngineChoice, LibraryStore, RenderProfile};
use sonovia_models::{ModelProgress, ModelStatus};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::error::CommandError;
use crate::state::AppState;

/// One chapter offered by the import dialog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChapterOption {
    /// One-based index used by `render_chapter`.
    pub index: usize,
    /// Title shown in the list.
    pub title: String,
    /// Nesting level in the table of contents.
    pub level: u8,
}

/// Outline of a book that has not been rendered yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DocumentInfo {
    /// Absolute path of the selected file.
    pub path: String,
    /// Main title, when the document declares one.
    pub title: Option<String>,
    /// Authors in declaration order.
    pub authors: Vec<String>,
    /// Detected format label.
    pub format: String,
    /// Chapters in reading order.
    pub chapters: Vec<ChapterOption>,
}

/// Counters returned after rendering one chapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderSummary {
    /// Total fragments in the chapter.
    pub fragments: usize,
    /// Fragments already validated when the run started.
    pub already_validated: usize,
    /// Fragments validated during this run.
    pub newly_validated: usize,
    /// Fragments still failed after the run.
    pub failed: usize,
}

/// Result of assembling a book.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AssemblySummary {
    /// Chapters written as MP3 files.
    pub chapters: usize,
    /// Chapters skipped because they were not fully validated.
    pub skipped: usize,
    /// Directory that contains the MP3 files and the manifest.
    pub output_dir: String,
}

/// Lists every book already rendered into the store.
///
/// # Errors
///
/// Returns [`CommandError`] when the database or a manifest cannot be read.
#[tauri::command]
pub fn list_library(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<BookView>, CommandError> {
    let books = build_library(
        state.store.as_ref(),
        state.store.as_ref(),
        state.store.as_ref(),
        &state.output_root,
    )?;
    allow_tracks(&app, &books);
    Ok(books)
}

/// Reads the outline of an EPUB or PDF file.
///
/// # Errors
///
/// Returns [`CommandError`] when the file is missing, unsupported or malformed.
#[tauri::command]
pub fn inspect_book(path: String) -> Result<DocumentInfo, CommandError> {
    let path = canonical_file(&path)?;
    let outline = inspect_document(&path)?;
    Ok(DocumentInfo {
        path: path.to_string_lossy().into_owned(),
        title: outline.metadata.title,
        authors: outline.metadata.authors,
        format: outline.format.as_str().to_owned(),
        chapters: outline
            .chapters
            .into_iter()
            .map(|chapter| ChapterOption {
                index: chapter.index,
                title: chapter.title,
                level: chapter.level,
            })
            .collect(),
    })
}

/// Renders one chapter of a document into persisted fragments.
///
/// `mode` decides what to do when the chapter already holds audio from another
/// voice: `current` (the default) fails with `E_RENDER_PROFILE`, `finish` uses
/// the engine and voices the chapter started with, and `restart` deletes this
/// chapter's audio and renders it again with the current voice.
///
/// # Errors
///
/// Returns [`CommandError`] when the mode is unknown, the document cannot be
/// read, the engine fails or the store rejects the write. Finishing a local
/// chapter without its models returns `E_LOCAL_MODEL`.
#[tauri::command]
pub async fn render_chapter(
    book_path: String,
    chapter: usize,
    mode: Option<String>,
    state: State<'_, AppState>,
) -> Result<RenderSummary, CommandError> {
    let mode = match mode.as_deref() {
        None => RenderMode::Current,
        Some(value) => RenderMode::parse(value).ok_or_else(|| {
            CommandError::new(
                "E_CONFIG",
                format!("unknown render mode {value:?}; expected `current`, `finish` or `restart`"),
            )
        })?,
    };
    let _reservation = state.begin_render()?;
    let path = canonical_file(&book_path)?;
    let store = state.audiobook_store();
    let synthesizer = match mode {
        RenderMode::Finish => match stored_profile(&state, &path, chapter)? {
            Some(profile) => state.synthesizer_for(profile.engine)?,
            None => state.synthesizer()?,
        },
        RenderMode::Current | RenderMode::Restart => state.synthesizer()?,
    };
    let config = RenderConfig::default();
    let outcome = run_render(DocumentRenderJob {
        store,
        synthesizer,
        path: &path,
        chapter,
        config: &config,
        mode,
    })
    .await
    .map_err(CommandError::from)?;
    Ok(RenderSummary {
        fragments: outcome.report.fragments,
        already_validated: outcome.report.already_validated,
        newly_validated: outcome.report.newly_validated,
        failed: outcome.report.failed,
    })
}

/// Engine new renders will use: `edge` or `local`.
#[tauri::command]
pub fn engine_setting(state: State<'_, AppState>) -> String {
    state.engine().as_str().to_owned()
}

/// Switches the engine for new renders and remembers it between sessions.
///
/// Chapters already rendered keep their audio; a chapter left incomplete by
/// the previous engine is reported by `render_chapter` with
/// `E_RENDER_PROFILE`, so the user decides what to do instead of mixing voices.
///
/// # Errors
///
/// Returns [`CommandError`] when the engine name is unknown, this build cannot
/// provide it or the choice cannot be persisted.
#[tauri::command]
pub fn set_engine_setting(engine: String, state: State<'_, AppState>) -> Result<(), CommandError> {
    let engine = EngineChoice::parse(&engine).ok_or_else(|| {
        CommandError::new(
            "E_CONFIG",
            format!("unknown engine {engine:?}; expected `edge` or `local`"),
        )
    })?;
    state.set_engine(engine)
}

/// Reports which offline voice models are missing and how much they weigh.
#[tauri::command]
pub fn model_status(state: State<'_, AppState>) -> ModelStatus {
    state.model_status()
}

/// Downloads, verifies and installs the missing offline voices.
///
/// Progress is streamed through `on_progress`, so the webview can show the
/// size, the current phase and a cancel button without polling. The blocking
/// transfer runs on a worker thread; the command resolves when both voices are
/// installed or the run fails.
///
/// # Errors
///
/// Returns `E_MODEL_BUSY` when another download is running, and the
/// `sonovia-models` code (`E_MODEL_NETWORK`, `E_MODEL_CHECKSUM`,
/// `E_MODEL_ARCHIVE`, `E_MODEL_CANCELLED`) when the run cannot finish.
#[tauri::command]
pub async fn download_models(
    app: AppHandle,
    on_progress: Channel<ModelProgress>,
) -> Result<ModelStatus, CommandError> {
    let control = {
        let state = app.state::<AppState>();
        state.begin_download()?
    };
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        state.install_models(control.as_ref(), |progress| {
            // A closed window only drops the progress, never the download.
            let _ = on_progress.send(progress);
        })
    })
    .await
    .map_err(|error| {
        CommandError::new(
            "E_MODEL_IO",
            format!("the model download task failed: {error}"),
        )
    })??;
    Ok(app.state::<AppState>().model_status())
}

/// Asks the running model download to stop after the current chunk.
///
/// The download command then resolves with `E_MODEL_CANCELLED` and removes
/// every partial file, so no incomplete voice stays on disk.
#[tauri::command]
pub fn cancel_model_download(state: State<'_, AppState>) {
    state.cancel_download();
}

/// Assembles every fully validated chapter into MP3 files.
///
/// # Errors
///
/// Returns [`CommandError`] when the book was never rendered, the output
/// directory cannot be created or a fragment is not a valid MP3.
#[tauri::command]
pub async fn assemble_book(
    book_path: String,
    state: State<'_, AppState>,
) -> Result<AssemblySummary, CommandError> {
    let path = canonical_file(&book_path)?;
    let book_path = path.to_string_lossy().into_owned();
    let output_dir = book_output_dir(&state.output_root, &book_path);
    std::fs::create_dir_all(&output_dir)
        .map_err(|error| CommandError::io("create output directory", error))?;
    let assembler = Mp3Assembler::new();
    let manifest: AssemblyManifest = run_assembly(AssemblyJob {
        library: state.store.as_ref(),
        store: state.store.as_ref(),
        assembler: &assembler,
        book_path: &book_path,
        output_dir: &output_dir,
        tolerance_ms: DEFAULT_TOLERANCE_MS,
    })
    .await?;
    Ok(AssemblySummary {
        chapters: manifest.chapters.len(),
        skipped: manifest.skipped.len(),
        output_dir: output_dir.to_string_lossy().into_owned(),
    })
}

/// Returns the current view of one rendered book, including the chapters of
/// the source document that have not been rendered yet.
///
/// # Errors
///
/// Returns [`CommandError`] when the book is absent from the store or a
/// manifest is malformed. A source document that cannot be read only logs a
/// warning: the rendered chapters are still returned.
#[tauri::command]
pub async fn load_book(
    app: AppHandle,
    book_path: String,
    state: State<'_, AppState>,
) -> Result<BookView, CommandError> {
    let output_dir = book_output_dir(&state.output_root, &book_path);
    let mut view = sonovia_application::book_view(
        state.store.as_ref(),
        state.store.as_ref(),
        state.store.as_ref(),
        &book_path,
        &output_dir,
    )?;
    // The store only knows rendered chapters; the source file lists them all.
    // A moved or deleted file must not hide the audio that already exists.
    match inspect_document(&book_path) {
        Ok(outline) => add_pending_chapters(&mut view, &outline.chapters),
        Err(error) => tracing::warn!(%error, "cannot list pending chapters"),
    }
    allow_tracks(&app, std::slice::from_ref(&view));
    Ok(view)
}

/// Saves the resume point of a chapter.
///
/// # Errors
///
/// Returns [`CommandError`] when the book or chapter does not exist.
#[tauri::command]
pub fn save_resume(
    book_path: String,
    chapter: usize,
    position_ms: u64,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    save_position(
        state.store.as_ref(),
        state.store.as_ref(),
        &book_path,
        chapter,
        position_ms,
    )?;
    Ok(())
}

/// Removes the resume point of a chapter.
///
/// # Errors
///
/// Returns [`CommandError`] when the book or chapter does not exist.
#[tauri::command]
pub fn clear_resume(
    book_path: String,
    chapter: usize,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    sonovia_application::clear_position(
        state.store.as_ref(),
        state.store.as_ref(),
        &book_path,
        chapter,
    )?;
    Ok(())
}

fn allow_tracks(app: &AppHandle, books: &[BookView]) {
    let scope = app.asset_protocol_scope();
    for book in books {
        for chapter in &book.chapters {
            let Some(track) = &chapter.track else {
                continue;
            };
            if !track.available {
                continue;
            }
            // A missing file is reported by `available`; scope failures only
            // cost playback, so they are logged instead of aborting the view.
            if let Err(error) = scope.allow_file(&track.file) {
                tracing::warn!(file = %track.file, %error, "cannot allow track in asset scope");
            }
        }
    }
}

fn canonical_file(path: &str) -> Result<PathBuf, CommandError> {
    let canonical = sonovia_application::paths::canonicalize(Path::new(path))
        .map_err(|error| CommandError::io("open book", error))?;
    if !canonical.is_file() {
        return Err(CommandError::new(
            "E_DOC_FORMAT",
            format!("{} is not a regular file", canonical.display()),
        ));
    }
    Ok(canonical)
}

/// Profile a chapter is already bound to, when the book is in the store.
///
/// A book that was never rendered has no chapter to finish, so `None` lets the
/// caller fall back to the current engine instead of inventing a profile.
fn stored_profile(
    state: &AppState,
    path: &Path,
    chapter_index: usize,
) -> Result<Option<RenderProfile>, CommandError> {
    let path = path.to_string_lossy();
    let Some(book_id) = state.store.book_id(path.as_ref())? else {
        return Ok(None);
    };
    let Some(chapter) = state.store.chapter(book_id, chapter_index)? else {
        return Ok(None);
    };
    Ok(state.store.chapter_profile(chapter.id)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_a_missing_file_before_parsing() {
        let directory = tempfile::tempdir().expect("temp dir");
        let missing = directory.path().join("missing.epub");
        let error = canonical_file(&missing.to_string_lossy()).expect_err("missing");
        assert_eq!(error.code, "E_IO");
    }

    #[test]
    fn rejects_a_directory() {
        let directory = tempfile::tempdir().expect("temp dir");
        let error = canonical_file(&directory.path().to_string_lossy()).expect_err("directory");
        assert_eq!(error.code, "E_DOC_FORMAT");
    }
}
