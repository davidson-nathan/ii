//! Database schema for the ii package manager

use rusqlite::Connection;

use crate::core::errors::IiError;
use crate::core::DbResultExt;

/// Current schema version
pub const SCHEMA_VERSION: i64 = 3;

/// Schema manager for database initialization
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

        // Check if already initialized
        let current_version: Option<i64> = db
            .query_row("SELECT version FROM schema_version", [], |row| row.get(0))
            .ok();

        if let Some(version) = current_version {
            if version < SCHEMA_VERSION {
                Self::migrate(db, version)?;
            }
            return Ok(());
        }

        // Create all tables
        Self::create_keys_table(db)?;
        Self::create_repositories_table(db)?;
        Self::create_repository_keys_table(db)?;
        Self::create_installed_packages_table(db)?;
        Self::create_git_packages_table(db)?;
        Self::create_tar_packages_table(db)?;
        Self::create_tar_checksums_table(db)?;
        Self::create_tar_slots_table(db)?;
        Self::create_tar_binaries_table(db)?;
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

    /// Get the current schema version
    pub fn get_version(db: &Connection) -> Result<Option<i64>, IiError> {
        let version = db
            .query_row("SELECT version FROM schema_version", [], |row| row.get(0))
            .ok();
        Ok(version)
    }

    fn migrate(db: &Connection, from_version: i64) -> Result<(), IiError> {
        let mut current = from_version;

        if current < 2 {
            Self::migrate_v1_to_v2(db)?;
            current = 2;
        }
        if current < 3 {
            Self::migrate_v2_to_v3(db)?;
            current = 3;
        }

        if current != from_version {
            db.execute(
                "UPDATE schema_version SET version = ?, applied_at = ? WHERE version = ?",
                rusqlite::params![current, chrono::Utc::now().to_rfc3339(), from_version],
            )
            .to_db_result()?;
        }

        Ok(())
    }

    fn migrate_v1_to_v2(db: &Connection) -> Result<(), IiError> {
        Self::ensure_operations_column(db, "source", "TEXT NOT NULL DEFAULT 'native'")?;
        Self::ensure_operations_column(db, "slot", "TEXT DEFAULT 'default'")?;
        Self::ensure_operations_column(db, "version", "TEXT")?;
        Self::ensure_operations_column(db, "details", "TEXT")?;
        Self::ensure_operations_column(db, "undone", "INTEGER DEFAULT 0")?;
        Self::ensure_operations_column(db, "undone_at", "TEXT")?;
        Self::ensure_operations_column(db, "undone_by_id", "INTEGER")?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_operations_undone ON operations(undone)",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_operations_source ON operations(source)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    fn migrate_v2_to_v3(db: &Connection) -> Result<(), IiError> {
        Self::create_git_packages_table(db)?;
        Self::create_tar_packages_table(db)?;
        Self::create_tar_checksums_table(db)?;
        Self::create_tar_slots_table(db)?;
        Self::create_tar_binaries_table(db)?;
        Self::ensure_git_packages_column(db, "is_self", "INTEGER DEFAULT 0")?;

        Ok(())
    }

    fn ensure_operations_column(
        db: &Connection,
        column_name: &str,
        definition: &str,
    ) -> Result<(), IiError> {
        let mut stmt = db.prepare("PRAGMA table_info(operations)").to_db_result()?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(1))
            .to_db_result()?;

        let mut exists = false;
        for row in rows {
            if row.to_db_result()? == column_name {
                exists = true;
                break;
            }
        }

        if !exists {
            db.execute(
                &format!(
                    "ALTER TABLE operations ADD COLUMN {} {}",
                    column_name, definition
                ),
                [],
            )
            .to_db_result()?;
        }

        Ok(())
    }

    fn ensure_git_packages_column(
        db: &Connection,
        column_name: &str,
        definition: &str,
    ) -> Result<(), IiError> {
        let mut stmt = db
            .prepare("PRAGMA table_info(git_packages)")
            .to_db_result()?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(1))
            .to_db_result()?;

        let mut exists = false;
        for row in rows {
            if row.to_db_result()? == column_name {
                exists = true;
                break;
            }
        }

        if !exists {
            db.execute(
                &format!(
                    "ALTER TABLE git_packages ADD COLUMN {} {}",
                    column_name, definition
                ),
                [],
            )
            .to_db_result()?;
        }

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

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_repository_keys_priority ON repository_keys(repository_id, priority)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create the installed_packages table
    fn create_installed_packages_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS installed_packages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                version TEXT NOT NULL,
                repo_name TEXT,
                install_mode TEXT NOT NULL,
                install_date TEXT NOT NULL,
                last_checked TEXT,
                latest_available TEXT,
                install_dir TEXT,
                launcher_path TEXT,
                desktop_entry_path TEXT,
                source TEXT NOT NULL DEFAULT 'native',
                slot TEXT NOT NULL DEFAULT 'default',
                UNIQUE(name, source, slot),
                FOREIGN KEY (repo_name) REFERENCES repositories(name) ON DELETE SET NULL
            )",
            [],
        )
        .to_db_result()?;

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

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_installed_packages_source ON installed_packages(source)",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_installed_packages_slot ON installed_packages(slot)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    fn create_git_packages_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS git_packages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                source_type TEXT NOT NULL,
                repository_url TEXT NOT NULL,
                version TEXT NOT NULL,
                commit_hash TEXT,
                install_path TEXT NOT NULL,
                binary_path TEXT NOT NULL,
                checksum TEXT NOT NULL DEFAULT '',
                installed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                is_self INTEGER DEFAULT 0,
                UNIQUE(name, source_type)
            )",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_git_packages_name ON git_packages(name)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_git_packages_source ON git_packages(source_type)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_git_packages_self ON git_packages(is_self)",
            [],
        )
        .to_db_result()?;
        Ok(())
    }

    fn create_tar_packages_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS tar_packages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                version TEXT NOT NULL,
                source_url TEXT NOT NULL,
                checksum TEXT NOT NULL,
                checksum_type TEXT NOT NULL DEFAULT 'sha256',
                install_path TEXT NOT NULL,
                slot TEXT NOT NULL DEFAULT 'default',
                is_default INTEGER DEFAULT 0,
                installed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                binary_symlinks TEXT,
                UNIQUE(name, version, slot)
            )",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_tar_packages_name ON tar_packages(name)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_tar_packages_slot ON tar_packages(slot)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_tar_packages_default ON tar_packages(is_default)",
            [],
        )
        .to_db_result()?;
        Ok(())
    }

    fn create_tar_checksums_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS tar_checksums (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                url TEXT NOT NULL UNIQUE,
                checksum TEXT NOT NULL,
                checksum_type TEXT NOT NULL DEFAULT 'sha256',
                verified_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
            )",
            [],
        )
        .to_db_result()?;
        Ok(())
    }

    fn create_tar_slots_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS tar_slots (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                package_name TEXT NOT NULL,
                slot_name TEXT NOT NULL,
                version TEXT NOT NULL,
                install_path TEXT NOT NULL,
                is_default INTEGER DEFAULT 0,
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                UNIQUE(package_name, slot_name)
            )",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_tar_slots_package ON tar_slots(package_name)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_tar_slots_default ON tar_slots(package_name, is_default)",
            [],
        )
        .to_db_result()?;
        Ok(())
    }

    fn create_tar_binaries_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS tar_binaries (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                slot_id INTEGER NOT NULL,
                binary_name TEXT NOT NULL,
                symlink_path TEXT NOT NULL,
                FOREIGN KEY (slot_id) REFERENCES tar_slots(id) ON DELETE CASCADE
            )",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_tar_binaries_slot_id ON tar_binaries(slot_id)",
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
                source TEXT NOT NULL DEFAULT 'native',
                slot TEXT DEFAULT 'default',
                version TEXT,
                details TEXT,
                timestamp TEXT NOT NULL,
                success INTEGER NOT NULL,
                output TEXT,
                undone INTEGER DEFAULT 0,
                undone_at TEXT,
                undone_by_id INTEGER,
                FOREIGN KEY (undone_by_id) REFERENCES operations(id)
            )",
            [],
        )
        .to_db_result()?;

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

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_operations_undone ON operations(undone)",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_operations_source ON operations(source)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    fn has_column(db: &Connection, table: &str, column: &str) -> bool {
        let mut stmt = db
            .prepare(&format!("PRAGMA table_info({})", table))
            .unwrap();
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .collect::<std::result::Result<Vec<_>, _>>()
            .unwrap();

        rows.iter().any(|c| c == column)
    }

    #[test]
    fn test_schema_initialization() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();
        assert!(has_column(&db, "git_packages", "is_self"));
        assert!(has_column(&db, "tar_packages", "slot"));
        assert!(has_column(&db, "tar_slots", "slot_name"));
        assert!(has_column(&db, "tar_binaries", "slot_id"));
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
    fn test_operations_schema_contains_undo_redo_columns() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        assert!(has_column(&db, "operations", "source"));
        assert!(has_column(&db, "operations", "slot"));
        assert!(has_column(&db, "operations", "version"));
        assert!(has_column(&db, "operations", "details"));
        assert!(has_column(&db, "operations", "undone"));
        assert!(has_column(&db, "operations", "undone_at"));
        assert!(has_column(&db, "operations", "undone_by_id"));
    }

    #[test]
    fn test_migration_v1_to_latest_updates_schema_version() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();

        db.execute(
            "CREATE TABLE schema_version (version INTEGER PRIMARY KEY NOT NULL, applied_at TEXT NOT NULL)",
            [],
        )
        .unwrap();
        db.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (1, '2024-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
        db.execute(
            "CREATE TABLE operations (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                action TEXT NOT NULL,
                package TEXT NOT NULL,
                timestamp TEXT NOT NULL,
                success INTEGER NOT NULL,
                output TEXT
            )",
            [],
        )
        .unwrap();

        SchemaManager::initialize(&db).unwrap();

        let version = SchemaManager::get_version(&db).unwrap().unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        assert!(has_column(&db, "operations", "source"));
        assert!(has_column(&db, "operations", "undone"));
        assert!(has_column(&db, "git_packages", "is_self"));
    }

    #[test]
    fn test_migration_v2_to_v3_adds_tar_and_git_tables() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();

        db.execute(
            "CREATE TABLE schema_version (version INTEGER PRIMARY KEY NOT NULL, applied_at TEXT NOT NULL)",
            [],
        )
        .unwrap();
        db.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (2, '2024-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
        db.execute(
            "CREATE TABLE operations (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                action TEXT NOT NULL,
                package TEXT NOT NULL,
                source TEXT NOT NULL DEFAULT 'native',
                slot TEXT DEFAULT 'default',
                version TEXT,
                details TEXT,
                timestamp TEXT NOT NULL,
                success INTEGER NOT NULL,
                output TEXT,
                undone INTEGER DEFAULT 0,
                undone_at TEXT,
                undone_by_id INTEGER
            )",
            [],
        )
        .unwrap();

        SchemaManager::initialize(&db).unwrap();

        assert!(has_column(&db, "git_packages", "is_self"));
        assert!(has_column(&db, "tar_packages", "is_default"));
        assert!(has_column(&db, "tar_slots", "slot_name"));
    }
}
