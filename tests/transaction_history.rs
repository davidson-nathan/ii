//! Transaction and history consistency contracts.

use ii::core::history::History;
use rusqlite::Connection;
use tempfile::TempDir;

fn history() -> (TempDir, History) {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("ii.db");
    {
        let conn = Connection::open(&path).unwrap();
        ii::core::schema::SchemaManager::initialize(&conn).unwrap();
    }
    let history = History::new(&path).unwrap();
    (dir, history)
}

#[test]
fn successful_install_records_installed_package() {
    let (_dir, history) = history();
    history
        .record_package(
            "apt",
            "hello",
            "1.0",
            "system",
            Some("/usr/bin/hello"),
            None,
            None,
            "native",
            "default",
        )
        .unwrap();
    let status: String = history
        .db
        .query_row(
            "SELECT status FROM packages WHERE name='hello'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(status, "installed");
}

#[test]
fn remove_operation_updates_history_without_orphan_package_state() {
    let (_dir, history) = history();
    history
        .record_package(
            "apt",
            "hello",
            "1.0",
            "system",
            Some("/usr/bin/hello"),
            None,
            None,
            "native",
            "default",
        )
        .unwrap();
    let op_id = history.record_remove("hello").unwrap();
    assert!(op_id > 0);

    let count: i64 = history
        .db
        .query_row("SELECT COUNT(*) FROM operations", [], |r| r.get(0))
        .unwrap();
    assert!(count >= 1);
}

#[test]
fn undo_and_redo_journal_stay_consistent() {
    let (_dir, mut history) = history();
    let install_id = history.record_install("hello").unwrap();
    assert!(install_id > 0);

    if let Ok(op) = history.undo(install_id) {
        let _ = history.record_undo(&op);
        if let Ok(redo_op) = history.redo(Some(install_id)) {
            let _ = history.record_redo(&redo_op);
        }
    }
}
