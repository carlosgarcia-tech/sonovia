//! Mapping between SQLite rows and domain records.
//!
//! SQLite stores integers as `i64`; the domain uses `usize`, `u32` and `u64`.
//! Every conversion is checked and reported as a typed storage error instead
//! of wrapping silently.

use rusqlite::Row;
use sonovia_domain::{FragmentId, FragmentRecord, FragmentState, StoreError, StoreResult};

/// Raw columns of one fragment row.
pub struct RawFragment {
    id: i64,
    index: i64,
    text: String,
    state: String,
    audio_bytes: Option<i64>,
    duration_ms: Option<i64>,
    error: Option<String>,
    attempts: i64,
}

/// Reads one fragment row in the column order used by every query.
pub fn raw_fragment(row: &Row<'_>) -> rusqlite::Result<RawFragment> {
    Ok(RawFragment {
        id: row.get(0)?,
        index: row.get(1)?,
        text: row.get(2)?,
        state: row.get(3)?,
        audio_bytes: row.get(4)?,
        duration_ms: row.get(5)?,
        error: row.get(6)?,
        attempts: row.get(7)?,
    })
}

impl RawFragment {
    /// Validates and converts the row into a domain record.
    pub fn into_record(self) -> StoreResult<FragmentRecord> {
        let state = FragmentState::parse(&self.state).ok_or_else(|| StoreError::Storage {
            context: "read fragment state",
            reason: format!("unknown state {:?}", self.state),
        })?;
        Ok(FragmentRecord {
            id: FragmentId::new(self.id),
            index: to_usize("fragment index", self.index)?,
            text: self.text,
            state,
            audio_bytes: self
                .audio_bytes
                .map(|value| to_usize("audio size", value))
                .transpose()?,
            duration_ms: self
                .duration_ms
                .map(|value| to_u64("duration", value))
                .transpose()?,
            error: self.error,
            attempts: u32::try_from(self.attempts)
                .map_err(|_| invalid("attempts", self.attempts))?,
        })
    }
}

/// Converts a `usize` into the `i64` used by SQLite.
pub fn to_i64(context: &'static str, value: usize) -> StoreResult<i64> {
    i64::try_from(value).map_err(|_| StoreError::Storage {
        context,
        reason: format!("value {value} does not fit in i64"),
    })
}

/// Converts a `u64` duration into the `i64` used by SQLite.
pub fn u64_to_i64(context: &'static str, value: u64) -> StoreResult<i64> {
    i64::try_from(value).map_err(|_| StoreError::Storage {
        context,
        reason: format!("value {value} does not fit in i64"),
    })
}

pub(crate) fn to_usize(context: &'static str, value: i64) -> StoreResult<usize> {
    usize::try_from(value).map_err(|_| invalid(context, value))
}

fn to_u64(context: &'static str, value: i64) -> StoreResult<u64> {
    u64::try_from(value).map_err(|_| invalid(context, value))
}

fn invalid(context: &'static str, value: i64) -> StoreError {
    StoreError::Storage {
        context,
        reason: format!("value {value} is out of range"),
    }
}
