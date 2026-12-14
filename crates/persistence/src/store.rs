//! SQLite implementation of [`AudiobookStore`].
//!
//! One connection behind a mutex is enough: SQLite serializes writers anyway,
//! and the renderer's concurrency lives in the network calls, not in the
//! database. Every multi-statement operation runs inside a transaction.

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use rusqlite::{params, Connection, OptionalExtension};
use sonovia_domain::{
    AudiobookStore, BookId, BookRecord, ChapterId, ChapterRecord, EngineChoice, FragmentId,
    FragmentRecord, RenderProfile, RenderStamp, StoreError, StoreResult, VoiceId,
};

use crate::row::{raw_fragment, to_i64, u64_to_i64};
use crate::schema;

/// File or in-memory SQLite store.
pub struct SqliteStore {
    connection: Mutex<Connection>,
}

impl SqliteStore {
    /// Opens a database file, creating it and its parent directories.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] when the file cannot be opened, the schema is
    /// newer than this build, or the schema cannot be created.
    pub fn open(path: impl AsRef<Path>) -> StoreResult<Self> {
        Ok(Self {
            connection: Mutex::new(schema::open_file(path.as_ref())?),
        })
    }

    /// Opens a private in-memory database.
    ///
    /// # Errors
    ///
    /// Returns [`StoreError`] when the schema cannot be created.
    pub fn open_in_memory() -> StoreResult<Self> {
        Ok(Self {
            connection: Mutex::new(schema::open_memory()?),
        })
    }

    pub(crate) fn connection(&self) -> StoreResult<MutexGuard<'_, Connection>> {
        self.connection.lock().map_err(|_| StoreError::Storage {
            context: "lock store",
            reason: "mutex was poisoned by a previous panic".to_owned(),
        })
    }
}

impl AudiobookStore for SqliteStore {
    fn upsert_book(&self, book: &BookRecord) -> StoreResult<BookId> {
        let authors = encode_authors(&book.authors)?;
        let mut connection = self.connection()?;
        let transaction = connection
            .transaction()
            .map_err(|error| schema::storage("begin book transaction", error))?;
        transaction
            .execute(
                "INSERT INTO books (path, format, title, authors, language, publisher)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(path) DO UPDATE SET
                     format = excluded.format,
                     title = excluded.title,
                     authors = excluded.authors,
                     language = excluded.language,
                     publisher = excluded.publisher,
                     updated_at = datetime('now')",
                params![
                    &book.path,
                    book.format.as_str(),
                    book.title.as_deref(),
                    authors,
                    book.language.as_deref(),
                    book.publisher.as_deref(),
                ],
            )
            .map_err(|error| schema::storage("upsert book", error))?;
        let id = transaction
            .query_row(
                "SELECT id FROM books WHERE path = ?1",
                [&book.path],
                |row| row.get(0),
            )
            .map_err(|error| schema::storage("read book id", error))?;
        transaction
            .commit()
            .map_err(|error| schema::storage("commit book", error))?;
        Ok(BookId::new(id))
    }

