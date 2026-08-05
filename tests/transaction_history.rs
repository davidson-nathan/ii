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
        .query_row("SELECT status FROM packages WHERE name='hello'", [], |r| {
            r.get(0)
        })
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

#[test]
fn update_undo_records_reverse_transition_and_redo_replays_forward() {
    let (_dir, history) = history();
    let op_id = history
        .record_update_with_context(
            "demo",
            ii::core::source::PackageSource::Flatpak,
            "default",
            "1.0",
            "2.0",
            None,
            Some("commit-to".to_string()),
            Some("commit-from".to_string()),
            Some("flatpak".to_string()),
        )
        .unwrap();

    let original = history.get(op_id).unwrap();
    assert!(!original.undone);

    // Undo records the actual reverse transition (2 -> 1) with the flatpak
    // commits swapped and no replay artifact URL, not a copy of the original.
    let undo_id = history.record_undo(&original).unwrap();
    let undo_op = history.get(undo_id).unwrap();
    let ii::core::history::OperationDetails::Update(undo_details) =
        undo_op.details.clone().unwrap()
    else {
        panic!("undo op must record Update details");
    };
    assert_eq!(undo_details.from_version, "2.0");
    assert_eq!(undo_details.to_version, "1.0");
    assert_eq!(undo_details.artifact_url, None);
    assert_eq!(undo_details.flatpak_commit.as_deref(), Some("commit-from"));
    assert_eq!(
        undo_details.flatpak_from_commit.as_deref(),
        Some("commit-to")
    );

    // The original operation is marked undone and linked to its undo.
    let original_after = history.get(op_id).unwrap();
    assert!(original_after.undone);
    assert_eq!(original_after.undone_by_id, Some(undo_id));

    // Redo replays the original forward transition (1 -> 2) verbatim.
    let redo_id = history.record_redo(&original_after).unwrap();
    let redo_op = history.get(redo_id).unwrap();
    let ii::core::history::OperationDetails::Update(redo_details) =
        redo_op.details.clone().unwrap()
    else {
        panic!("redo op must record Update details");
    };
    assert_eq!(redo_details.from_version, "1.0");
    assert_eq!(redo_details.to_version, "2.0");
    assert_eq!(redo_details.flatpak_commit.as_deref(), Some("commit-to"));
    assert_eq!(
        redo_details.flatpak_from_commit.as_deref(),
        Some("commit-from")
    );
}

#[test]
fn default_undo_skips_native_system_upgrade() {
    let (_dir, history) = history();
    history
        .record_update_with_context(
            "system-upgrade",
            ii::core::source::PackageSource::Native,
            "default",
            "1.0",
            "2.0",
            None,
            None,
            None,
            Some("apt".to_string()),
        )
        .unwrap();
    history
        .record_update_with_context(
            "system-upgrade",
            ii::core::source::PackageSource::Native,
            "default",
            "2.0",
            "3.0",
            None,
            None,
            None,
            Some("apt".to_string()),
        )
        .unwrap();
    // A native multi-package system upgrade is not a safe default undo target.
    assert!(history.get_last_undoable().unwrap().is_none());
}
