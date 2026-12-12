//! Persistence of per-chapter playback marks.

use rusqlite::{params, OptionalExtension};
use sonovia_domain::{ChapterId, PlaybackPosition, PlaybackStore, StoreError, StoreResult};

use crate::row::u64_to_i64;
use crate::schema;
use crate::store::SqliteStore;

impl PlaybackStore for SqliteStore {
    fn save_position(&self, chapter: ChapterId, position: &PlaybackPosition) -> StoreResult<()> {
        let position_ms = u64_to_i64("position", position.position_ms)?;
        let connection = self.connection()?;
        require_chapter(&connection, chapter)?;
        connection
            .execute(
                "INSERT INTO playback_positions (chapter_id, position_ms)
                 VALUES (?1, ?2)
                 ON CONFLICT(chapter_id) DO UPDATE SET
                     position_ms = excluded.position_ms,
                     updated_at = datetime('now')",
                params![chapter.get(), position_ms],
            )
            .map_err(|error| schema::storage("save playback position", error))?;
        Ok(())
    }

    fn position(&self, chapter: ChapterId) -> StoreResult<Option<PlaybackPosition>> {
        let connection = self.connection()?;
        let position: Option<i64> = connection
            .query_row(
                "SELECT position_ms FROM playback_positions WHERE chapter_id = ?1",
                [chapter.get()],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| schema::storage("read playback position", error))?;
        position
            .map(|position_ms| {
                u64::try_from(position_ms)
                    .map(|position_ms| PlaybackPosition { position_ms })
                    .map_err(|_| StoreError::Storage {
                        context: "read playback position",
                        reason: format!("position {position_ms} is negative"),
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