    fn upsert_chapter(&self, book: BookId, chapter: &ChapterRecord) -> StoreResult<ChapterId> {
        let index = to_i64("chapter index", chapter.index)?;
        let mut connection = self.connection()?;
        let transaction = connection
            .transaction()
            .map_err(|error| schema::storage("begin chapter transaction", error))?;
        let existing: Option<(i64, String)> = transaction
            .query_row(
                "SELECT id, text FROM chapters WHERE book_id = ?1 AND chapter_index = ?2",
                params![book.get(), index],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|error| schema::storage("read chapter", error))?;

        let id = match existing {
            Some((id, stored_text)) => {
                if stored_text != chapter.text {
                    // The source changed: old fragments would describe text
                    // that no longer exists, so their audio must not be reused.
                    transaction
                        .execute("DELETE FROM fragments WHERE chapter_id = ?1", [id])
                        .map_err(|error| schema::storage("invalidate fragments", error))?;
                }
                transaction
                    .execute(
                        "UPDATE chapters
                         SET parser_id = ?2, title = ?3, level = ?4, text = ?5,
                             updated_at = datetime('now')
                         WHERE id = ?1",
                        params![
                            id,
                            &chapter.parser_id,
                            &chapter.title,
                            i64::from(chapter.level),
                            &chapter.text,
                        ],
                    )
                    .map_err(|error| schema::storage("update chapter", error))?;
                id
            }
            None => {
                transaction
                    .execute(
                        "INSERT INTO chapters
                             (book_id, chapter_index, parser_id, title, level, text)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        params![
                            book.get(),
                            index,
                            &chapter.parser_id,
                            &chapter.title,
                            i64::from(chapter.level),
                            &chapter.text,
                        ],
                    )
                    .map_err(|error| schema::storage("insert chapter", error))?;
                transaction.last_insert_rowid()
            }
        };

        transaction
            .commit()
            .map_err(|error| schema::storage("commit chapter", error))?;
        Ok(ChapterId::new(id))
    }

    fn sync_fragments(
        &self,
        chapter: ChapterId,
        texts: &[String],
    ) -> StoreResult<Vec<FragmentRecord>> {
        let mut connection = self.connection()?;
        let transaction = connection
            .transaction()
            .map_err(|error| schema::storage("begin fragment transaction", error))?;
        let stored = stored_texts(&transaction, chapter)?;
        if !stored.is_empty() && !same_texts(&stored, texts) {
            // The caller changed the text without going through
            // `upsert_chapter`. Fragment indices no longer describe the same
            // source, so reusing their audio would be wrong.
            transaction
                .execute(
                    "DELETE FROM fragments WHERE chapter_id = ?1",
                    [chapter.get()],
                )
                .map_err(|error| schema::storage("invalidate changed fragments", error))?;
        }
        for (index, text) in texts.iter().enumerate() {
            transaction
                .execute(
                    "INSERT INTO fragments (chapter_id, fragment_index, text, state)
                     VALUES (?1, ?2, ?3, 'pending')
                     ON CONFLICT(chapter_id, fragment_index) DO NOTHING",
                    params![chapter.get(), to_i64("fragment index", index)?, text],
                )
                .map_err(|error| schema::storage("insert fragment", error))?;
        }
        transaction
            .commit()
            .map_err(|error| schema::storage("commit fragments", error))?;
        // Release the mutex before `fragments` locks it again; holding it
        // across the call would deadlock.
        drop(connection);
        self.fragments(chapter)
    }

    fn reset_interrupted(&self, chapter: ChapterId) -> StoreResult<usize> {
        let connection = self.connection()?;
        connection
            .execute(
                "UPDATE fragments
                 SET state = 'pending', updated_at = datetime('now')
                 WHERE chapter_id = ?1 AND state = 'synthesizing'",
                [chapter.get()],
            )
            .map_err(|error| schema::storage("reset interrupted fragments", error))
    }

    fn claim_fragment(&self, fragment: FragmentId, max_attempts: u32) -> StoreResult<bool> {
        let connection = self.connection()?;
        let updated = connection
            .execute(
                "UPDATE fragments
                 SET state = 'synthesizing', attempts = attempts + 1,
                     updated_at = datetime('now')
                 WHERE id = ?1
                   AND state IN ('pending', 'failed')
                   AND attempts < ?2",
                params![fragment.get(), i64::from(max_attempts)],
            )
            .map_err(|error| schema::storage("claim fragment", error))?;
        Ok(updated == 1)
    }

    fn mark_validated(
        &self,
        fragment: FragmentId,
        audio: &[u8],
        duration_ms: Option<u64>,
        stamp: &RenderStamp,
    ) -> StoreResult<()> {
        let duration = duration_ms
            .map(|value| u64_to_i64("duration", value))
            .transpose()?;
        let connection = self.connection()?;
        let updated = connection
            .execute(
                "UPDATE fragments
                 SET state = 'validated', audio = ?2, duration_ms = ?3,
                     engine = ?4, voice = ?5,
                     error = NULL, updated_at = datetime('now')
                 WHERE id = ?1",
                params![
                    fragment.get(),
                    audio,
                    duration,
                    stamp.engine.as_str(),
                    stamp.voice.as_str(),
                ],
            )
            .map_err(|error| schema::storage("mark fragment validated", error))?;
        require_fragment(updated, fragment)
    }

