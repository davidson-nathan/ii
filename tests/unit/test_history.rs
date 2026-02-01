//! Unit tests for the history module

use tempfile::tempdir;
use std::path::Path;

use ii::history::{History, Action, Operation};
use ii::error::IiError;

#[test]
fn test_history_new_and_init() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("test.db");
    
    // Create new history instance
    let history = History::new(&db_path).unwrap();
    
    // Initialize database
    history.init().unwrap();
    
    // Verify database file exists
    assert!(db_path.exists());
}

#[test]
fn test_history_record_install() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("test.db");
    
    let history = History::new(&db_path).unwrap();
    history.init().unwrap();
    
    // Record an install operation
    let id = history.record_install("vim").unwrap();
    assert!(id > 0);
    
    // Verify the operation was recorded
    let ops = history.list(Some(10)).unwrap();
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].package, "vim");
    assert_eq!(ops[0].action, Action::Install);
}

#[test]
fn test_history_record_remove() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("test.db");
    
    let history = History::new(&db_path).unwrap();
    history.init().unwrap();
    
    // Record a remove operation
    let id = history.record_remove("curl").unwrap();
    assert!(id > 0);
    
    // Verify the operation was recorded
    let ops = history.list(None).unwrap();
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].package, "curl");
    assert_eq!(ops[0].action, Action::Remove);
}

#[test]
fn test_history_record_with_output() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("test.db");
    
    let history = History::new(&db_path).unwrap();
    history.init().unwrap();
    
    // Record with custom output
    let id = history.record(Action::Install, "test-package", true, Some("Installation successful")).unwrap();
    assert!(id > 0);
    
    // Verify output was recorded
    let op = history.get(id).unwrap();
    assert_eq!(op.output, Some("Installation successful".to_string()));
}

#[test]
fn test_history_record_failed_operation() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("test.db");
    
    let history = History::new(&db_path).unwrap();
    history.init().unwrap();
    
    // Record a failed operation
    let id = history.record(Action::Install, "failed-package", false, Some("Dependency error")).unwrap();
    
    let op = history.get(id).unwrap();
    assert!(!op.success);
    assert_eq!(op.output, Some("Dependency error".to_string()));
}

#[test]
fn test_history_list_with_limit() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("test.db");
    
    let history = History::new(&db_path).unwrap();
    history.init().unwrap();
    
    // Record multiple operations
    for i in 1..=10 {
        history.record_install(&format!("package-{}", i)).unwrap();
    }
    
    // Test limit
    let ops = history.list(Some(5)).unwrap();
    assert_eq!(ops.len(), 5);
    
    // Test no limit (default is 50)
    let ops = history.list(None).unwrap();
    assert_eq!(ops.len(), 10);
}

#[test]
fn test_history_get() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("test.db");
    
    let history = History::new(&db_path).unwrap();
    history.init().unwrap();
    
    // Record an operation
    let id = history.record_install("emacs").unwrap();
    
    // Get the operation
    let op = history.get(id).unwrap();
    assert_eq!(op.id, id);
    assert_eq!(op.package, "emacs");
    assert_eq!(op.action, Action::Install);
}

#[test]
fn test_history_get_not_found() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("test.db");
    
    let history = History::new(&db_path).unwrap();
    history.init().unwrap();
    
    // Try to get non-existent operation
    let result = history.get(99999);
    assert!(result.is_err());
}

#[test]
fn test_history_undo_install() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("test.db");
    
    let history = History::new(&db_path).unwrap();
    history.init().unwrap();
    
    // Record an install operation
    let install_id = history.record_install("vim").unwrap();
    
    // Undo the install (should become remove)
    let undo_op = history.undo(install_id).unwrap();
    
    assert_eq!(undo_op.package, "vim");
    assert_eq!(undo_op.action, Action::Install);
    
    // Verify undo was recorded as remove
    let ops = history.list(None).unwrap();
    assert_eq!(ops.len(), 2);
    assert_eq!(ops[0].action, Action::Remove); // Undo operation
    assert_eq!(ops[1].action, Action::Install); // Original operation
}

