//! Database schema v5 for the ii package manager
//!
//! This is the normalized schema that replaces the fragmented package tracking
//! from v4 (installed_packages, git_packages, tar_packages, tar_slots, tar_binaries).
//!
//! Key changes:
//! - Single `packages` table as the canonical source of truth
//! - Normalized detail tables (git_package_details, tar_package_details, url_package_details)
//! - Unified package_binaries table for all package types
//! - Unified package_desktop_entries table for all package types
//! - package_files table for file ownership tracking

use rusqlite::Connection;

use crate::core::errors::IiError;
use crate::core::DbResultExt;

/// Schema version for v5
pub const SCHEMA_VERSION: i64 = 5;

/// Schema manager for database v5 initialization
pub struct SchemaManager;

impl SchemaManager {
    /// Initialize the database with schema v5
    pub fn initialize(db: &Connection) -> Result<(), IiError> {
        // Enable foreign keys
        db.execute("PRAGMA foreign_keys = ON", []).to_db_result()?;

        // Create schema version table if not exists
        db.execute(
            "CREATE TABLE IF NOT EXISTS schema_version (
                version INTEGER PRIMARY KEY NOT NULL,
                applied_at TEXT NOT NULL
            )",
            [],
        )
        .to_db_result()?;

        // Create all v5 tables
        Self::create_keys_table(db)?;
        Self::create_repositories_table(db)?;
        Self::create_repository_keys_table(db)?;
        Self::create_packages_table(db)?;
        Self::create_git_package_details_table(db)?;
        Self::create_tar_package_details_table(db)?;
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

