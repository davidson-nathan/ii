//! Database migration from v4 to v5
//!
//! This module handles the migration from the fragmented v4 schema
//! to the normalized v5 schema.

use rusqlite::{params, Connection};
use chrono::Utc;

use crate::core::errors::IiError;
use crate::core::DbResultExt;

/// Migrate database from v4 to v5
pub fn migrate_v4_to_v5(db: &Connection) -> Result<(), IiError> {
    log::info!("Starting database migration from v4 to v5...");

    // Check if already migrated
    let version: Option<i64> = db
        .query_row("SELECT version FROM schema_version", [], |row| row.get(0))
        .ok();

    if version == Some(5) {
        log::info!("Database already at v5, skipping migration");
        return Ok(());
    }

    if version != Some(4) {
        return Err(IiError::DatabaseError(rusqlite::Error::InvalidQuery));
    }

    // Begin transaction
    let tx = db.unchecked_transaction()?;

    // Create v5 tables
    log::info!("Creating v5 schema tables...");
    crate::core::schema::SchemaManager::initialize(&tx)?;

    // Migrate data
    log::info!("Migrating data from v4 to v5...");
    migrate_installed_packages(&tx)?;
    migrate_git_packages(&tx)?;
    migrate_tar_packages(&tx)?;

    // Update schema version
    log::info!("Updating schema version to 5...");
    tx.execute(
        "UPDATE schema_version SET version = 5",
        [],
    )
    .to_db_result()?;

    tx.commit()?;
    log::info!("Database migration to v5 completed successfully");

    Ok(())
}

/// Migrate installed_packages to packages
fn migrate_installed_packages(db: &Connection) -> Result<(), IiError> {
    log::info!("Migrating installed_packages...");

    db.execute(
        "INSERT INTO packages (
            name, version, source_type, source_name, repository_id,
            install_mode, slot, install_path, launcher_path,
            installed_at, updated_at, last_checked_at, latest_available,
            is_default, is_self, status
        )
        SELECT
            name,
            version,
            CASE
                WHEN source = 'native' THEN 'native'
                WHEN source = 'git' THEN 'git'
                WHEN source = 'tar' THEN 'tar'
                WHEN source = 'flatpak' THEN 'local'
                WHEN source = 'appimage' THEN 'local'
                ELSE 'manual'
            END AS source_type,
            COALESCE(repo_name, 'manual') AS source_name,
            (SELECT id FROM repositories WHERE name = installed_packages.repo_name) AS repository_id,
            install_mode,
            slot,
            install_dir AS install_path,
            launcher_path,
            install_date AS installed_at,
            install_date AS updated_at,
            last_checked,
            latest_available,
            0 AS is_default,
            0 AS is_self,
            'installed' AS status
        FROM installed_packages",
        [],
    )
    .to_db_result()?;

    log::info!("Migrated {} installed_packages", db.changes());
    Ok(())
}

/// Migrate git_packages to packages + git_package_details
fn migrate_git_packages(db: &Connection) -> Result<(), IiError> {
    log::info!("Migrating git_packages...");

    // First, insert packages rows for git packages not already migrated
    db.execute(
        "INSERT OR IGNORE INTO packages (
            name, version, source_type, source_name, install_mode,
            slot, install_path, launcher_path, installed_at, updated_at,
            is_self, status
        )
        SELECT
            name,
            version,
            source_type,
            CASE source_type
                WHEN 'github' THEN 'github'
                WHEN 'gitlab' THEN 'gitlab'
                ELSE 'git'
            END AS source_name,
            'manual' AS install_mode,
            slot,
            install_path,
            binary_path AS launcher_path,
            installed_at,
            installed_at AS updated_at,
            COALESCE(is_self, 0) AS is_self,
            'installed' AS status
        FROM git_packages
        WHERE NOT EXISTS (
            SELECT 1 FROM packages p
            WHERE p.name = git_packages.name
              AND p.source_type = git_packages.source_type
              AND p.slot = git_packages.slot
        )",
        [],
    )
    .to_db_result()?;

    // Then, insert git_package_details
    db.execute(
        "INSERT INTO git_package_details (
            package_id, repository_url, branch, tag, commit_hash,
            asset_name, asset_format, checksum
        )
        SELECT
            (SELECT id FROM packages WHERE name = g.name AND source_type = g.source_type AND slot = g.slot),
            g.repository_url,
            NULL AS branch,
            NULL AS tag,
            g.commit_hash,
            g.asset_name,
            g.asset_format,
            g.checksum
        FROM git_packages g",
        [],
    )
    .to_db_result()?;

    log::info!("Migrated {} git_packages", db.changes());
    Ok(())
}

