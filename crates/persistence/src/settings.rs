//! Key/value settings stored next to the library.
//!
//! The table is generic but the API is not: only settings the application
//! understands are exposed, and every value is validated when it is read. A
//! stored value this build cannot interpret is reported as corruption instead
//! of silently falling back to a default, because a silent fallback would
//! render the whole book with the wrong engine.

use rusqlite::{params, OptionalExtension};
use sonovia_domain::{EngineChoice, SettingsStore, StoreError, StoreResult};

use crate::schema;
use crate::store::SqliteStore;

/// Settings key that stores the active engine.
const ENGINE_KEY: &str = "engine";

impl SettingsStore for SqliteStore {
    fn engine(&self) -> StoreResult<EngineChoice> {
        let connection = self.connection()?;
        let stored: Option<String> = connection
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![ENGINE_KEY],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| schema::storage("read engine setting", error))?;
        match stored {
            None => Ok(EngineChoice::default()),
            Some(value) => EngineChoice::parse(&value).ok_or_else(|| StoreError::Corrupt {
                context: "read engine setting",
                reason: format!("unknown engine {value:?}"),
            }),
        }
    }

    fn set_engine(&self, engine: EngineChoice) -> StoreResult<()> {
        let connection = self.connection()?;
        connection
            .execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET
                     value = excluded.value,
                     updated_at = datetime('now')",
                params![ENGINE_KEY, engine.as_str()],
            )
            .map(|_| ())
            .map_err(|error| schema::storage("write engine setting", error))
    }
}
