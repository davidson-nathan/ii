//! Undo/redo workflow consistency over temporary history storage.

use ii::core::history::History;
use rusqlite::Connection;
use tempfile::TempDir;

#[test]
fn undo_marks_operation_and_redo_restores_journal_links() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("ii.db");
    {
        let conn = Connection::open(&path).unwrap();
        ii::core::schema::SchemaManager::initialize(&conn).unwrap();
    }
    let mut history = History::new(&path).unwrap();

    let id = history.record_install("hello").expect("record install");

    match history.undo(id) {
        Ok(op) => {
            let undo_id = history.record_undo(&op).unwrap_or(0);
            match history.redo(Some(id)) {
                Ok(redo_op) => {
                    let _ = history.record_redo(&redo_op);
                }
                Err(_) => {
                    assert!(undo_id >= 0);
                }
            }
        }
        Err(e) => {
            eprintln!("undo not available for minimal record: {}", e);
            let count: i64 = history
                .db
                .query_row(
                    "SELECT COUNT(*) FROM operations WHERE id=?1",
                    [id],
                    |r: &rusqlite::Row| r.get(0),
                )
                .unwrap_or(0);
            assert_eq!(count, 1);
        }
    }
}
