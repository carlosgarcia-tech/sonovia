//! Assembles rendered chapters into independent MP3 files plus a manifest.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sonovia_domain::{
    AudioAssembler, AudioError, AudioFragment, AudiobookStore, BookRecord, ChapterMeta,
    FragmentRecord, FragmentState, LibraryStore, StoreError,
};

/// Version of the `manifest.json` contract.
pub const MANIFEST_SCHEMA_VERSION: u32 = 1;
/// Default allowed difference between expected and measured duration.
pub const DEFAULT_TOLERANCE_MS: u64 = 1_000;
/// Manifest file written next to the chapter MP3 files.
pub const MANIFEST_FILE: &str = "manifest.json";

/// Inputs of one assembly run.
pub struct AssemblyJob<'a> {
    /// Read-side book and chapter queries.
    pub library: &'a dyn LibraryStore,
    /// Fragment and audio storage.
    pub store: &'a dyn AudiobookStore,
    /// Concatenation backend.
    pub assembler: &'a dyn AudioAssembler,
    /// Absolute path used when the book was rendered.
    pub book_path: &'a str,
    /// Directory that receives the MP3 files and the manifest.
    pub output_dir: &'a Path,
    /// Allowed difference between expected and measured duration.
    pub tolerance_ms: u64,
}

/// Manifest written after a successful run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssemblyManifest {
    /// Schema version, so consumers can evolve safely.
    pub schema_version: u32,
    /// Book that was assembled.
    pub book: ManifestBook,
    /// Chapters written as files.
    pub chapters: Vec<ManifestChapter>,
    /// Chapters that could not be assembled, with the reason.
    pub skipped: Vec<SkippedChapter>,
    /// Tolerance used for the duration check.
    pub tolerance_ms: u64,
}

/// Book block of the manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestBook {
    /// Absolute source path.
    pub path: String,
    /// Main title, when declared.
    pub title: Option<String>,
    /// Authors in declaration order.
    pub authors: Vec<String>,
    /// Primary language tag, when declared.
    pub language: Option<String>,
}

/// One assembled chapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestChapter {
    /// One-based chapter index.
    pub index: usize,
    /// Stable parser key.
    pub id: String,
    /// Human-readable title.
    pub title: String,
    /// File name relative to the manifest.
    pub file: String,
    /// Number of fragments concatenated.
    pub fragments: usize,
    /// Sum of fragment durations, when every fragment reported one.
    pub expected_ms: Option<u64>,
    /// Duration measured from the produced file.
    pub measured_ms: u64,
    /// Measured minus expected, when expected is known.
    pub delta_ms: Option<i64>,
    /// Whether the duration stayed within the configured tolerance.
    pub within_tolerance: Option<bool>,
    /// Size of the produced file.
    pub bytes: u64,
}

/// One chapter left out of the manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkippedChapter {
    /// One-based chapter index.
    pub index: usize,
    /// Stable parser key.
    pub id: String,
    /// Human-readable title.
    pub title: String,
    /// Why it was skipped.
    pub reason: String,
}

/// Failure that aborts an assembly run.
#[derive(Debug, thiserror::Error)]
pub enum AssemblyError {
    /// The source path was never rendered into the store.
    #[error("book {path} has not been rendered into this store")]
    BookNotRendered {
        /// Absolute path that was looked up.
        path: String,
    },

    /// The stored book has no chapters.
    #[error("book {book} has no chapters to assemble")]
    NoChapters {
        /// Book path, for logs.
        book: String,
    },

    /// Persistence failure.
    #[error(transparent)]
    Store(#[from] StoreError),

    /// Audio backend failure.
    #[error(transparent)]
    Audio(#[from] AudioError),

    /// Manifest or directory cannot be written.
    #[error("assembly I/O error in {context}: {reason}")]
    Io {
        /// Operation that failed.
        context: &'static str,
        /// Underlying OS explanation.
        reason: String,
    },
}

impl AssemblyError {
    /// Stable machine-readable code, suitable for logs and integrations.
    pub fn code(&self) -> &'static str {
        match self {
            Self::BookNotRendered { .. } => "E_ASSEMBLY_NO_BOOK",
            Self::NoChapters { .. } => "E_ASSEMBLY_NO_CHAPTERS",
            Self::Store(error) => error.code(),
            Self::Audio(error) => error.code(),
            Self::Io { .. } => "E_ASSEMBLY_IO",
        }
    }
}

/// Assembles every fully validated chapter of a rendered book.
///
/// Chapters with pending or failed fragments are skipped and reported instead
/// of failing the whole run. The manifest is written even when every chapter
/// is skipped.
///
/// # Errors
///
/// Returns [`AssemblyError::BookNotRendered`] when the path is absent from the
/// store, [`AssemblyError::NoChapters`] when the book has no chapters, and
/// typed storage, audio or I/O errors for the underlying operations.
pub async fn assemble_book(job: AssemblyJob<'_>) -> Result<AssemblyManifest, AssemblyError> {
    let book_id =
        job.library
            .book_id(job.book_path)?
            .ok_or_else(|| AssemblyError::BookNotRendered {
                path: job.book_path.to_owned(),
            })?;
    let book = job.library.book(book_id)?;
    let chapters = job.library.chapters(book_id)?;
    if chapters.is_empty() {
        return Err(AssemblyError::NoChapters {
            book: book.path.clone(),
        });
    }
    tokio::fs::create_dir_all(job.output_dir)
        .await
        .map_err(|error| io_error("create output directory", error))?;

    let mut manifest = AssemblyManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        book: manifest_book(&book),
        chapters: Vec::new(),
        skipped: Vec::new(),
        tolerance_ms: job.tolerance_ms,
    };
    for chapter in chapters {
        match assemble_chapter(&job, &chapter).await? {
            ChapterOutcome::Assembled(chapter) => manifest.chapters.push(chapter),
            ChapterOutcome::Skipped(chapter) => manifest.skipped.push(chapter),
        }
    }
    write_manifest(job.output_dir, &manifest).await?;
    Ok(manifest)
}