        Ok(())
    }

    /// Run pending database migrations
    pub fn run_migrations(db: &Connection) -> Result<(), IiError> {
        // Check current version
        let current_version: i64 = db
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM schema_version",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);

        // Run migration 002 if not applied
        if current_version < 2 {
            tracing::info!("Running migration 002: Normalize source types");

            let migration_sql = include_str!("../../migrations/002_normalize_source_types.sql");
            db.execute_batch(migration_sql).to_db_result()?;

            // Mark as applied
            db.execute(
                "INSERT INTO schema_version (version, applied_at) VALUES (2, datetime('now'))",
                [],
            )
            .to_db_result()?;

            tracing::info!("Migration 002 completed successfully");
        }

        // Run migration 003 if not applied
        if current_version < 3 {
            tracing::info!("Running migration 003: Add package_id to cache_entries");

            // The column check and index creation are now handled by create_cache_entries_table
            // via the ensure_column_exists helper. This migration just needs to ensure the
            // column exists and mark the version.
            Self::ensure_column_exists(
                db,
                "cache_entries",
                "package_id",
                "INTEGER REFERENCES packages(id) ON DELETE SET NULL",
            )?;

            // Create the index if it doesn't exist
            db.execute(
                "CREATE INDEX IF NOT EXISTS idx_cache_entries_package_id ON cache_entries(package_id)",
                [],
            )
            .to_db_result()?;

            // Always mark as applied
            db.execute(
                "INSERT INTO schema_version (version, applied_at) VALUES (3, datetime('now'))",
                [],
            )
            .to_db_result()?;

            tracing::info!("Migration 003 completed successfully");
        }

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
                repo_type TEXT NOT NULL CHECK (
                    repo_type IN ('native', 'git', 'github', 'gitlab', 'tar', 'tarball', 'url', 'local', 'deb', 'rpm', 'zst')
                ),
                enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
                priority INTEGER NOT NULL DEFAULT 100,
                gpg_key_id INTEGER,
                added_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                last_refreshed_at TEXT,
                last_refresh_status TEXT,
                config_path TEXT,
                last_synced_at TEXT,
                sync_status TEXT NOT NULL DEFAULT 'synced' CHECK (
                    sync_status IN ('synced', 'pending', 'failed', 'disabled', 'orphaned', 'drifted')
                ),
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
                source_type TEXT NOT NULL CHECK (
                    source_type IN ('native', 'git', 'github', 'gitlab', 'git-github', 'git-gitlab', 'tar', 'url', 'local', 'manual', 'appimage', 'flatpak', 'cross-deb', 'cross-rpm', 'cross-zst')
                ),
                source_name TEXT NOT NULL,
                repository_id INTEGER,
                install_mode TEXT NOT NULL CHECK (
                    install_mode IN ('native', 'git', 'archive', 'url', 'local', 'manual', 'user', 'system')
                ),
                slot TEXT NOT NULL DEFAULT 'default',
                install_path TEXT NOT NULL,
                launcher_path TEXT,
                installed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                last_checked_at TEXT,
                latest_available TEXT,
                is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
                is_self INTEGER NOT NULL DEFAULT 0 CHECK (is_self IN (0, 1)),
                status TEXT NOT NULL DEFAULT 'installed' CHECK (
                    status IN ('installed', 'removed', 'broken')
                ),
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
                file_type TEXT NOT NULL CHECK (
                    file_type IN ('binary', 'library', 'desktop-entry', 'config', 'data', 'cache', 'manual', 'other')
                ),
                checksum TEXT,
                checksum_type TEXT DEFAULT 'sha256',
                permissions TEXT,
                size INTEGER,
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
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
        // Start a transaction for atomic table creation and column upgrades
        let transaction = db.unchecked_transaction().to_db_result()?;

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

        // Ensure package_id column exists (may be missing on old databases)
        // For new databases, the column is already in the CREATE TABLE statement above
        Self::ensure_column_exists(
            db,
            "cache_entries",
            "package_id",
            "INTEGER REFERENCES packages(id) ON DELETE SET NULL",
        )?;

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

        transaction.commit().to_db_result()?;
        Ok(())
    }

    /// Create transactions table
    fn create_transactions_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS transactions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                status TEXT NOT NULL CHECK (
                    status IN ('pending', 'running', 'completed', 'failed', 'rolled-back', 'committed', 'rolled_back')
                ),
                started_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                completed_at TEXT,
                error_message TEXT,
                snapshot_id INTEGER,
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
        // Start a transaction for atomic table creation and column upgrades
        let transaction = db.unchecked_transaction().to_db_result()?;

        db.execute(
            "CREATE TABLE IF NOT EXISTS transaction_items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                transaction_id INTEGER NOT NULL,
                package_id INTEGER,
                action TEXT NOT NULL CHECK (
                    action IN ('install', 'update', 'remove', 'repair', 'verify', 'rollback')
                ),
                package_name TEXT NOT NULL,
                source_type TEXT,
                source_name TEXT,
                slot TEXT DEFAULT 'default',
                repository_id INTEGER,
                old_version TEXT,
                new_version TEXT,
                success INTEGER NOT NULL DEFAULT 0 CHECK (success IN (0, 1)),
                error_message TEXT,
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

        // Ensure transaction_id column exists (may be missing on old databases)
        // For new databases, the column is already in the CREATE TABLE statement above
        Self::ensure_column_exists(
            db,
            "transaction_items",
            "transaction_id",
            "INTEGER NOT NULL REFERENCES transactions(id) ON DELETE CASCADE",
        )?;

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

        // Ensure package_id column exists (may be missing on old databases)
        // For new databases, the column is already in the CREATE TABLE statement above
        Self::ensure_column_exists(
            db,
            "transaction_items",
            "package_id",
            "INTEGER REFERENCES packages(id) ON DELETE SET NULL",
        )?;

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

        transaction.commit().to_db_result()?;
        Ok(())
    }

    /// Create file_manifests table
    fn create_file_manifests_table(db: &Connection) -> Result<(), IiError> {
        // Start a transaction for atomic table creation and column upgrades
        let transaction = db.unchecked_transaction().to_db_result()?;

        db.execute(
            "CREATE TABLE IF NOT EXISTS file_manifests (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                transaction_id INTEGER NOT NULL,
                package_id INTEGER,
                package_name TEXT NOT NULL,
                file_path TEXT NOT NULL,
                file_type TEXT NOT NULL CHECK (
                    file_type IN ('binary', 'library', 'desktop-entry', 'config', 'data', 'cache', 'manual', 'other')
                ),
                checksum TEXT,
                checksum_type TEXT DEFAULT 'sha256',
                permissions TEXT,
                size INTEGER,
                backup_path TEXT,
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

        // Ensure transaction_id column exists (may be missing on old databases)
        // For new databases, the column is already in the CREATE TABLE statement above
        Self::ensure_column_exists(
            db,
            "file_manifests",
            "transaction_id",
            "INTEGER NOT NULL REFERENCES transactions(id) ON DELETE CASCADE",
        )?;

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

        // Ensure package_id column exists (may be missing on old databases)
        // For new databases, the column is already in the CREATE TABLE statement above
        Self::ensure_column_exists(
            db,
            "file_manifests",
            "package_id",
            "INTEGER REFERENCES packages(id) ON DELETE SET NULL",
        )?;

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

        transaction.commit().to_db_result()?;
        Ok(())
    }

    /// Create system_snapshots table
    fn create_system_snapshots_table(db: &Connection) -> Result<(), IiError> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS system_snapshots (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                description TEXT,
                snapshot_type TEXT NOT NULL CHECK (
                    snapshot_type IN ('manual', 'automatic', 'pre-transaction', 'post-transaction', 'auto', 'pre_tx')
                ),
                created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                package_state TEXT NOT NULL,
                file_backup_path TEXT,
                storage_size INTEGER,
                is_automatic INTEGER NOT NULL DEFAULT 0 CHECK (is_automatic IN (0, 1)),
                parent_snapshot_id INTEGER,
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
        // Start a transaction for atomic table creation and column upgrades
        let transaction = db.unchecked_transaction().to_db_result()?;

        db.execute(
            "CREATE TABLE IF NOT EXISTS operations (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                transaction_id INTEGER,
                package_id INTEGER,
                action TEXT NOT NULL CHECK (
                    action IN ('install', 'update', 'remove', 'repair', 'verify', 'check', 'rollback', 'config', 'install-sys', 'install-cross', 'install-git', 'install-appimage', 'install-flatpak', 'purge')
                ),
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

        // Ensure source_type column exists (may be missing on old databases)
        // For new databases, the column is already in the CREATE TABLE statement above
        Self::ensure_column_exists(
            db,
            "operations",
            "source_type",
            "TEXT NOT NULL DEFAULT 'native'",
        )?;

        // Ensure source_name column exists (may be missing on old databases)
        // For new databases, the column is already in the CREATE TABLE statement above
        Self::ensure_column_exists(
            db,
            "operations",
            "source_name",
            "TEXT NOT NULL DEFAULT 'native'",
        )?;

        // Ensure slot column exists (may be missing on old databases)
        // For new databases, the column is already in the CREATE TABLE statement above
        Self::ensure_column_exists(db, "operations", "slot", "TEXT NOT NULL DEFAULT 'default'")?;

        // Ensure version column exists (may be missing on old databases)
        // For new databases, the column is already in the CREATE TABLE statement above
        Self::ensure_column_exists(db, "operations", "version", "TEXT")?;

        // Ensure details column exists (may be missing on old databases)
        // For new databases, the column is already in the CREATE TABLE statement above
        Self::ensure_column_exists(db, "operations", "details", "TEXT")?;

        // Ensure undone column exists (may be missing on old databases)
        // For new databases, the column is already in the CREATE TABLE statement above
        Self::ensure_column_exists(db, "operations", "undone", "INTEGER NOT NULL DEFAULT 0")?;

        // Ensure undone_at column exists (may be missing on old databases)
        // For new databases, the column is already in the CREATE TABLE statement above
        Self::ensure_column_exists(db, "operations", "undone_at", "TEXT")?;

        // Ensure undone_by_id column exists (may be missing on old databases)
        // For new databases, the column is already in the CREATE TABLE statement above
        Self::ensure_column_exists(db, "operations", "undone_by_id", "INTEGER")?;

        // Ensure command column exists (may be missing on old databases)
        // For new databases, the column is already in the CREATE TABLE statement above
        Self::ensure_column_exists(db, "operations", "command", "TEXT")?;

        // Ensure transaction_id column exists (may be missing on old databases)
        // For new databases, the column is already in the CREATE TABLE statement above
        Self::ensure_column_exists(
            db,
            "operations",
            "transaction_id",
            "INTEGER REFERENCES transactions(id) ON DELETE SET NULL",
        )?;

        // Ensure package_id column exists (may be missing on old databases)
        // For new databases, the column is already in the CREATE TABLE statement above
        Self::ensure_column_exists(
            db,
            "operations",
            "package_id",
            "INTEGER REFERENCES packages(id) ON DELETE SET NULL",
        )?;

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

        transaction.commit().to_db_result()?;
        Ok(())
    }

    /// Ensure a column exists in a table. If it doesn't, add it via ALTER TABLE.
    /// This handles the case where old databases have tables without columns
    /// that were added in newer schema versions.
    fn ensure_column_exists(
        db: &Connection,
        table: &str,
        column: &str,
        column_def: &str,
    ) -> Result<(), IiError> {
        let has_column: bool = db
            .query_row(
                &format!(
                    "SELECT COUNT(*) FROM pragma_table_info('{}') WHERE name='{}'",
                    table, column
                ),
                [],
                |row| row.get::<_, i64>(0),
            )
            .unwrap_or(0)
            > 0;

        if !has_column {
            tracing::info!("Adding missing column '{}' to table '{}'", column, table);
            db.execute_batch(&format!(
                "ALTER TABLE {} ADD COLUMN {} {};",
                table, column, column_def
            ))
            .to_db_result()?;
            tracing::info!("Column '{}' added to table '{}'", column, table);
        }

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
    fn test_v5_schema_initialization() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        // Verify new tables exist
        assert!(has_table(&db, "packages"));
        assert!(has_table(&db, "git_package_details"));
        assert!(has_table(&db, "tar_package_details"));
        assert!(has_table(&db, "url_package_details"));
        assert!(has_table(&db, "package_binaries"));
        assert!(has_table(&db, "package_desktop_entries"));
        assert!(has_table(&db, "package_files"));

        // Verify old tables don't exist
        assert!(!has_table(&db, "installed_packages"));
        assert!(!has_table(&db, "git_packages"));
        assert!(!has_table(&db, "tar_packages"));
        assert!(!has_table(&db, "tar_slots"));
        assert!(!has_table(&db, "tar_binaries"));
    }

    #[test]
    fn test_v5_foreign_keys_enabled() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let fk_enabled: i64 = db
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .unwrap();
        assert_eq!(fk_enabled, 1);
    }

    #[test]
    fn test_v5_packages_unique_constraint() {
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
    fn test_migration_003_with_fresh_database() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();

        // Simulate fresh database initialization (as happens in system mode)
        SchemaManager::initialize(&db).unwrap();

        // Verify that package_id column exists after initialization
        let has_column: bool = db
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('cache_entries') WHERE name='package_id'",
                [],
                |row| row.get::<_, i64>(0).map(|c| c > 0),
            )
            .unwrap();
        assert!(
            has_column,
            "package_id column should exist after initialization"
        );

        // Verify that the index exists after initialization
        let has_index: bool = db
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name='idx_cache_entries_package_id'",
                [],
                |row| row.get::<_, i64>(0).map(|c| c > 0),
            )
            .unwrap();
        assert!(
            has_index,
            "idx_cache_entries_package_id index should exist after initialization"
        );

        // Now run migrations (this should not fail even though column and index already exist)
        SchemaManager::run_migrations(&db).unwrap();

        // Verify schema version was updated
        let version: i64 = db
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM schema_version",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(version, 3, "Schema version should be 3 after migration 003");

        // Verify that we can still insert and query with package_id
        db.execute(
            "INSERT INTO packages (name, version, source_type, source_name, install_mode, slot, install_path, status)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            rusqlite::params!["test-pkg", "1.0.0", "git-github", "git-github", "user", "default", "/home/test", "installed"],
        )
        .unwrap();

        let pkg_id: i64 = db.last_insert_rowid();

        db.execute(
            "INSERT INTO cache_entries (package_id, package_name, version, file_path, file_size, checksum)
             VALUES (?, ?, ?, ?, ?, ?)",
            rusqlite::params![pkg_id, "test-pkg", "1.0.0", "/tmp/test.tar.gz", 1024, "abc123"],
        )
        .unwrap();

        // Verify we can query by package_id
        let entry_name: String = db
            .query_row(
                "SELECT package_name FROM cache_entries WHERE package_id = ?",
                rusqlite::params![pkg_id],
                |row| row.get(0),
            )
            .unwrap();

        assert_eq!(entry_name, "test-pkg");
    }

    #[test]
    fn test_ensure_column_exists_adds_missing_package_id() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();

        // Create minimal tables to test the ensure_column_exists helper
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS packages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS cache_entries (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                package_name TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS transaction_items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                action TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS file_manifests (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                file_path TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS operations (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                action TEXT NOT NULL
            );",
        )
        .unwrap();

        // Verify columns are missing
        assert_eq!(
            db.query_row(
                "SELECT COUNT(*) FROM pragma_table_info('cache_entries') WHERE name='package_id'",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
            0,
            "cache_entries should NOT have package_id initially"
        );
        assert_eq!(
            db.query_row(
                "SELECT COUNT(*) FROM pragma_table_info('transaction_items') WHERE name='package_id'",
                [],
                |row| row.get::<_, i64>(0)
            ).unwrap(),
            0,
            "transaction_items should NOT have package_id initially"
        );
        assert_eq!(
            db.query_row(
                "SELECT COUNT(*) FROM pragma_table_info('file_manifests') WHERE name='package_id'",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
            0,
            "file_manifests should NOT have package_id initially"
        );
        assert_eq!(
            db.query_row(
                "SELECT COUNT(*) FROM pragma_table_info('operations') WHERE name='package_id'",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
            0,
            "operations should NOT have package_id initially"
        );

        // Test ensure_column_exists for each table
        SchemaManager::ensure_column_exists(
            &db,
            "cache_entries",
            "package_id",
            "INTEGER REFERENCES packages(id) ON DELETE SET NULL",
        )
        .unwrap();

        SchemaManager::ensure_column_exists(
            &db,
            "transaction_items",
            "package_id",
            "INTEGER REFERENCES packages(id) ON DELETE SET NULL",
        )
        .unwrap();

        SchemaManager::ensure_column_exists(
            &db,
            "file_manifests",
            "package_id",
            "INTEGER REFERENCES packages(id) ON DELETE SET NULL",
        )
        .unwrap();

        SchemaManager::ensure_column_exists(
            &db,
            "operations",
            "package_id",
            "INTEGER REFERENCES packages(id) ON DELETE SET NULL",
        )
        .unwrap();

        // Verify all columns now exist
        assert_eq!(
            db.query_row(
                "SELECT COUNT(*) FROM pragma_table_info('cache_entries') WHERE name='package_id'",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
            1,
            "cache_entries should have package_id after ensure_column_exists"
        );
        assert_eq!(
            db.query_row(
                "SELECT COUNT(*) FROM pragma_table_info('transaction_items') WHERE name='package_id'",
                [],
                |row| row.get::<_, i64>(0)
            ).unwrap(),
            1,
            "transaction_items should have package_id after ensure_column_exists"
        );
        assert_eq!(
            db.query_row(
                "SELECT COUNT(*) FROM pragma_table_info('file_manifests') WHERE name='package_id'",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
            1,
            "file_manifests should have package_id after ensure_column_exists"
        );
        assert_eq!(
            db.query_row(
                "SELECT COUNT(*) FROM pragma_table_info('operations') WHERE name='package_id'",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
            1,
            "operations should have package_id after ensure_column_exists"
        );

        // Verify ensure_column_exists is idempotent (calling twice should not fail)
        SchemaManager::ensure_column_exists(
            &db,
            "cache_entries",
            "package_id",
            "INTEGER REFERENCES packages(id) ON DELETE SET NULL",
        )
        .unwrap();

        assert_eq!(
            db.query_row(
                "SELECT COUNT(*) FROM pragma_table_info('cache_entries') WHERE name='package_id'",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
            1,
            "cache_entries should still have package_id after second ensure_column_exists"
        );
    }
}
