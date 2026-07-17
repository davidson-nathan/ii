//! Schema initialization contract tests (temporary SQLite only).

use ii::core::history::History;
use rusqlite::Connection;
use tempfile::TempDir;

fn open_history(path: &std::path::Path) -> History {
    {
        let conn = Connection::open(path).unwrap();
        ii::core::schema::SchemaManager::initialize(&conn).unwrap();
    }
    History::new(path).unwrap()
}

#[test]
fn schema_initialize_is_idempotent() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("ii.db");
    let conn = Connection::open(&path).unwrap();

    ii::core::schema::SchemaManager::initialize(&conn).expect("first init");
    ii::core::schema::SchemaManager::initialize(&conn).expect("second init");

    for table in ["packages", "operations"] {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [table],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(exists, 1, "missing table {}", table);
    }
}

#[test]
fn schema_preserves_recorded_package_across_reopen() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("ii.db");

    {
        let history = open_history(&path);
        history
            .record_package(
                "apt",
                "hello",
                "2.12",
                "system",
                Some("/usr/bin/hello"),
                None,
                None,
                "native",
                "default",
            )
            .unwrap();
        drop(history);
    }

    let history = open_history(&path);
    let name: String = history
        .db
        .query_row("SELECT name FROM packages WHERE name='hello'", [], |r| {
            r.get(0)
        })
        .expect("package row should survive reopen");
    assert_eq!(name, "hello");
}
