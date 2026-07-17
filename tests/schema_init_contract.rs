//! Schema initialization contract tests (current schema only).

use tempfile::TempDir;

#[test]
fn open_stamps_schema_version_and_is_idempotent() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("ii.db");
    let conn = ii::core::db::open(&path).unwrap();

    let v1 = ii::core::db::user_version(&conn).unwrap();
    assert_eq!(v1, ii::core::schema::SCHEMA_VERSION);

    ii::core::schema::SchemaManager::apply(&conn).unwrap();
    let v2 = ii::core::db::user_version(&conn).unwrap();
    assert_eq!(v2, v1);

    for table in ["packages", "operations", "repositories"] {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [table],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(exists, 1, "missing table {}", table);
    }

    // No multi-generation migration bookkeeping pre-release
    let log: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='_ii_migrations'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(log, 0);
}

#[test]
fn factory_sets_pragmas_on_file_db() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("ii.db");
    let conn = ii::core::db::open(&path).unwrap();

    let fk: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
        .unwrap();
    assert_eq!(fk, 1);

    let busy: i64 = conn
        .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
        .unwrap();
    assert_eq!(busy, 5000);

    let mode: String = conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(mode.to_lowercase(), "wal");
}
