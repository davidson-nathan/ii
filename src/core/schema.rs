//! Current database schema for ii.
//!
//! Prefer `crate::core::db::open`, which configures the connection and applies
//! this schema. Schema 2 adds operation verification records without changing
//! existing operations.

use rusqlite::Connection;

use crate::core::errors::IiError;
use crate::core::DbResultExt;

/// Current on-disk schema generation stamped into `PRAGMA user_version`.
///
/// Additive schema changes are applied idempotently during initialization.
pub const SCHEMA_VERSION: u32 = 2;

/// First supported on-disk schema, shipped with ii v0.2.0.
pub const MIN_SCHEMA_VERSION: u32 = 2;

/// Schema manager for database initialization
pub struct SchemaManager;

impl SchemaManager {
    /// Initialize the database: apply pragmas and create the current schema.
    ///
    /// Prefer [`crate::core::db::open`] for new code. This method remains for
    /// tests and call sites that already hold a connection.
    pub fn initialize(db: &Connection) -> Result<(), IiError> {
        crate::core::db::configure(db)?;
        Self::apply(db)?;
        Ok(())
    }

    /// Create all current tables/indexes and stamp [`SCHEMA_VERSION`].
    ///
    /// Idempotent via `CREATE TABLE IF NOT EXISTS` / `CREATE INDEX IF NOT EXISTS`.
    pub fn apply(db: &Connection) -> Result<(), IiError> {
        let version = crate::core::db::user_version(db)?;
        if version != 0 && version != SCHEMA_VERSION {
            return Err(IiError::InvalidOperation(format!(
                "Cannot initialize schema {SCHEMA_VERSION} over schema {version}; use the migration service"
            )));
        }
        if version == 0 {
            let tables: i64 = db
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
                    [],
                    |row| row.get(0),
                )
                .to_db_result()?;
            if tables != 0 {
                return Err(IiError::InvalidOperation(
                    "Unversioned nonempty databases are unsupported".into(),
                ));
            }
        }
        Self::create_keys_table(db)?;
        Self::create_repositories_table(db)?;
        Self::create_repository_keys_table(db)?;
        Self::create_packages_table(db)?;
        Self::create_git_package_details_table(db)?;
        Self::create_tar_package_details_table(db)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS language_details (
            package_id INTEGER PRIMARY KEY REFERENCES packages(id) ON DELETE CASCADE,
            details TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS language_dependencies (
            parent_id INTEGER NOT NULL REFERENCES packages(id) ON DELETE CASCADE,
            child_id INTEGER NOT NULL REFERENCES packages(id) ON DELETE CASCADE,
            kind TEXT NOT NULL, PRIMARY KEY(parent_id, child_id)
        );",
        )
        .to_db_result()?;
        Self::create_url_package_details_table(db)?;
        Self::create_package_binaries_table(db)?;
        Self::create_package_desktop_entries_table(db)?;
        Self::create_package_files_table(db)?;
        Self::create_tar_checksums_table(db)?;
        Self::create_cache_entries_table(db)?;
        Self::create_transactions_table(db)?;
        Self::create_transaction_items_table(db)?;
        Self::create_file_manifests_table(db)?;
        Self::create_system_snapshots_table(db)?;
        Self::create_app_configs_table(db)?;
        Self::create_operations_table(db)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS operation_verifications (
                operation_id INTEGER PRIMARY KEY REFERENCES operations(id) ON DELETE CASCADE,
                verified_key_fingerprint TEXT,
                expected_checksum TEXT,
                computed_checksum TEXT NOT NULL
            )",
        )
        .to_db_result()?;
        db.execute_batch(&format!("PRAGMA user_version = {}", SCHEMA_VERSION))
            .to_db_result()?;
        Ok(())
    }

    /// Create keys table for GPG key metadata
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
                extra TEXT,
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

    /// Create repositories table
    fn create_repositories_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS repositories (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE,
                url TEXT NOT NULL,
                repo_type TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
                priority INTEGER NOT NULL DEFAULT 100,
                gpg_key_id INTEGER,
                added_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                last_refreshed_at TEXT,
                last_refresh_status TEXT,
                config_path TEXT,
                last_synced_at TEXT,
                sync_status TEXT NOT NULL DEFAULT 'synced',
                distro TEXT,
                suite TEXT,
                allow_unsigned INTEGER NOT NULL DEFAULT 0 CHECK (allow_unsigned IN (0, 1)),
                extra TEXT,
                FOREIGN KEY(gpg_key_id)
                    REFERENCES keys(id)
                    ON DELETE SET NULL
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

    /// Create repository_keys M:N relationship table
    fn create_repository_keys_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS repository_keys (
                repository_id INTEGER NOT NULL,
                key_id INTEGER NOT NULL,
                priority INTEGER NOT NULL DEFAULT 0,
                added_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                PRIMARY KEY(repository_id, key_id),
                FOREIGN KEY(repository_id)
                    REFERENCES repositories(id)
                    ON DELETE CASCADE,
                FOREIGN KEY(key_id)
                    REFERENCES keys(id)
                    ON DELETE CASCADE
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

    /// Create the canonical packages table
    fn create_packages_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS packages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                version TEXT NOT NULL,
                source_type TEXT NOT NULL,
                source_name TEXT NOT NULL,
                repository_id INTEGER,
                install_mode TEXT NOT NULL,
                slot TEXT NOT NULL DEFAULT 'default',
                install_path TEXT NOT NULL,
                launcher_path TEXT,
                installed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                last_checked_at TEXT,
                latest_available TEXT,
                is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
                is_self INTEGER NOT NULL DEFAULT 0 CHECK (is_self IN (0, 1)),
                status TEXT NOT NULL DEFAULT 'installed',
                arch TEXT,
                license TEXT,
                signed_by TEXT,
                extra TEXT,
                FOREIGN KEY(repository_id)
                    REFERENCES repositories(id)
                    ON DELETE SET NULL,
                UNIQUE(name, source_type, source_name, slot)
            )",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_packages_name ON packages(name)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_packages_source ON packages(source_type, source_name)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_packages_repository ON packages(repository_id)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_packages_install_mode ON packages(install_mode)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_packages_slot ON packages(slot)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_packages_status ON packages(status)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_packages_default ON packages(name, is_default)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_packages_self ON packages(is_self)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_packages_latest ON packages(latest_available)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create git_package_details table
    fn create_git_package_details_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS git_package_details (
                package_id INTEGER PRIMARY KEY,
                repository_url TEXT NOT NULL,
                repository_owner TEXT,
                repository_name TEXT,
                branch TEXT,
                tag TEXT,
                commit_hash TEXT,
                asset_name TEXT,
                asset_format TEXT,
                checksum TEXT,
                checksum_type TEXT DEFAULT 'sha256',
                extra TEXT,
                FOREIGN KEY(package_id)
                    REFERENCES packages(id)
                    ON DELETE CASCADE
            )",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_git_details_repository_url ON git_package_details(repository_url)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_git_details_owner_repo ON git_package_details(repository_owner, repository_name)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_git_details_commit ON git_package_details(commit_hash)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_git_details_tag ON git_package_details(tag)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create tar_package_details table
    fn create_tar_package_details_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS tar_package_details (
                package_id INTEGER PRIMARY KEY,
                source_url TEXT NOT NULL,
                archive_path TEXT,
                archive_format TEXT,
                checksum TEXT NOT NULL,
                checksum_type TEXT NOT NULL DEFAULT 'sha256',
                extracted_root TEXT,
                extra TEXT,
                FOREIGN KEY(package_id)
                    REFERENCES packages(id)
                    ON DELETE CASCADE
            )",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_tar_details_source_url ON tar_package_details(source_url)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_tar_details_checksum ON tar_package_details(checksum)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create url_package_details table
    fn create_url_package_details_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS url_package_details (
                package_id INTEGER PRIMARY KEY,
                original_url TEXT NOT NULL,
                final_url TEXT,
                cached_file_path TEXT,
                content_type TEXT,
                checksum TEXT,
                checksum_type TEXT DEFAULT 'sha256',
                download_etag TEXT,
                download_last_modified TEXT,
                extra TEXT,
                FOREIGN KEY(package_id)
                    REFERENCES packages(id)
                    ON DELETE CASCADE
            )",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_url_details_original_url ON url_package_details(original_url)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_url_details_final_url ON url_package_details(final_url)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_url_details_checksum ON url_package_details(checksum)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create package_binaries table (unified for all package types)
    fn create_package_binaries_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS package_binaries (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                package_id INTEGER NOT NULL,
                binary_name TEXT NOT NULL,
                target_path TEXT NOT NULL,
                symlink_path TEXT NOT NULL,
                is_primary INTEGER NOT NULL DEFAULT 0 CHECK (is_primary IN (0, 1)),
                extra TEXT,
                FOREIGN KEY(package_id)
                    REFERENCES packages(id)
                    ON DELETE CASCADE,
                UNIQUE(package_id, symlink_path)
            )",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_package_binaries_package ON package_binaries(package_id)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_package_binaries_name ON package_binaries(binary_name)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_package_binaries_symlink ON package_binaries(symlink_path)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_package_binaries_primary ON package_binaries(package_id, is_primary)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create package_desktop_entries table (unified for all package types)
    fn create_package_desktop_entries_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS package_desktop_entries (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                package_id INTEGER NOT NULL,
                name TEXT NOT NULL,
                desktop_entry_path TEXT NOT NULL,
                extra TEXT,
                FOREIGN KEY(package_id)
                    REFERENCES packages(id)
                    ON DELETE CASCADE,
                UNIQUE(package_id, desktop_entry_path)
            )",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_package_desktop_entries_package ON package_desktop_entries(package_id)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_package_desktop_entries_name ON package_desktop_entries(name)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_package_desktop_entries_path ON package_desktop_entries(desktop_entry_path)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create package_files table for file ownership tracking
    fn create_package_files_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS package_files (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                package_id INTEGER NOT NULL,
                file_path TEXT NOT NULL,
                file_type TEXT NOT NULL,
                checksum TEXT,
                checksum_type TEXT DEFAULT 'sha256',
                permissions TEXT,
                size INTEGER,
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                extra TEXT,
                FOREIGN KEY(package_id)
                    REFERENCES packages(id)
                    ON DELETE CASCADE,
                UNIQUE(package_id, file_path)
            )",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_package_files_package ON package_files(package_id)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_package_files_path ON package_files(file_path)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_package_files_type ON package_files(file_type)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_package_files_checksum ON package_files(checksum)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create tar_checksums table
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

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_tar_checksums_url ON tar_checksums(url)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_tar_checksums_checksum ON tar_checksums(checksum)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create cache_entries table
    fn create_cache_entries_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS cache_entries (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                package_id INTEGER,
                repository_id INTEGER,
                package_name TEXT NOT NULL,
                version TEXT NOT NULL,
                file_path TEXT NOT NULL,
                file_size INTEGER NOT NULL,
                checksum TEXT NOT NULL,
                checksum_type TEXT NOT NULL DEFAULT 'sha256',
                downloaded_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                last_accessed_at TEXT,
                access_count INTEGER NOT NULL DEFAULT 0,
                extra TEXT,
                FOREIGN KEY(package_id)
                    REFERENCES packages(id)
                    ON DELETE SET NULL,
                FOREIGN KEY(repository_id)
                    REFERENCES repositories(id)
                    ON DELETE CASCADE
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
            "CREATE INDEX IF NOT EXISTS idx_cache_entries_package_id ON cache_entries(package_id)",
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
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_cache_entries_checksum ON cache_entries(checksum)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create transactions table
    fn create_transactions_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS transactions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                status TEXT NOT NULL,
                started_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                completed_at TEXT,
                error_message TEXT,
                snapshot_id INTEGER,
                extra TEXT,
                FOREIGN KEY(snapshot_id)
                    REFERENCES system_snapshots(id)
                    ON DELETE SET NULL
            )",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_transactions_started_at ON transactions(started_at)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_transactions_status ON transactions(status)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create transaction_items table
    fn create_transaction_items_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS transaction_items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                transaction_id INTEGER NOT NULL,
                package_id INTEGER,
                action TEXT NOT NULL,
                package_name TEXT NOT NULL,
                source_type TEXT,
                source_name TEXT,
                slot TEXT DEFAULT 'default',
                repository_id INTEGER,
                old_version TEXT,
                new_version TEXT,
                success INTEGER NOT NULL DEFAULT 0 CHECK (success IN (0, 1)),
                error_message TEXT,
                extra TEXT,
                FOREIGN KEY(transaction_id)
                    REFERENCES transactions(id)
                    ON DELETE CASCADE,
                FOREIGN KEY(package_id)
                    REFERENCES packages(id)
                    ON DELETE SET NULL,
                FOREIGN KEY(repository_id)
                    REFERENCES repositories(id)
                    ON DELETE SET NULL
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
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_transaction_items_package_id ON transaction_items(package_id)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_transaction_items_action ON transaction_items(action)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create file_manifests table
    fn create_file_manifests_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS file_manifests (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                transaction_id INTEGER NOT NULL,
                package_id INTEGER,
                package_name TEXT NOT NULL,
                file_path TEXT NOT NULL,
                file_type TEXT NOT NULL,
                checksum TEXT,
                checksum_type TEXT DEFAULT 'sha256',
                permissions TEXT,
                size INTEGER,
                backup_path TEXT,
                extra TEXT,
                FOREIGN KEY(transaction_id)
                    REFERENCES transactions(id)
                    ON DELETE CASCADE,
                FOREIGN KEY(package_id)
                    REFERENCES packages(id)
                    ON DELETE SET NULL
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
            "CREATE INDEX IF NOT EXISTS idx_file_manifests_package_id ON file_manifests(package_id)",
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

    /// Create system_snapshots table
    fn create_system_snapshots_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS system_snapshots (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                description TEXT,
                snapshot_type TEXT NOT NULL,
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                package_state TEXT NOT NULL,
                file_backup_path TEXT,
                storage_size INTEGER,
                is_automatic INTEGER NOT NULL DEFAULT 0 CHECK (is_automatic IN (0, 1)),
                parent_snapshot_id INTEGER,
                extra TEXT,
                FOREIGN KEY(parent_snapshot_id)
                    REFERENCES system_snapshots(id)
                    ON DELETE SET NULL
            )",
            [],
        )
        .to_db_result()?;

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_system_snapshots_automatic ON system_snapshots(is_automatic)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_system_snapshots_created_at ON system_snapshots(created_at)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_system_snapshots_type ON system_snapshots(snapshot_type)",
            [],
        )
        .to_db_result()?;

        Ok(())
    }

    /// Create app_configs table
    fn create_app_configs_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS app_configs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                package_name TEXT NOT NULL,
                config_key TEXT NOT NULL,
                config_value TEXT NOT NULL,
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                extra TEXT,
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

    /// Create operations table
    fn create_operations_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS operations (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                transaction_id INTEGER,
                package_id INTEGER,
                action TEXT NOT NULL,
                package TEXT NOT NULL,
                source_type TEXT NOT NULL DEFAULT 'native',
                source_name TEXT NOT NULL DEFAULT 'native',
                slot TEXT NOT NULL DEFAULT 'default',
                version TEXT,
                details TEXT,
                timestamp TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                success INTEGER NOT NULL CHECK (success IN (0, 1)),
                output TEXT,
                undone INTEGER NOT NULL DEFAULT 0 CHECK (undone IN (0, 1)),
                undone_at TEXT,
                undone_by_id INTEGER,
                command TEXT,
                extra TEXT,
                FOREIGN KEY(transaction_id)
                    REFERENCES transactions(id)
                    ON DELETE SET NULL,
                FOREIGN KEY(package_id)
                    REFERENCES packages(id)
                    ON DELETE SET NULL,
                FOREIGN KEY(undone_by_id)
                    REFERENCES operations(id)
                    ON DELETE SET NULL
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
            "CREATE INDEX IF NOT EXISTS idx_operations_package_id ON operations(package_id)",
            [],
        )
        .to_db_result()?;
        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_operations_source ON operations(source_type, source_name)",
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
            "CREATE INDEX IF NOT EXISTS idx_operations_transaction ON operations(transaction_id)",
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

    fn has_table(db: &Connection, table: &str) -> bool {
        let mut stmt = db
            .prepare(&format!("PRAGMA table_info({})", table))
            .unwrap();
        !stmt
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .collect::<std::result::Result<Vec<_>, _>>()
            .unwrap()
            .is_empty()
    }

    #[test]
    fn test_schema_initialization() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        // Verify core tables exist
        assert!(has_table(&db, "packages"));
        assert!(has_table(&db, "git_package_details"));
        assert!(has_table(&db, "tar_package_details"));
        assert!(has_table(&db, "url_package_details"));
        assert!(has_table(&db, "package_binaries"));
        assert!(has_table(&db, "package_desktop_entries"));
        assert!(has_table(&db, "package_files"));

        // No multi-generation migration bookkeeping pre-release
        assert!(!has_table(&db, "_ii_migrations"));
        assert!(!has_table(&db, "schema_version"));

        let v: u32 = db
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, SCHEMA_VERSION);
    }

    #[test]
    fn test_schema_foreign_keys_enabled() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let fk_enabled: i64 = db
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .unwrap();
        assert_eq!(fk_enabled, 1);
    }

    #[test]
    fn test_packages_unique_constraint() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        // Insert first package
        db.execute(
            "INSERT INTO packages (name, version, source_type, source_name, install_mode, slot, install_path, status)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            rusqlite::params!["test", "1.0", "native", "main", "native", "default", "/opt/test", "installed"],
        )
        .unwrap();

        // Try to insert duplicate (should fail)
        let result = db.execute(
            "INSERT INTO packages (name, version, source_type, source_name, install_mode, slot, install_path, status)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            rusqlite::params!["test", "2.0", "native", "main", "native", "default", "/opt/test2", "installed"],
        );

        assert!(result.is_err());
    }

    #[test]
    fn test_packages_accepts_git_github_source_type() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        db.execute(
            "INSERT INTO packages (name, version, source_type, source_name, install_mode, slot, install_path, status)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            rusqlite::params![
                "bat",
                "0.24.0",
                "git-github",
                "git-github",
                "user",
                "default",
                "/opt/bat",
                "installed"
            ],
        )
        .unwrap();

        // Enum CHECK is not in schema: SQL may store unknown values.
        // EnumRegistry validates on the write path; raw SQL is permissive.
        db.execute(
            "INSERT INTO packages (name, version, source_type, source_name, install_mode, slot, install_path, status)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            rusqlite::params![
                "old",
                "1.0",
                "github",
                "github",
                "user",
                "default",
                "/opt/old",
                "installed"
            ],
        )
        .unwrap();
    }

    #[test]
    fn test_current_schema_has_extra_and_reserved_columns() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        for (table, col) in [
            ("packages", "extra"),
            ("packages", "arch"),
            ("packages", "license"),
            ("packages", "signed_by"),
            ("repositories", "extra"),
            ("repositories", "distro"),
            ("repositories", "suite"),
            ("repositories", "allow_unsigned"),
            ("operations", "extra"),
        ] {
            let count: i64 = db
                .query_row(
                    &format!(
                        "SELECT COUNT(*) FROM pragma_table_info('{}') WHERE name = '{}'",
                        table, col
                    ),
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(count, 1, "missing {}.{}", table, col);
        }
    }
}
