//! Integration tests for Git package installation workflow
//!
//! Tests prevent regressions in:
//! - source_type normalization (github → git-github)
//! - slot isolation (different slots coexist)
//! - undo/redo binary state consistency
//! - database integrity

use ii::core::history::{normalize_source_values, History};
use ii::core::models::package_data::SourceType;
use rusqlite::Connection;
use std::str::FromStr;
use tempfile::TempDir;

/// Test that source_type is normalized correctly in the database
/// Prevents regression where "github" is stored as "github" instead of "git-github"
#[test]
fn test_source_type_normalization() {
    // Test normalize_source_values function
    let (source_type, source_name) = normalize_source_values("github", "");
    assert_eq!(source_type, "git-github", "github must normalize to git-github");
    assert_eq!(source_name, "git-github", "empty source_name must default to normalized type");
    
    let (source_type, source_name) = normalize_source_values("gitlab", "");
    assert_eq!(source_type, "git-gitlab", "gitlab must normalize to git-gitlab");
    
    let (source_type, source_name) = normalize_source_values("native", "");
    assert_eq!(source_type, "native", "native must stay as native");
    
    // Test already-normalized values are preserved
    let (source_type, source_name) = normalize_source_values("git-github", "");
    assert_eq!(source_type, "git-github");
}

/// Test that FromStr accepts both aliased forms
/// Prevents regression where from_str("git-github") fails
#[test]
fn test_source_type_from_str_accepts_both_aliases() {
    // Both "github" and "git-github" should parse successfully
    assert_eq!(SourceType::from_str("github").unwrap(), SourceType::Github);
    assert_eq!(SourceType::from_str("git-github").unwrap(), SourceType::Github);
    assert_eq!(SourceType::from_str("gitlab").unwrap(), SourceType::Gitlab);
    assert_eq!(SourceType::from_str("git-gitlab").unwrap(), SourceType::Gitlab);
    
    // as_str should return normalized form
    assert_eq!(SourceType::Github.as_str(), "git-github");
    assert_eq!(SourceType::Gitlab.as_str(), "git-gitlab");
}

/// Test slot isolation - multiple slots for same package coexist
/// Prevents regression where installing one slot removes another
#[test]
fn test_slot_isolation() -> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = TempDir::new()?;
    let db_path = temp_dir.path().join("test.db");
    let db = Connection::open(&db_path)?;
    
    // Run migrations
    ii::core::schema::run_migrations(&db)?;
    
    let history = History::new_with_db(db);
    
    // Insert two packages with different slots
    history.upsert_git_package_metadata(
        "bat",
        "git-github",
        "https://github.com/sharkdp/bat",
        "0.24.0",
        None,
        "/tmp/ii/apps/bat",
        "/tmp/bin/bat",
        None,
        None,
        false,
        Some("bat-linux.tar.gz"),
        Some("TarGz"),
        "default",
    )?;
    
    history.upsert_git_package_metadata(
        "bat",
        "git-github",
        "https://github.com/sharkdp/bat",
        "0.24.0",
        None,
        "/tmp/ii/apps/bat-musl",
        "/tmp/bin/bat-musl",
        None,
        None,
        false,
        Some("bat-musl.tar.gz"),
        Some("TarGz"),
        "musl",
    )?;
    
    // Verify both slots exist
    let count: i64 = history.db.query_row(
        "SELECT COUNT(*) FROM packages WHERE name = 'bat'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(count, 2, "Must have 2 slots for same package");
    
    // Verify each slot has different value
    let mut stmt = history.db.prepare("SELECT slot FROM packages WHERE name = 'bat' ORDER BY slot")?;
    let slots: Vec<String> = stmt.query_map([], |row| row.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(slots, vec!["default", "musl"]);
    
    Ok(())
}

/// Test database query uses normalized source_type
/// Prevents regression where queries use wrong source_type value
#[test]
fn test_query_with_normalized_source_type() -> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = TempDir::new()?;
    let db_path = temp_dir.path().join("test.db");
    let db = Connection::open(&db_path)?;
    
    ii::core::schema::run_migrations(&db)?;
    
    let history = History::new_with_db(db);
    
    // Insert package with normalized source_type
    history.upsert_git_package_metadata(
        "bat",
        "git-github",
        "https://github.com/sharkdp/bat",
        "0.24.0",
        None,
        "/tmp/ii/apps/bat",
        "/tmp/bin/bat",
        None,
        None,
        false,
        Some("bat-linux.tar.gz"),
        Some("TarGz"),
        "default",
    )?;
    
    // Query using normalized source_type - must be "git-github"
    let count: i64 = history.db.query_row(
        "SELECT COUNT(*) FROM packages WHERE name = 'bat' AND source_type = 'git-github'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(count, 1, "Must find package when querying with normalized source_type");
    
    // Query using wrong source_type - should return 0
    let count: i64 = history.db.query_row(
        "SELECT COUNT(*) FROM packages WHERE name = 'bat' AND source_type = 'github'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(count, 0, "Must NOT find package when querying with unnormalized source_type");
    
    Ok(())
}