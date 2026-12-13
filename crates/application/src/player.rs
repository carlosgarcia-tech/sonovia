//! Playlist construction and resume marks for the desktop player.
//!
//! The player reads the manifest produced by [`crate::assemble_book`] and
//! turns it into tracks with an absolute file path and the saved resume point.
//! Manifest file names come from disk, so they are validated before being
//! joined to the output directory: a tampered manifest must not escape it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sonovia_domain::{
    AudiobookStore, BookRecord, ChapterMeta, FragmentState, LibraryStore, PlaybackPosition,
    PlaybackStore, RenderProfile, StoreError,
};

use crate::{AssemblyManifest, MANIFEST_FILE};

/// State of a chapter's synthesis work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChapterState {
    /// No fragments have been persisted yet.
    Empty,
    /// Some fragments are pending or failed.
    Partial,
    /// Every fragment is validated.
    Ready,
}

/// One chapter plus its optional assembled track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChapterView {
    /// One-based chapter index.
    pub index: usize,
    /// Stable parser key.
    pub id: String,
    /// Human-readable title.
    pub title: String,
    /// One-based nesting level.
    pub level: u8,
    /// Total persisted fragments.
    pub fragments_total: usize,
    /// Validated fragments.
    pub fragments_validated: usize,
    /// Aggregated synthesis state.
    pub state: ChapterState,
    /// Engine and voices that produced the chapter audio, when recorded.
    pub profile: Option<ChapterProfile>,
    /// Assembled file, when the chapter is in the manifest and exists.
    pub track: Option<ChapterTrack>,
}

/// Engine and voices recorded for one chapter.
///
/// The voices are optional because chapters rendered before schema v4 have no
/// record of the voice that produced their audio; their engine is Edge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChapterProfile {
    /// Engine that produced the audio: `edge` or `local`.
    pub engine: String,
    /// Voice used for Spanish fragments, when recorded.
    pub voice_es: Option<String>,
    /// Voice used for English fragments, when recorded.
    pub voice_en: Option<String>,
}

impl ChapterProfile {
    fn from_domain(profile: RenderProfile) -> Self {
        Self {
            engine: profile.engine.as_str().to_owned(),
            voice_es: profile.spanish_voice.map(|voice| voice.as_str().to_owned()),
            voice_en: profile.english_voice.map(|voice| voice.as_str().to_owned()),
        }
    }
}

/// One playable chapter file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChapterTrack {
    /// One-based chapter index.
    pub index: usize,
    /// Human-readable title.
    pub title: String,
    /// Absolute path of the MP3 file.
    pub file: String,
    /// Duration measured at assembly time.
    pub duration_ms: u64,
    /// Size of the file in bytes.
    pub bytes: u64,
    /// Saved resume point, when present.
    pub resume_ms: Option<u64>,
    /// Whether the file still exists on disk.
    pub available: bool,
}

/// Everything the library screen needs for one book.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookView {
    /// Absolute source path.
    pub path: String,
    /// Main title, when declared.
    pub title: Option<String>,
    /// Authors in declaration order.
    pub authors: Vec<String>,
    /// Primary language tag, when declared.
    pub language: Option<String>,
    /// Chapters in reading order.
    pub chapters: Vec<ChapterView>,
}

/// Failure while building a playlist or storing a resume mark.
#[derive(Debug, thiserror::Error)]
pub enum PlayerError {
    /// The source path was never rendered into the store.
    #[error("book {path} has not been rendered into this store")]
    BookNotRendered {
        /// Absolute path that was looked up.
        path: String,
    },

    /// The requested chapter does not belong to the book.
    #[error("chapter {index} was not found for book {book}")]
    ChapterNotFound {
        /// Book path, for logs.
        book: String,
        /// Requested one-based index.
        index: usize,
    },

    /// The manifest cannot be read or parsed.
    #[error("manifest error in {context}: {reason}")]
    Manifest {
        /// Operation that failed.
        context: &'static str,
        /// Underlying explanation.
        reason: String,
    },

    /// The manifest names a file outside the output directory or with an
    /// unexpected name.
    #[error("manifest file name {file:?} is not a safe chapter file")]
    UnsafeFile {
        /// Rejected value from the manifest.
        file: String,
    },

    /// The manifest belongs to another book.
    #[error("manifest was written for {found}, not for {expected}")]
    ManifestBook {
        /// Book path requested by the caller.
        expected: String,
        /// Book path recorded in the manifest.
        found: String,
    },

