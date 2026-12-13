//! Engine selection persisted with the library.

use sonovia_domain::{EngineChoice, SettingsStore, StoreError};
use sonovia_persistence::SqliteStore;

const ENGINE_KEY: &str = "engine";

#[test]
fn defaults_to_edge_when_nothing_is_stored() {
    let store = SqliteStore::open_in_memory().expect("store");
    assert_eq!(store.engine().expect("default"), EngineChoice::Edge);
}

#[test]
fn persists_the_engine_choice_across_reopen() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("library.db");

    {
        let store = SqliteStore::open(&path).expect("open");
        store.set_engine(EngineChoice::Local).expect("set local");
        assert_eq!(store.engine().expect("read"), EngineChoice::Local);
    }

    {
        let store = SqliteStore::open(&path).expect("reopen");
        assert_eq!(store.engine().expect("read"), EngineChoice::Local);
        store.set_engine(EngineChoice::Edge).expect("set edge");
    }

    let store = SqliteStore::open(&path).expect("second reopen");
    assert_eq!(store.engine().expect("read"), EngineChoice::Edge);
    drop(store);

    let connection = rusqlite::Connection::open(&path).expect("raw connection");
    let rows: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM settings WHERE key = ?1",
            [ENGINE_KEY],
            |row| row.get(0),
        )
        .expect("count");
    assert_eq!(rows, 1, "the choice is a single settings row");
}

#[test]
fn rejects_an_unknown_stored_engine() {
    let directory = tempfile::tempdir().expect("temp dir");
    let path = directory.path().join("library.db");
    drop(SqliteStore::open(&path).expect("create schema"));

    let connection = rusqlite::Connection::open(&path).expect("raw connection");
    connection
        .execute(
            "INSERT INTO settings (key, value) VALUES (?1, 'magic')",
            [ENGINE_KEY],
        )
        .expect("store unknown engine");
    drop(connection);

    let store = SqliteStore::open(&path).expect("open");
    let error = store
        .engine()
        .expect_err("unknown engine must not be silent");
    assert!(matches!(
        error,
        StoreError::Corrupt {
            context: "read engine setting",
            ..
        }
    ));
    assert_eq!(error.code(), "E_STORE_CORRUPT");
}