    fn mark_failed(&self, fragment: FragmentId, message: &str) -> StoreResult<()> {
        let connection = self.connection()?;
        let updated = connection
            .execute(
                "UPDATE fragments
                 SET state = 'failed', audio = NULL, duration_ms = NULL, error = ?2,
                     updated_at = datetime('now')
                 WHERE id = ?1",
                params![fragment.get(), message],
            )
            .map_err(|error| schema::storage("mark fragment failed", error))?;
        require_fragment(updated, fragment)
    }

    fn fragments(&self, chapter: ChapterId) -> StoreResult<Vec<FragmentRecord>> {
        let connection = self.connection()?;
        let mut statement = connection
            .prepare(
                "SELECT id, fragment_index, text, state, length(audio), duration_ms,
                        engine, voice, error, attempts
                 FROM fragments
                 WHERE chapter_id = ?1
                 ORDER BY fragment_index",
            )
            .map_err(|error| schema::storage("prepare fragment query", error))?;
        let rows = statement
            .query_map([chapter.get()], raw_fragment)
            .map_err(|error| schema::storage("query fragments", error))?;

        let mut fragments = Vec::new();
        for row in rows {
            fragments.push(
                row.map_err(|error| schema::storage("read fragment", error))?
                    .into_record()?,
            );
        }
        Ok(fragments)
    }

    fn audio(&self, fragment: FragmentId) -> StoreResult<Option<Vec<u8>>> {
        let connection = self.connection()?;
        let audio: Option<Option<Vec<u8>>> = connection
            .query_row(
                "SELECT audio FROM fragments WHERE id = ?1",
                [fragment.get()],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| schema::storage("read fragment audio", error))?;
        audio.ok_or(StoreError::NotFound {
            entity: "fragment",
            id: fragment.get(),
        })
    }

    fn chapter_profile(&self, chapter: ChapterId) -> StoreResult<Option<RenderProfile>> {
        let connection = self.connection()?;
        let row: Option<StoredProfile> = connection
            .query_row(
                "SELECT render_engine, render_voice_es, render_voice_en,
                        EXISTS(
                            SELECT 1 FROM fragments
                            WHERE chapter_id = ?1 AND state = 'validated'
                        )
                 FROM chapters WHERE id = ?1",
                [chapter.get()],
                |row| {
                    Ok(StoredProfile {
                        engine: row.get(0)?,
                        spanish: row.get(1)?,
                        english: row.get(2)?,
                        has_audio: row.get(3)?,
                    })
                },
            )
            .optional()
            .map_err(|error| schema::storage("read chapter profile", error))?;

        let Some(row) = row else {
            return Err(StoreError::NotFound {
                entity: "chapter",
                id: chapter.get(),
            });
        };
        row.into_profile()
    }

    fn set_chapter_profile(&self, chapter: ChapterId, profile: &RenderProfile) -> StoreResult<()> {
        let connection = self.connection()?;
        let updated = connection
            .execute(
                "UPDATE chapters
                 SET render_engine = ?2, render_voice_es = ?3, render_voice_en = ?4,
                     updated_at = datetime('now')
                 WHERE id = ?1",
                params![
                    chapter.get(),
                    profile.engine.as_str(),
                    profile.spanish_voice.as_ref().map(VoiceId::as_str),
                    profile.english_voice.as_ref().map(VoiceId::as_str),
                ],
            )
            .map_err(|error| schema::storage("write chapter profile", error))?;
        if updated == 0 {
            return Err(StoreError::NotFound {
                entity: "chapter",
                id: chapter.get(),
            });
        }
        Ok(())
    }