    /// Persistence failure.
    #[error(transparent)]
    Store(#[from] StoreError),

    /// Filesystem failure while reading the manifest or a track.
    #[error("player I/O error in {context}: {reason}")]
    Io {
        /// Operation that failed.
        context: &'static str,
        /// Underlying OS explanation.
        reason: String,
    },
}

impl PlayerError {
    /// Stable machine-readable code, suitable for logs and integrations.
    pub fn code(&self) -> &'static str {
        match self {
            Self::BookNotRendered { .. } => "E_PLAYER_NO_BOOK",
            Self::ChapterNotFound { .. } => "E_PLAYER_NO_CHAPTER",
            Self::Manifest { .. } => "E_PLAYER_MANIFEST",
            Self::UnsafeFile { .. } => "E_PLAYER_UNSAFE_FILE",
            Self::ManifestBook { .. } => "E_PLAYER_MANIFEST_BOOK",
            Self::Store(error) => error.code(),
            Self::Io { .. } => "E_PLAYER_IO",
        }
    }
}

/// Convenience alias used by the desktop shell.
pub type PlayerResult<T> = Result<T, PlayerError>;

/// Builds the view of every rendered book in the store.
///
/// Each book gets its own output directory under `output_root`, because a
/// single `manifest.json` describes exactly one book.
///
/// # Errors
///
/// Same as [`book_view`], plus [`PlayerError::Store`] when the book list cannot
/// be read.
pub fn library_view(
    library: &dyn LibraryStore,
    store: &dyn AudiobookStore,
    playback: &dyn PlaybackStore,
    output_root: &Path,
) -> PlayerResult<Vec<BookView>> {
    library
        .books()?
        .iter()
        .map(|book| {
            book_view(
                library,
                store,
                playback,
                &book.path,
                &book_output_dir(output_root, &book.path),
            )
        })
        .collect()
}

/// Derives a stable, filesystem-safe directory for one book.
///
/// The hash keeps two books with the same file name from sharing a manifest;
/// the readable prefix keeps the directory identifiable for the user.
pub fn book_output_dir(output_root: &Path, book_path: &str) -> PathBuf {
    let stem = Path::new(book_path)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mut slug = String::new();
    let mut pending_separator = false;
    for character in stem.chars() {
        if character.is_ascii_alphanumeric() {
            if pending_separator && !slug.is_empty() {
                slug.push('-');
            }
            pending_separator = false;
            slug.push(character);
        } else {
            pending_separator = true;
        }
        if slug.len() >= MAX_SLUG_CHARS {
            break;
        }
    }
    let slug = slug.trim_end_matches('-').to_owned();
    let slug = if slug.is_empty() {
        DEFAULT_SLUG.to_owned()
    } else {
        slug
    };
    output_root.join(format!("{slug}-{:016x}", fnv1a(book_path.as_bytes())))
}

const MAX_SLUG_CHARS: usize = 48;
const DEFAULT_SLUG: &str = "libro";

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Builds the library view for one rendered book.
///
/// The manifest is optional: before the first assembly every chapter has
/// `track: None`. A malformed manifest is reported instead of ignored.
///
/// # Errors
///
/// Returns [`PlayerError::BookNotRendered`] when the path is unknown,
/// [`PlayerError::Manifest`] when the manifest cannot be parsed and
/// [`PlayerError::Store`] when the database cannot be read.
pub fn book_view(
    library: &dyn LibraryStore,
    store: &dyn AudiobookStore,
    playback: &dyn PlaybackStore,
    book_path: &str,
    output_dir: &Path,
) -> PlayerResult<BookView> {
    let book_id = library
        .book_id(book_path)?
        .ok_or_else(|| PlayerError::BookNotRendered {
            path: book_path.to_owned(),
        })?;
    let book = library.book(book_id)?;
    let chapters = library.chapters(book_id)?;
    let manifest = read_manifest(output_dir)?;
    ensure_manifest_book(&book, manifest.as_ref())?;

    let mut views = Vec::with_capacity(chapters.len());
    for chapter in chapters {
        views.push(chapter_view(
            store,
            playback,
            &chapter,
            manifest.as_ref(),
            output_dir,
        )?);
    }
    Ok(BookView {
        path: book.path,
        title: book.title,
        authors: book.authors,
        language: book.language,
        chapters: views,
    })
}

/// Reads and validates the assembly manifest, if it exists.
///
/// # Errors
///
/// Returns [`PlayerError::Manifest`] when the file exists but is not valid
/// JSON, and [`PlayerError::Io`] when it cannot be read.
pub fn read_manifest(output_dir: &Path) -> PlayerResult<Option<AssemblyManifest>> {
    let path = output_dir.join(MANIFEST_FILE);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(PlayerError::Io {
                context: "read manifest",
                reason: error.to_string(),
            })
        }
    };
    let manifest = serde_json::from_slice(&bytes).map_err(|error| PlayerError::Manifest {
        context: "parse manifest",
        reason: error.to_string(),
    })?;
    Ok(Some(manifest))
}

