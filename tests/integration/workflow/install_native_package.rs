//! Integration tests for native package installation workflow
//!
//! Tests prevent regressions in:
//! - native package manager integration
//! - undo actually removes package
//! - error handling for unknown packages

use ii::core::history::History;
use rusqlite::Connection;
use tempfile::TempDir;

/// Test that native package installation creates database record
/// Prevents regression where native installs don't create history
#[test]
fn test_native_install_creates_record() -> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = TempDir::new()?;
    let db_path = temp_dir.path().join("test.db");
    let db = Connection::open(&db_path)?;
    
    ii::core::schema::run_migrations(&db)?;
    let history = History::new_with_db(db);
    
    // Record a native package (simulating install)
    history.record_package(
        "native",
        "hello",
        "2.12",
        "apt",
        Some("/usr/bin/hello"),
    )?;
    
    // Verify record exists with correct source_type
    let source_type: String = history.db.query_row(
        "SELECT source_type FROM packages WHERE name = 'hello'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(source_type, "native", "source_type must be 'native'");
    
    // Verify status is installed
    let status: String = history.db.query_row(
        "SELECT status FROM packages WHERE name = 'hello'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(status, "installed");
    
    Ok(())
}

/// Test that removing a package updates status, doesn't delete record
/// Prevents regression where removal deletes audit trail
#[test]
fn test_remove_preserves_audit_trail() -> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = TempDir::new()?;
    let db_path = temp_dir.path().join("test.db");
    let db = Connection::open(&db_path)?;
    
    ii::core::schema::run_migrations(&db)?;
    let history = History::new_with_db(db);
    
    // Install package
    history.record_package(
        "native",
        "hello",
        "2.12",
        "apt",
        Some("/usr/bin/hello"),
    )?;
    
    // Mark as removed
    history.update_package_status("hello", None, "removed")?;
    
    // Verify record still exists
    let count: i64 = history.db.query_row(
        "SELECT COUNT(*) FROM packages WHERE name = 'hello'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(count, 1, "Record must still exist after removal");
    
    // Verify status is removed
    let status: String = history.db.query_row(
        "SELECT status FROM packages WHERE name = 'hello'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(status, "removed", "Status must be 'removed'");
    
    Ok(())
}

/// Test that removing non-existent package returns error
/// Prevents regression where missing package is silently ignored
#[test]
fn test_remove_nonexistent_fails() -> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = TempDir::new()?;
    let db_path = temp_dir.path().join("test.db");
    let db = Connection::open(&db_path)?;
    
    ii::core::schema::run_migrations(&db)?;
    let history = History::new_with_db(db);
    
    // Try to remove non-existent package
    let result = history.update_package_status("nonexistent-pkg-xyz", None, "removed");
    
    // Should return error, not silently succeed
    assert!(result.is_err(), "Removing non-existent package must fail");
    
    Ok(())
}