#[test]
fn test_history_undo_remove() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("test.db");
    
    let history = History::new(&db_path).unwrap();
    history.init().unwrap();
    
    // Record a remove operation
    let remove_id = history.record_remove("vim").unwrap();
    
    // Undo the remove (should become install)
    let undo_op = history.undo(remove_id).unwrap();
    
    assert_eq!(undo_op.package, "vim");
    assert_eq!(undo_op.action, Action::Remove);
    
    // Verify undo was recorded as install
    let ops = history.list(None).unwrap();
    assert_eq!(ops.len(), 2);
    assert_eq!(ops[0].action, Action::Install); // Undo operation
    assert_eq!(ops[1].action, Action::Remove); // Original operation
}

#[test]
fn test_history_get_package_history() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("test.db");
    
    let history = History::new(&db_path).unwrap();
    history.init().unwrap();
    
    // Record multiple operations for different packages
    history.record_install("vim").unwrap();
    history.record_remove("vim").unwrap();
    history.record_install("emacs").unwrap();
    history.record_install("vim").unwrap();
    
    // Get history for vim
    let vim_ops = history.get_package_history("vim").unwrap();
    assert_eq!(vim_ops.len(), 3);
    
    // Get history for emacs
    let emacs_ops = history.get_package_history("emacs").unwrap();
    assert_eq!(emacs_ops.len(), 1);
}

#[test]
fn test_history_count() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("test.db");
    
    let history = History::new(&db_path).unwrap();
    history.init().unwrap();
    
    // Initial count should be 0
    assert_eq!(history.count().unwrap(), 0);
    
    // Record some operations
    history.record_install("package1").unwrap();
    history.record_install("package2").unwrap();
    history.record_remove("package1").unwrap();
    
    // Count should be 3
    assert_eq!(history.count().unwrap(), 3);
}

#[test]
fn test_history_clear() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("test.db");
    
    let history = History::new(&db_path).unwrap();
    history.init().unwrap();
    
    // Record some operations
    history.record_install("package1").unwrap();
    history.record_install("package2").unwrap();
    
    // Clear all operations
    history.clear().unwrap();
    
    // Count should be 0
    assert_eq!(history.count().unwrap(), 0);
    
    // List should be empty
    let ops = history.list(None).unwrap();
    assert!(ops.is_empty());
}

#[test]
fn test_history_action_display() {
    assert_eq!(format!("{}", Action::Install), "install");
    assert_eq!(format!("{}", Action::Remove), "remove");
    assert_eq!(format!("{}", Action::InstallSys), "install-sys");
}

#[test]
fn test_history_operations_ordered_by_id_desc() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("test.db");
    
    let history = History::new(&db_path).unwrap();
    history.init().unwrap();
    
    // Record operations
    let id1 = history.record_install("package1").unwrap();
    let id2 = history.record_install("package2").unwrap();
    let id3 = history.record_install("package3").unwrap();
    
    // List should be ordered by ID descending (newest first)
    let ops = history.list(None).unwrap();
    assert_eq!(ops.len(), 3);
    assert_eq!(ops[0].package, "package3");
    assert_eq!(ops[1].package, "package2");
    assert_eq!(ops[2].package, "package1");
}

#[test]
fn test_history_install_sys() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("test.db");
    
    let history = History::new(&db_path).unwrap();
    history.init().unwrap();
    
    // Record an install-sys operation
    let id = history.record(Action::InstallSys, "system-package", true, None).unwrap();
    
    let op = history.get(id).unwrap();
    assert_eq!(op.action, Action::InstallSys);
    
    // Undo should convert to remove
    let undo_op = history.undo(id).unwrap();
    assert_eq!(undo_op.action, Action::InstallSys);
}