enum ChapterOutcome {
    Assembled(ManifestChapter),
    Skipped(SkippedChapter),
}

async fn assemble_chapter(
    job: &AssemblyJob<'_>,
    chapter: &ChapterMeta,
) -> Result<ChapterOutcome, AssemblyError> {
    let readiness = read_chapter_audio(job.store, chapter)?;
    let (fragments, expected_ms, count) = match readiness {
        Readiness::Ready {
            fragments,
            expected_ms,
            count,
        } => (fragments, expected_ms, count),
        Readiness::Skip(reason) => {
            return Ok(ChapterOutcome::Skipped(SkippedChapter {
                index: chapter.index,
                id: chapter.parser_id.clone(),
                title: chapter.title.clone(),
                reason,
            }))
        }
    };

    let file = format!("chapter-{:04}.mp3", chapter.index);
    let assembled = job
        .assembler
        .assemble(&fragments, &job.output_dir.join(&file))
        .await?;
    let delta_ms = expected_ms.map(|expected| signed_delta(assembled.duration_ms, expected));
    let within_tolerance =
        expected_ms.map(|expected| assembled.duration_ms.abs_diff(expected) <= job.tolerance_ms);
    Ok(ChapterOutcome::Assembled(ManifestChapter {
        index: chapter.index,
        id: chapter.parser_id.clone(),
        title: chapter.title.clone(),
        file,
        fragments: count,
        expected_ms,
        measured_ms: assembled.duration_ms,
        delta_ms,
        within_tolerance,
        bytes: assembled.bytes,
    }))
}

enum Readiness {
    Ready {
        fragments: Vec<AudioFragment>,
        expected_ms: Option<u64>,
        count: usize,
    },
    Skip(String),
}

fn read_chapter_audio(
    store: &dyn AudiobookStore,
    chapter: &ChapterMeta,
) -> Result<Readiness, StoreError> {
    let records = store.fragments(chapter.id)?;
    if records.is_empty() {
        return Ok(Readiness::Skip(
            "the chapter has no rendered fragments".to_owned(),
        ));
    }
    let pending = records
        .iter()
        .filter(|fragment| fragment.state != FragmentState::Validated)
        .count();
    if pending > 0 {
        return Ok(Readiness::Skip(format!(
            "{pending} fragment(s) are not validated"
        )));
    }
    let Some(fragments) = collect_audio(store, &records)? else {
        return Ok(Readiness::Skip(
            "a validated fragment has no persisted audio".to_owned(),
        ));
    };
    Ok(Readiness::Ready {
        fragments,
        expected_ms: expected_duration(&records),
        count: records.len(),
    })
}

fn collect_audio(
    store: &dyn AudiobookStore,
    records: &[FragmentRecord],
) -> Result<Option<Vec<AudioFragment>>, StoreError> {
    let mut fragments = Vec::with_capacity(records.len());
    for record in records {
        match store.audio(record.id)? {
            Some(audio) if !audio.is_empty() => fragments.push(AudioFragment {
                index: record.index,
                audio,
            }),
            _ => return Ok(None),
        }
    }
    Ok(Some(fragments))
}

fn expected_duration(records: &[FragmentRecord]) -> Option<u64> {
    records
        .iter()
        .map(|record| record.duration_ms)
        .try_fold(0u64, |total, duration| total.checked_add(duration?))
}

fn signed_delta(measured: u64, expected: u64) -> i64 {
    let measured = i64::try_from(measured).unwrap_or(i64::MAX);
    let expected = i64::try_from(expected).unwrap_or(i64::MAX);
    measured.saturating_sub(expected)
}

fn manifest_book(book: &BookRecord) -> ManifestBook {
    ManifestBook {
        path: book.path.clone(),
        title: book.title.clone(),
        authors: book.authors.clone(),
        language: book.language.clone(),
    }
}

async fn write_manifest(
    output_dir: &Path,
    manifest: &AssemblyManifest,
) -> Result<(), AssemblyError> {
    let mut json = serde_json::to_vec_pretty(manifest).map_err(|error| AssemblyError::Io {
        context: "serialize manifest",
        reason: error.to_string(),
    })?;
    json.push(b'\n');
    tokio::fs::write(output_dir.join(MANIFEST_FILE), json)
        .await
        .map_err(|error| io_error("write manifest", error))
}

fn io_error(context: &'static str, error: std::io::Error) -> AssemblyError {
    AssemblyError::Io {
        context,
        reason: error.to_string(),
    }
}

/// Convenience alias for callers that build manifest paths.
pub fn manifest_path(output_dir: &Path) -> PathBuf {
    output_dir.join(MANIFEST_FILE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_stable() {
        assert_eq!(
            AssemblyError::BookNotRendered {
                path: "book.epub".to_owned()
            }
            .code(),
            "E_ASSEMBLY_NO_BOOK"
        );
        assert_eq!(
            AssemblyError::NoChapters {
                book: "book.epub".to_owned()
            }
            .code(),
            "E_ASSEMBLY_NO_CHAPTERS"
        );
        assert_eq!(
            AssemblyError::Io {
                context: "write",
                reason: "denied".to_owned()
            }
            .code(),
            "E_ASSEMBLY_IO"
        );
    }

    #[test]
    fn signed_delta_keeps_direction() {
        assert_eq!(signed_delta(1_200, 1_000), 200);
        assert_eq!(signed_delta(800, 1_000), -200);
        assert_eq!(signed_delta(1_000, 1_000), 0);
    }
}
