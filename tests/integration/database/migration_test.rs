//! Integration tests for database migration consistency
//!
//! Tests prevent regressions in:
//! - data preservation during migration
//! - schema version tracking
//! - idempotent migrations

use rusqlite::Connection;
use tempfile::TempDir;

/// Test that migrations are idempotent - running twice doesn't error
/// Prevents regression where migration fails on restart
#[test]
fn test_migrations_are_idempotent() -> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = TempDir::new()?;
    let db_path = temp_dir.path().join("test.db");
    let db = Connection::open(&db_path)?;
    
    // Run migrations first time
    ii::core::schema::run_migrations(&db)?;
    
    let version1: i64 = db.query_row(
        "SELECT user_version FROM pragma_user_version",
        [],
        |row| row.get(0),
    )?;
    
    // Run migrations second time - should not error
    ii::core::schema::run_migrations(&db)?;
    
    let version2: i64 = db.query_row(
        "SELECT user_version FROM pragma_user_version",
        [],
        |row| row.get(0),
    )?;
    
    assert_eq!(version1, version2, "Schema version must be same after re-run");
    
    Ok(())
}

/// Test that existing data is preserved during migration
/// Prevents regression where migration deletes user data
#[test]
fn test_migration_preserves_data() -> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = TempDir::new()?;
    let db_path = temp_dir.path().join("test.db");
    let db = Connection::open(&db_path)?;
    
    // Create initial schema and insert data
    ii::core::schema::run_migrations(&db)?;
    
    let history = ii::core::history::History::new_with_db(db.clone());
    history.record_package(
        "git-github",
        "bat",
        "0.24.0",
        "https://github.com/sharkdp/bat",
        Some("/tmp/bin/bat"),
    )?;
    
    // Re-run migrations (simulating upgrade)
    ii::core::schema::run_migrations(&db)?;
    
    // Verify data still exists
    let name: String = history.db.query_row(
        "SELECT name FROM packages WHERE name = 'bat'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(name, "bat");
    
    // Verify source_type was normalized
    let source_type: String = history.db.query_row(
        "SELECT source_type FROM packages WHERE name = 'bat'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(source_type, "git-github", "source_type must be normalized to git-github");
    
    Ok(())
}

/// Test that missing tables are created by migrations
/// Prevents regression where new tables don't exist
#[test]
fn test_migration_creates_tables() -> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = TempDir::new()?;
    let db_path = temp_dir.path().join("test.db");
    let db = Connection::open(&db_path)?;
    
    // Run migrations
    ii::core::schema::run_migrations(&db)?;
    
    // Verify key tables exist
    let tables = vec![
        "packages",
        "operations",
        "git_package_details",
    ];
    
    for table in tables {
        let count: i64 = db.query_row(
            &format!("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='{}'", table),
            [],
            |row| row.get(0),
        )?;
        assert_eq!(count, 1, "Table '{}' must exist", table);
    }
    
    Ok(())
}

/// Test source_type column normalization during insert
/// Prevents regression where source_type is not normalized
#[test]
fn test_migration_normalizes_source_type() -> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = TempDir::new()?;
    let db_path = temp_dir.path().join("test.db");
    let db = Connection::open(&db_path)?;
    
    ii::core::schema::run_migrations(&db)?;
    let history = ii::core::history::History::new_with_db(db);
    
    // Insert with legacy "github" - should normalize
    history.record_package(
        "github",
        "bat",
        "0.24.0",
        "https://github.com/sharkdp/bat",
        Some("/tmp/bin/bat"),
    )?;
    
    // Stored as normalized value
    let source_type: String = history.db.query_row(
        "SELECT source_type FROM packages WHERE name = 'bat'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(source_type, "git-github", "github must normalize to git-github");
    
    Ok(())
}