/// Migrate tar_packages + tar_slots + tar_binaries to packages + tar_package_details + package_binaries
fn migrate_tar_packages(db: &Connection) -> Result<(), IiError> {
    log::info!("Migrating tar_packages, tar_slots, tar_binaries...");

    // Insert packages from tar_packages
    db.execute(
        "INSERT OR IGNORE INTO packages (
            name, version, source_type, source_name, install_mode,
            slot, install_path, installed_at, updated_at,
            is_default, status
        )
        SELECT
            name,
            version,
            'tar' AS source_type,
            'local-tar' AS source_name,
            'manual' AS install_mode,
            slot,
            install_path,
            installed_at,
            installed_at AS updated_at,
            COALESCE(is_default, 0) AS is_default,
            'installed' AS status
        FROM tar_packages
        WHERE NOT EXISTS (
            SELECT 1 FROM packages p
            WHERE p.name = tar_packages.name
              AND p.source_type = 'tar'
              AND p.slot = tar_packages.slot
        )",
        [],
    )
    .to_db_result()?;

    // Insert tar_package_details
    db.execute(
        "INSERT INTO tar_package_details (
            package_id, source_url, checksum, checksum_type
        )
        SELECT
            (SELECT id FROM packages WHERE name = t.name AND source_type = 'tar' AND slot = t.slot),
            t.source_url,
            t.checksum,
            t.checksum_type
        FROM tar_packages t",
        [],
    )
    .to_db_result()?;

    // Migrate tar_binaries to package_binaries
    db.execute(
        "INSERT INTO package_binaries (
            package_id, binary_name, target_path, symlink_path, is_primary
        )
        SELECT
            (SELECT id FROM packages WHERE name = ts.package_name AND slot = ts.slot_name),
            tb.binary_name,
            tb.symlink_path AS target_path,
            tb.symlink_path,
            0 AS is_primary
        FROM tar_binaries tb
        JOIN tar_slots ts ON tb.slot_id = ts.id",
        [],
    )
    .to_db_result()?;

    log::info!("Migrated tar packages");
    Ok(())
}

/// Rollback migration from v5 to v4
pub fn rollback_v5_to_v4(db: &Connection) -> Result<(), IiError> {
    log::info!("Rolling back database from v5 to v4...");

    let tx = db.unchecked_transaction()?;

    // Drop v5 tables (CASCADE will handle details)
    tx.execute("DROP TABLE IF EXISTS packages", []).to_db_result()?;

    // Recreate v4 tables
    crate::core::schema::SchemaManager::initialize(&tx)?;

    // Update schema version
    tx.execute(
        "UPDATE schema_version SET version = 4",
        [],
    )
    .to_db_result()?;

    tx.commit()?;
    log::info!("Rollback completed");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    #[test]
    fn test_migration_creates_v5_schema() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();

        // Initialize v4 schema
        crate::core::schema::SchemaManager::initialize(&db).unwrap();

        // Run migration
        migrate_v4_to_v5(&db).unwrap();

        // Verify v5 tables exist
        let mut stmt = db
            .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name='packages'")
            .unwrap();
        let packages_exist = stmt.query_map([], |row| row.get::<_, String>(0)).unwrap().count() > 0;
        assert!(packages_exist);
    }

    #[test]
    fn test_migration_preserves_data() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();

        // Initialize v4 and add test data
        crate::core::schema::SchemaManager::initialize(&db).unwrap();
        db.execute(
            "INSERT INTO installed_packages (name, version, source, install_mode, install_date, slot)
             VALUES (?, ?, ?, ?, ?, ?)",
            rusqlite::params!["test-pkg", "1.0.0", "native", "system", Utc::now().to_rfc3339(), "default"],
        )
        .unwrap();

        // Run migration
        migrate_v4_to_v5(&db).unwrap();

        // Verify data migrated
        let count: i64 = db
            .query_row("SELECT COUNT(*) FROM packages WHERE name = 'test-pkg'", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }
}