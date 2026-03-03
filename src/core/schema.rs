//! Database schema and migrations for the ii package manager
//!
//! This module defines the production-grade database schema with proper
//! referential integrity, foreign keys, and migration support.

use rusqlite::Connection;

use crate::core::errors::IiError;
use crate::core::DbResultExt;

/// Current schema version
pub const SCHEMA_VERSION: i64 = 3;

/// Schema manager for database initialization and migrations
pub struct SchemaManager;

impl SchemaManager {
    /// Initialize the database with the current schema
    pub fn initialize(db: &Connection) -> Result<(), IiError> {
        // Enable foreign keys
        db.execute("PRAGMA foreign_keys = ON", []).to_db_result()?;

        // Create schema version table
        db.execute(
            "CREATE TABLE IF NOT EXISTS schema_version (
                version INTEGER PRIMARY KEY NOT NULL,
                applied_at TEXT NOT NULL
            )",
            [],
        )
        .to_db_result()?;

        // Check if schema is already initialized
        let current_version: Option<i64> = db
            .query_row("SELECT version FROM schema_version", [], |row| row.get(0))
            .ok();

        if let Some(version) = current_version {
            if version == SCHEMA_VERSION {
                return Ok(());
            }
            // Handle migrations
            if version == 1 && SCHEMA_VERSION >= 2 {
                Self::migrate_v1_to_v2(db)?;
                // Continue to check for further migrations
            }
            if version == 2 && SCHEMA_VERSION >= 3 {
                Self::migrate_v2_to_v3(db)?;
                return Ok(());
            }
            return Err(IiError::DatabaseError(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_MISMATCH),
                Some(format!(
                    "Schema version mismatch: expected {}, found {}",
                    SCHEMA_VERSION, version
                )),
            )));
        }

        // Create all tables
        Self::create_keys_table(db)?;
        Self::create_repositories_table(db)?;
        Self::create_repository_keys_table(db)?;
        Self::create_installed_packages_table(db)?;
        Self::create_transactions_table(db)?;
        Self::create_transaction_items_table(db)?;
        Self::create_file_manifests_table(db)?;
        Self::create_system_snapshots_table(db)?;
        Self::create_app_configs_table(db)?;
        Self::create_cache_entries_table(db)?;
        Self::create_operations_table(db)?;

        // Record schema version
        db.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (?, ?)",
            rusqlite::params![SCHEMA_VERSION, chrono::Utc::now().to_rfc3339()],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create the keys table for GPG key metadata
    fn create_keys_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS keys (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                fingerprint TEXT NOT NULL UNIQUE,
                key_id TEXT NOT NULL,
                name TEXT NOT NULL,
                email TEXT,
                created_at TEXT NOT NULL,
                expires_at TEXT,
                revoked_at TEXT,
                key_data TEXT NOT NULL,
                trust_level INTEGER NOT NULL DEFAULT 0,
                imported_at TEXT NOT NULL,
                last_used_at TEXT,
                UNIQUE(fingerprint, key_id)
            )",
            [],
        )
        .to_db_result()?;

        // Indexes
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_keys_fingerprint ON keys(fingerprint)",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_keys_key_id ON keys(key_id)",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_keys_email ON keys(email)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create the repositories table
    fn create_repositories_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS repositories (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE,
                url TEXT NOT NULL,
                repo_type TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                priority INTEGER NOT NULL DEFAULT 100,
                gpg_key_id INTEGER,
                added_at TEXT NOT NULL,
                last_refreshed_at TEXT,
                last_refresh_status TEXT,
                metadata TEXT,
                config_path TEXT,
                last_synced_at TEXT,
                sync_status TEXT NOT NULL DEFAULT 'synced',
                FOREIGN KEY (gpg_key_id) REFERENCES keys(id) ON DELETE SET NULL
            )",
            [],
        )
        .to_db_result()?;

        // Indexes
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_repositories_name ON repositories(name)",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_repositories_enabled ON repositories(enabled)",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_repositories_priority ON repositories(priority)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create the repository_keys M:N relationship table
    fn create_repository_keys_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS repository_keys (
                repository_id INTEGER NOT NULL,
                key_id INTEGER NOT NULL,
                priority INTEGER NOT NULL DEFAULT 0,
                added_at TEXT NOT NULL,
                PRIMARY KEY (repository_id, key_id),
                FOREIGN KEY (repository_id) REFERENCES repositories(id) ON DELETE CASCADE,
                FOREIGN KEY (key_id) REFERENCES keys(id) ON DELETE CASCADE
            )",
            [],
        )
        .to_db_result()?;

        // Index for priority-based key lookup
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_repository_keys_priority ON repository_keys(repository_id, priority)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create the installed_packages table (replaces installed_cross_packages)
    fn create_installed_packages_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS installed_packages (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL,
        version TEXT NOT NULL,
        repo_name TEXT NOT NULL,
        install_mode TEXT NOT NULL,
        install_date TEXT NOT NULL,
        last_checked TEXT,
        latest_available TEXT,
        install_dir TEXT,
        launcher_path TEXT,
        desktop_entry_path TEXT,
        UNIQUE(name, repo_name),
        FOREIGN KEY (repo_name) REFERENCES repositories(name) ON DELETE RESTRICT
        )",
            [],
        )
        .to_db_result()?;

        // Indexes
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_installed_packages_name ON installed_packages(name)",
            [],
        )
        .to_db_result()?;

        db.execute(
        "CREATE INDEX IF NOT EXISTS idx_installed_packages_repo_name ON installed_packages(repo_name)",
        [],
    )
    .to_db_result()?;

        db.execute(
        "CREATE INDEX IF NOT EXISTS idx_installed_packages_install_mode ON installed_packages(install_mode)",
        [],
    )
    .to_db_result()?;

        Ok(())
    }

    /// Create the transactions table for transaction tracking
    fn create_transactions_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS transactions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                status TEXT NOT NULL,
                started_at TEXT NOT NULL,
                completed_at TEXT,
                error_message TEXT,
                snapshot_id INTEGER,
                FOREIGN KEY (snapshot_id) REFERENCES system_snapshots(id) ON DELETE SET NULL
            )",
            [],
        )
        .to_db_result()?;

        // Indexes
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_transactions_status ON transactions(status)",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_transactions_started_at ON transactions(started_at)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create the transaction_items table for individual operations
    fn create_transaction_items_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS transaction_items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                transaction_id INTEGER NOT NULL,
                action TEXT NOT NULL,
                package_name TEXT NOT NULL,
                repository_id INTEGER,
                old_version TEXT,
                new_version TEXT,
                success INTEGER NOT NULL DEFAULT 0,
                error_message TEXT,
                FOREIGN KEY (transaction_id) REFERENCES transactions(id) ON DELETE CASCADE,
                FOREIGN KEY (repository_id) REFERENCES repositories(id) ON DELETE SET NULL
            )",
            [],
        )
        .to_db_result()?;

        // Indexes
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_transaction_items_transaction ON transaction_items(transaction_id)",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_transaction_items_package ON transaction_items(package_name)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create the file_manifests table for tracking installed files
    fn create_file_manifests_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS file_manifests (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                transaction_id INTEGER NOT NULL,
                package_name TEXT NOT NULL,
                file_path TEXT NOT NULL,
                file_type TEXT NOT NULL,
                checksum TEXT,
                permissions TEXT,
                size INTEGER,
                backup_path TEXT,
                FOREIGN KEY (transaction_id) REFERENCES transactions(id) ON DELETE CASCADE
            )",
            [],
        )
        .to_db_result()?;

        // Indexes
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_file_manifests_transaction ON file_manifests(transaction_id)",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_file_manifests_package ON file_manifests(package_name)",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_file_manifests_path ON file_manifests(file_path)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create the system_snapshots table for point-in-time recovery
    fn create_system_snapshots_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS system_snapshots (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                description TEXT,
                snapshot_type TEXT NOT NULL,
                created_at TEXT NOT NULL,
                package_state TEXT NOT NULL,
                file_backup_path TEXT,
                storage_size INTEGER,
                is_automatic INTEGER NOT NULL DEFAULT 0,
                parent_snapshot_id INTEGER,
                FOREIGN KEY (parent_snapshot_id) REFERENCES system_snapshots(id) ON DELETE SET NULL
            )",
            [],
        )
        .to_db_result()?;

        // Indexes
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_system_snapshots_type ON system_snapshots(snapshot_type)",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_system_snapshots_created_at ON system_snapshots(created_at)",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_system_snapshots_automatic ON system_snapshots(is_automatic)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create the app_configs table for package customization
    fn create_app_configs_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS app_configs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                package_name TEXT NOT NULL,
                config_key TEXT NOT NULL,
                config_value TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                UNIQUE(package_name, config_key)
            )",
            [],
        )
        .to_db_result()?;

        // Indexes
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_app_configs_package ON app_configs(package_name)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create the cache_entries table for package cache metadata
    fn create_cache_entries_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS cache_entries (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                package_name TEXT NOT NULL,
                version TEXT NOT NULL,
                repository_id INTEGER NOT NULL,
                file_path TEXT NOT NULL,
                file_size INTEGER NOT NULL,
                checksum TEXT NOT NULL,
                downloaded_at TEXT NOT NULL,
                last_accessed_at TEXT,
                access_count INTEGER NOT NULL DEFAULT 0,
                FOREIGN KEY (repository_id) REFERENCES repositories(id) ON DELETE CASCADE
            )",
            [],
        )
        .to_db_result()?;

        // Indexes
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_cache_entries_package ON cache_entries(package_name, version)",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_cache_entries_repository ON cache_entries(repository_id)",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_cache_entries_last_accessed ON cache_entries(last_accessed_at)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create the operations table for audit trail
    fn create_operations_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS operations (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                action TEXT NOT NULL,
                package TEXT NOT NULL,
                timestamp TEXT NOT NULL,
                success INTEGER NOT NULL,
                output TEXT
            )",
            [],
        )
        .to_db_result()?;

        // Indexes
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_operations_package ON operations(package)",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_operations_timestamp ON operations(timestamp)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Get the current schema version
    pub fn get_version(db: &Connection) -> Result<Option<i64>, IiError> {
        let version = db
            .query_row("SELECT version FROM schema_version", [], |row| row.get(0))
            .ok();
        Ok(version)
    }

    /// Check if the database needs migration
    pub fn needs_migration(db: &Connection) -> Result<bool, IiError> {
        let current_version = Self::get_version(db)?;
        Ok(current_version.is_none_or(|v| v < SCHEMA_VERSION))
    }

    /// Migrate from schema version 1 to version 2
    fn migrate_v1_to_v2(db: &Connection) -> Result<(), IiError> {
        // Add new columns to repositories table
        db.execute("ALTER TABLE repositories ADD COLUMN config_path TEXT", [])
            .to_db_result()?;

        db.execute(
            "ALTER TABLE repositories ADD COLUMN last_synced_at TEXT",
            [],
        )
        .to_db_result()?;

        db.execute(
            "ALTER TABLE repositories ADD COLUMN sync_status TEXT NOT NULL DEFAULT 'synced'",
            [],
        )
        .to_db_result()?;

        // Update schema version to 2 (will be updated to 3 by caller if needed)
        db.execute(
            "INSERT OR REPLACE INTO schema_version (version, applied_at) VALUES (?, ?)",
            rusqlite::params![2_i64, chrono::Utc::now().to_rfc3339()],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Migrate from schema version 2 to version 3
    /// Breaking change: removed installed_cross_packages table
    fn migrate_v2_to_v3(db: &Connection) -> Result<(), IiError> {
        // Drop the legacy installed_cross_packages table if it exists
        // Data is not migrated - this is a breaking change
        db.execute("DROP TABLE IF EXISTS installed_cross_packages", [])
            .to_db_result()?;

        // Update schema version
        db.execute(
            "INSERT OR REPLACE INTO schema_version (version, applied_at) VALUES (?, ?)",
            rusqlite::params![SCHEMA_VERSION, chrono::Utc::now().to_rfc3339()],
        )
        .to_db_result()?;

        Ok(())
    }
}

/// Migration from legacy schema to new schema
pub struct Migration;

impl Migration {
    /// Migrate from legacy schema to new schema with referential integrity.
    /// Note: installed_cross_packages table was removed in v3 - this is now
    /// a simplified migration that only handles basic legacy operations table.
    pub fn migrate_from_legacy(db: &mut Connection) -> Result<(), IiError> {
        let tx = db.transaction()?;

        // Check if legacy operations table exists
        let has_legacy_ops = tx
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='operations'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .unwrap_or(0)
            > 0;

        if !has_legacy_ops {
            // No legacy data to migrate
            tx.commit().to_db_result()?;
            return Ok(());
        }

        // Operations table structure is compatible, no migration needed
        // The table will be used as-is for audit trail

        // Update schema version
        tx.execute(
            "INSERT OR REPLACE INTO schema_version (version, applied_at) VALUES (?, ?)",
            rusqlite::params![SCHEMA_VERSION, chrono::Utc::now().to_rfc3339()],
        )
        .to_db_result()?;

        tx.commit().to_db_result()?;

        Ok(())
    }

    /// Rollback migration (for testing purposes)
    /// Note: installed_cross_packages table is no longer recreated as of v3
    pub fn rollback_migration(db: &mut Connection) -> Result<(), IiError> {
        let tx = db.transaction()?;

        // Drop new tables
        tx.execute("DROP TABLE IF EXISTS installed_packages", [])
            .to_db_result()?;
        tx.execute("DROP TABLE IF EXISTS repositories", [])
            .to_db_result()?;
        tx.execute("DROP TABLE IF EXISTS repository_keys", [])
            .to_db_result()?;
        tx.execute("DROP TABLE IF EXISTS keys", []).to_db_result()?;
        tx.execute("DROP TABLE IF EXISTS transactions", [])
            .to_db_result()?;
        tx.execute("DROP TABLE IF EXISTS transaction_items", [])
            .to_db_result()?;
        tx.execute("DROP TABLE IF EXISTS file_manifests", [])
            .to_db_result()?;
        tx.execute("DROP TABLE IF EXISTS system_snapshots", [])
            .to_db_result()?;
        tx.execute("DROP TABLE IF EXISTS app_configs", [])
            .to_db_result()?;
        tx.execute("DROP TABLE IF EXISTS cache_entries", [])
            .to_db_result()?;

        // Reset schema version
        tx.execute(
            "UPDATE schema_version SET version = 0 WHERE version = ?",
            [SCHEMA_VERSION],
        )
        .to_db_result()?;

        tx.commit().to_db_result()?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    #[test]
    fn test_schema_initialization() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();

        SchemaManager::initialize(&db).unwrap();

        let version = SchemaManager::get_version(&db).unwrap();
        assert_eq!(version, Some(SCHEMA_VERSION));
    }

    #[test]
    fn test_foreign_keys_enabled() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();

        SchemaManager::initialize(&db).unwrap();

        let fk_enabled: i64 = db
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .unwrap();
        assert_eq!(fk_enabled, 1);
    }

    #[test]
    fn test_needs_migration() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();

        // Before initialization
        assert!(SchemaManager::needs_migration(&db).unwrap());

        SchemaManager::initialize(&db).unwrap();

        // After initialization
        assert!(!SchemaManager::needs_migration(&db).unwrap());
    }
}