/// Resolves the absolute file of a manifest entry, rejecting traversal.
///
/// # Errors
///
/// Returns [`PlayerError::UnsafeFile`] for names with separators or unexpected
/// characters and [`PlayerError::Io`] when the path cannot be normalized.
pub fn track_path(output_dir: &Path, file: &str) -> PlayerResult<PathBuf> {
    if !is_safe_file_name(file) {
        return Err(PlayerError::UnsafeFile {
            file: file.to_owned(),
        });
    }
    Ok(output_dir.join(file))
}

/// Saves the resume point of a chapter.
///
/// # Errors
///
/// Returns [`PlayerError::BookNotRendered`] or
/// [`PlayerError::ChapterNotFound`] when the identities do not resolve, and
/// [`PlayerError::Store`] when the mark cannot be written.
pub fn save_position(
    library: &dyn LibraryStore,
    playback: &dyn PlaybackStore,
    book_path: &str,
    chapter_index: usize,
    position_ms: u64,
) -> PlayerResult<()> {
    let chapter = resolve_chapter(library, book_path, chapter_index)?;
    playback.save_position(chapter.id, &PlaybackPosition { position_ms })?;
    Ok(())
}

/// Removes the resume point of a chapter.
///
/// # Errors
///
/// Same as [`save_position`].
pub fn clear_position(
    library: &dyn LibraryStore,
    playback: &dyn PlaybackStore,
    book_path: &str,
    chapter_index: usize,
) -> PlayerResult<()> {
    let chapter = resolve_chapter(library, book_path, chapter_index)?;
    playback.clear_position(chapter.id)?;
    Ok(())
}

fn resolve_chapter(
    library: &dyn LibraryStore,
    book_path: &str,
    chapter_index: usize,
) -> PlayerResult<ChapterMeta> {
    let book_id = library
        .book_id(book_path)?
        .ok_or_else(|| PlayerError::BookNotRendered {
            path: book_path.to_owned(),
        })?;
    library
        .chapter(book_id, chapter_index)?
        .ok_or_else(|| PlayerError::ChapterNotFound {
            book: book_path.to_owned(),
            index: chapter_index,
        })
}

fn chapter_view(
    store: &dyn AudiobookStore,
    playback: &dyn PlaybackStore,
    chapter: &ChapterMeta,
    manifest: Option<&AssemblyManifest>,
    output_dir: &Path,
) -> PlayerResult<ChapterView> {
    let fragments = store.fragments(chapter.id)?;
    let validated = fragments
        .iter()
        .filter(|fragment| fragment.state == FragmentState::Validated)
        .count();
    let profile = store
        .chapter_profile(chapter.id)?
        .map(ChapterProfile::from_domain);
    let track = manifest
        .and_then(|manifest| {
            manifest
                .chapters
                .iter()
                .find(|item| item.index == chapter.index)
        })
        .map(|item| track_for(playback, chapter, item, output_dir))
        .transpose()?;
    Ok(ChapterView {
        index: chapter.index,
        id: chapter.parser_id.clone(),
        title: chapter.title.clone(),
        level: chapter.level,
        fragments_total: fragments.len(),
        fragments_validated: validated,
        state: chapter_state(fragments.len(), validated),
        profile,
        track,
    })
}

fn track_for(
    playback: &dyn PlaybackStore,
    chapter: &ChapterMeta,
    item: &crate::ManifestChapter,
    output_dir: &Path,
) -> PlayerResult<ChapterTrack> {
    let path = track_path(output_dir, &item.file)?;
    Ok(ChapterTrack {
        index: chapter.index,
        title: chapter.title.clone(),
        file: path.to_string_lossy().into_owned(),
        duration_ms: item.measured_ms,
        bytes: item.bytes,
        resume_ms: playback
            .position(chapter.id)?
            .map(|position| position.position_ms),
        available: path.is_file(),
    })
}

fn chapter_state(total: usize, validated: usize) -> ChapterState {
    if total == 0 {
        ChapterState::Empty
    } else if validated == total {
        ChapterState::Ready
    } else {
        ChapterState::Partial
    }
}

fn ensure_manifest_book(
    book: &BookRecord,
    manifest: Option<&AssemblyManifest>,
) -> PlayerResult<()> {
    let Some(manifest) = manifest else {
        return Ok(());
    };
    if manifest.book.path == book.path {
        return Ok(());
    }
    Err(PlayerError::ManifestBook {
        expected: book.path.clone(),
        found: manifest.book.path.clone(),
    })
}

fn is_safe_file_name(file: &str) -> bool {
    !file.is_empty()
        && !file.starts_with('.')
        && file.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_')
        })
        && file.to_ascii_lowercase().ends_with(".mp3")
}
