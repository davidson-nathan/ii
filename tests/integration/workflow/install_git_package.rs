//! Integration tests for Git package installation workflow
//!
//! Tests prevent regressions in:
//! - canonical source_type values (git-github / git-gitlab)
//! - slot isolation (different slots coexist)
//! - database integrity

use ii::core::history::{normalize_source_values, History};
use ii::core::models::package_data::SourceType;
use rusqlite::Connection;
use std::str::FromStr;
use tempfile::TempDir;

/// Test that empty source_name is defaulted from canonical source_type
#[test]
fn test_source_name_defaults_from_type() {
    let (source_type, source_name) = normalize_source_values("git-github", "");
    assert_eq!(source_type, "git-github");
    assert_eq!(source_name, "git-github");

    let (source_type, source_name) = normalize_source_values("git-gitlab", "");
    assert_eq!(source_type, "git-gitlab");
    assert_eq!(source_name, "git-gitlab");

    let (source_type, source_name) = normalize_source_values("native", "");
    assert_eq!(source_type, "native");
    assert_eq!(source_name, "native");

    // Non-empty source_name is preserved
    let (source_type, source_name) = normalize_source_values("git-github", "custom");
    assert_eq!(source_type, "git-github");
    assert_eq!(source_name, "custom");
}

/// Test that source types and CLI aliases resolve to canonical forms.
#[test]
fn test_source_type_from_str_canonical_forms() {
    assert_eq!(
        SourceType::from_str("git-github").unwrap(),
        SourceType::Github
    );
    assert_eq!(
        SourceType::from_str("git-gitlab").unwrap(),
        SourceType::Gitlab
    );

    assert_eq!(SourceType::Github.as_str(), "git-github");
    assert_eq!(SourceType::Gitlab.as_str(), "git-gitlab");

    // CLI source aliases normalize to the canonical package types.
    assert_eq!(SourceType::from_str("github").unwrap(), SourceType::Github);
    assert_eq!(SourceType::from_str("gitlab").unwrap(), SourceType::Gitlab);
}

/// Test slot isolation - multiple slots for same package coexist
/// Prevents regression where installing one slot removes another
#[test]
fn test_slot_isolation() -> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = TempDir::new()?;
    let db_path = temp_dir.path().join("test.db");
    let db = Connection::open(&db_path)?;

    ii::core::schema::SchemaManager::initialize(&db)?;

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
    let mut stmt = history
        .db
        .prepare("SELECT slot FROM packages WHERE name = 'bat' ORDER BY slot")?;
    let slots: Vec<String> = stmt
        .query_map([], |row| row.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(slots, vec!["default", "musl"]);

    Ok(())
}

/// Test database query uses canonical source_type
#[test]
fn test_query_with_canonical_source_type() -> Result<(), Box<dyn std::error::Error>> {
    let temp_dir = TempDir::new()?;
    let db_path = temp_dir.path().join("test.db");
    let db = Connection::open(&db_path)?;

    ii::core::schema::SchemaManager::initialize(&db)?;

    let history = History::new_with_db(db);

    // Insert package with canonical source_type
    history.upsert_git_package_metadata(
        "bat",
        "git-github",
        "https://github.com/sharkdp/bat",
        "0.24.0",
        None,
        "/tmp/ii/apps/bat",
        "/tmp/bin/bat",
        "/tmp/bin/bat",
        None,
        None,
        false,
        Some("bat-linux.tar.gz"),
        Some("TarGz"),
        "default",
    )?;

    // Query using canonical source_type
    let count: i64 = history.db.query_row(
        "SELECT COUNT(*) FROM packages WHERE name = 'bat' AND source_type = 'git-github'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(
        count, 1,
        "Must find package when querying with canonical source_type"
    );

    // Bare legacy value must not match
    let count: i64 = history.db.query_row(
        "SELECT COUNT(*) FROM packages WHERE name = 'bat' AND source_type = 'github'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(
        count, 0,
        "Must NOT find package when querying with legacy source_type"
    );

    Ok(())
}