    fn reset_chapter(&self, chapter: ChapterId) -> StoreResult<()> {
        let mut connection = self.connection()?;
        let transaction = connection
            .transaction()
            .map_err(|error| schema::storage("begin chapter reset", error))?;
        let exists: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM chapters WHERE id = ?1)",
                [chapter.get()],
                |row| row.get(0),
            )
            .map_err(|error| schema::storage("read chapter for reset", error))?;
        if !exists {
            return Err(StoreError::NotFound {
                entity: "chapter",
                id: chapter.get(),
            });
        }
        transaction
            .execute(
                "DELETE FROM fragments WHERE chapter_id = ?1",
                [chapter.get()],
            )
            .map_err(|error| schema::storage("delete chapter fragments", error))?;
        transaction
            .execute(
                "UPDATE chapters
                 SET render_engine = NULL, render_voice_es = NULL, render_voice_en = NULL,
                     updated_at = datetime('now')
                 WHERE id = ?1",
                [chapter.get()],
            )
            .map_err(|error| schema::storage("clear chapter profile", error))?;
        transaction
            .execute(
                "DELETE FROM playback_positions WHERE chapter_id = ?1",
                [chapter.get()],
            )
            .map_err(|error| schema::storage("delete chapter playback mark", error))?;
        transaction
            .commit()
            .map_err(|error| schema::storage("commit chapter reset", error))?;
        Ok(())
    }
}

/// Converts a stored voice name into a validated identifier.
#[derive(Debug, Default)]
struct StoredProfile {
    engine: Option<String>,
    spanish: Option<String>,
    english: Option<String>,
    has_audio: bool,
}

impl StoredProfile {
    fn into_profile(self) -> StoreResult<Option<RenderProfile>> {
        let Some(engine) = self.engine else {
            // No render recorded: either nothing was ever generated, or the
            // audio predates schema v4 and therefore came from Edge.
            return Ok(self.has_audio.then(RenderProfile::legacy_edge));
        };
        let engine = EngineChoice::parse(&engine).ok_or_else(|| StoreError::Corrupt {
            context: "chapter render engine",
            reason: format!("unknown engine {engine:?}"),
        })?;
        Ok(Some(RenderProfile {
            engine,
            spanish_voice: parse_stored_voice(self.spanish)?,
            english_voice: parse_stored_voice(self.english)?,
        }))
    }
}

fn parse_stored_voice(value: Option<String>) -> StoreResult<Option<VoiceId>> {
    value
        .map(|value| {
            VoiceId::new(value.clone()).map_err(|error| StoreError::Corrupt {
                context: "chapter render voice",
                reason: format!("invalid voice {value:?}: {error}"),
            })
        })
        .transpose()
}

fn encode_authors(authors: &[String]) -> StoreResult<String> {
    serde_json::to_string(authors).map_err(|error| schema::storage("encode authors", error))
}

fn stored_texts(
    transaction: &rusqlite::Transaction<'_>,
    chapter: ChapterId,
) -> StoreResult<Vec<String>> {
    let mut statement = transaction
        .prepare("SELECT text FROM fragments WHERE chapter_id = ?1 ORDER BY fragment_index")
        .map_err(|error| schema::storage("prepare stored fragments", error))?;
    let rows = statement
        .query_map([chapter.get()], |row| row.get(0))
        .map_err(|error| schema::storage("query stored fragments", error))?;
    let mut texts = Vec::new();
    for row in rows {
        texts.push(row.map_err(|error| schema::storage("read stored fragment", error))?);
    }
    Ok(texts)
}

fn same_texts(stored: &[String], requested: &[String]) -> bool {
    stored.len() == requested.len()
        && stored
            .iter()
            .zip(requested)
            .all(|(stored, requested)| stored == requested)
}

fn require_fragment(updated: usize, fragment: FragmentId) -> StoreResult<()> {
    if updated == 0 {
        return Err(StoreError::NotFound {
            entity: "fragment",
            id: fragment.get(),
        });
    }
    Ok(())
}
