//! Persistence of per-chapter playback marks.

use rusqlite::{params, OptionalExtension};
use sonovia_domain::{ChapterId, PlaybackPosition, PlaybackStore, StoreError, StoreResult};

use crate::row::{to_i64, to_usize, u64_to_i64};
use crate::schema;
use crate::store::SqliteStore;

impl PlaybackStore for SqliteStore {
    fn save_position(&self, chapter: ChapterId, position: &PlaybackPosition) -> StoreResult<()> {
        let fragment = to_i64("fragment index", position.fragment_index)?;
        let offset = u64_to_i64("offset", position.offset_ms)?;
        let connection = self.connection()?;
        require_chapter(&connection, chapter)?;
        connection
            .execute(
                "INSERT INTO playback_positions (chapter_id, fragment_index, offset_ms)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(chapter_id) DO UPDATE SET
                     fragment_index = excluded.fragment_index,
                     offset_ms = excluded.offset_ms,
                     updated_at = datetime('now')",
                params![chapter.get(), fragment, offset],
            )
            .map_err(|error| schema::storage("save playback position", error))?;
        Ok(())
    }

    fn position(&self, chapter: ChapterId) -> StoreResult<Option<PlaybackPosition>> {
        let connection = self.connection()?;
        let row: Option<(i64, i64)> = connection
            .query_row(
                "SELECT fragment_index, offset_ms
                 FROM playback_positions WHERE chapter_id = ?1",
                [chapter.get()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|error| schema::storage("read playback position", error))?;
        row.map(|(fragment, offset)| {
            Ok(PlaybackPosition {
                fragment_index: to_usize("fragment index", fragment)?,
                offset_ms: u64::try_from(offset).map_err(|_| StoreError::Storage {
                    context: "read playback offset",
                    reason: format!("offset {offset} is negative"),
                })?,
            })
        })
        .transpose()
    }

    fn clear_position(&self, chapter: ChapterId) -> StoreResult<()> {
        let connection = self.connection()?;
        connection
            .execute(
                "DELETE FROM playback_positions WHERE chapter_id = ?1",
                [chapter.get()],
            )
            .map_err(|error| schema::storage("clear playback position", error))?;
        Ok(())
    }
}

fn require_chapter(connection: &rusqlite::Connection, chapter: ChapterId) -> StoreResult<()> {
    let exists: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM chapters WHERE id = ?1)",
            [chapter.get()],
            |row| row.get(0),
        )
        .map_err(|error| schema::storage("check chapter", error))?;
    if !exists {
        return Err(StoreError::NotFound {
            entity: "chapter",
            id: chapter.get(),
        });
    }
    Ok(())
}
