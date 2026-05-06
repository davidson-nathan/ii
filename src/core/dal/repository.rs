//! Repository management for the Data Access Layer
//!
//! This module provides database operations for managing repositories.

use chrono::Utc;
use rusqlite::{params, Connection};

use crate::core::dal::utils::{parse_datetime, parse_optional_datetime};
use crate::core::errors::IiError;
use crate::core::models::{Key, Repository};
use crate::core::DbResultExt;

/// Repository manager for database operations
pub struct RepositoryManager<'a> {
    db: &'a Connection,
}

impl<'a> RepositoryManager<'a> {
    /// Create a new repository manager
    pub fn new(db: &'a Connection) -> Self {
        Self { db }
    }

    /// Add a new repository
    pub fn add_repository(
        &self,
        name: &str,
        url: &str,
        repo_type: &str,
        priority: i32,
        gpg_key_id: Option<i64>,
    ) -> Result<i64, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "INSERT INTO repositories (name, url, repo_type, priority, gpg_key_id, added_at)
                VALUES (?, ?, ?, ?, ?, ?)",
            )
            .to_db_result()?;

        stmt.execute(params![
            name,
            url,
            repo_type,
            priority,
            gpg_key_id,
            Utc::now().to_rfc3339(),
        ])
        .to_db_result()?;

        Ok(self.db.last_insert_rowid())
    }

    /// Get a repository by name
    pub fn get_repository(&self, name: &str) -> Result<Option<Repository>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, name, url, repo_type, enabled, priority, gpg_key_id,
                added_at, last_refreshed_at, last_refresh_status,
                config_path, last_synced_at, sync_status
                FROM repositories WHERE name = ?",
            )
            .to_db_result()?;

        let result = stmt.query_row([name], |row| {
            Ok(Repository {
                id: row.get(0)?,
                name: row.get(1)?,
                url: row.get(2)?,
                repo_type: row.get(3)?,
                enabled: row.get::<_, i32>(4)? != 0,
                priority: row.get(5)?,
                gpg_key_id: row.get(6)?,
                added_at: parse_datetime(row.get(7)?)?,
                last_refreshed_at: parse_optional_datetime(row.get(8)?)?,
                last_refresh_status: row.get(9)?,
                config_path: row.get(10)?,
                last_synced_at: parse_optional_datetime(row.get(11)?)?,
                sync_status: row.get(12)?,
            })
        });

        match result {
            Ok(repo) => Ok(Some(repo)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Alias for get_repository - get a repository by name
    pub fn get_by_name(&self, name: &str) -> Result<Option<Repository>, IiError> {
        self.get_repository(name)
    }

    /// Get a repository by ID
    pub fn get_repository_by_id(&self, id: i64) -> Result<Option<Repository>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, name, url, repo_type, enabled, priority, gpg_key_id,
                added_at, last_refreshed_at, last_refresh_status,
                config_path, last_synced_at, sync_status
                FROM repositories WHERE id = ?",
            )
            .to_db_result()?;

        let result = stmt.query_row([id], |row| {
            Ok(Repository {
                id: row.get(0)?,
                name: row.get(1)?,
                url: row.get(2)?,
                repo_type: row.get(3)?,
                enabled: row.get::<_, i32>(4)? != 0,
                priority: row.get(5)?,
                gpg_key_id: row.get(6)?,
                added_at: parse_datetime(row.get(7)?)?,
                last_refreshed_at: parse_optional_datetime(row.get(8)?)?,
                last_refresh_status: row.get(9)?,
                config_path: row.get(10)?,
                last_synced_at: parse_optional_datetime(row.get(11)?)?,
                sync_status: row.get(12)?,
            })
        });

        match result {
            Ok(repo) => Ok(Some(repo)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// List all repositories
    pub fn list_repositories(&self) -> Result<Vec<Repository>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, name, url, repo_type, enabled, priority, gpg_key_id,
                added_at, last_refreshed_at, last_refresh_status,
                config_path, last_synced_at, sync_status
                FROM repositories ORDER BY priority DESC, name",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([], |row| {
                Ok(Repository {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    url: row.get(2)?,
                    repo_type: row.get(3)?,
                    enabled: row.get::<_, i32>(4)? != 0,
                    priority: row.get(5)?,
                    gpg_key_id: row.get(6)?,
                    added_at: parse_datetime(row.get(7)?)?,
                    last_refreshed_at: parse_optional_datetime(row.get(8)?)?,
                    last_refresh_status: row.get(9)?,
                    config_path: row.get(10)?,
                    last_synced_at: parse_optional_datetime(row.get(11)?)?,
                    sync_status: row.get(12)?,
                })
            })
            .to_db_result()?;

        let mut repos = Vec::new();
        for row in rows {
            repos.push(row.to_db_result()?);
        }
        Ok(repos)
    }

    /// List enabled repositories
    pub fn list_enabled_repositories(&self) -> Result<Vec<Repository>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, name, url, repo_type, enabled, priority, gpg_key_id,
                added_at, last_refreshed_at, last_refresh_status,
                config_path, last_synced_at, sync_status
                FROM repositories WHERE enabled = 1 ORDER BY priority DESC, name",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([], |row| {
                Ok(Repository {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    url: row.get(2)?,
                    repo_type: row.get(3)?,
                    enabled: row.get::<_, i32>(4)? != 0,
                    priority: row.get(5)?,
                    gpg_key_id: row.get(6)?,
                    added_at: parse_datetime(row.get(7)?)?,
                    last_refreshed_at: parse_optional_datetime(row.get(8)?)?,
                    last_refresh_status: row.get(9)?,
                    config_path: row.get(10)?,
                    last_synced_at: parse_optional_datetime(row.get(11)?)?,
                    sync_status: row.get(12)?,
                })
            })
            .to_db_result()?;

        let mut repos = Vec::new();
        for row in rows {
            repos.push(row.to_db_result()?);
        }
        Ok(repos)
    }

    /// Enable a repository
    pub fn enable_repository(&self, name: &str) -> Result<(), IiError> {
        self.db
            .execute("UPDATE repositories SET enabled = 1 WHERE name = ?", [name])
            .to_db_result()?;
        Ok(())
    }

    /// Disable a repository
    pub fn disable_repository(&self, name: &str) -> Result<(), IiError> {
        self.db
            .execute("UPDATE repositories SET enabled = 0 WHERE name = ?", [name])
            .to_db_result()?;
        Ok(())
    }

    /// Remove a repository (will fail if packages are installed from it)
    pub fn remove_repository(&self, name: &str) -> Result<(), IiError> {
        self.db
            .execute("DELETE FROM repositories WHERE name = ?", [name])
            .to_db_result()?;
        Ok(())
    }

    /// Update repository refresh status
    pub fn update_refresh_status(&self, name: &str, status: Option<&str>) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE repositories SET last_refreshed_at = ?, last_refresh_status = ? WHERE name = ?",
                params![Utc::now().to_rfc3339(), status, name],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Insert or update a repository based on name
    /// If repository with name exists, update it; otherwise insert new repository
    /// Returns the repository ID
    pub fn upsert_repository(
        &self,
        name: &str,
        url: &str,
        repo_type: &str,
        priority: i32,
        gpg_key_id: Option<i64>,
        config_path: Option<&str>,
    ) -> Result<i64, IiError> {
        // Check if repository exists
        let existing = self.get_repository(name)?;

        if let Some(repo) = existing {
            // Update existing repository
            self.db.execute(
                "UPDATE repositories SET url = ?, repo_type = ?, priority = ?, gpg_key_id = ?, config_path = ? WHERE name = ?",
                params![url, repo_type, priority, gpg_key_id, config_path, name],
            ).to_db_result()?;
            Ok(repo.id)
        } else {
            // Insert new repository
            let mut stmt = self
                .db
                .prepare(
                    "INSERT INTO repositories (name, url, repo_type, priority, gpg_key_id, added_at, config_path, sync_status)
                    VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .to_db_result()?;

            stmt.execute(params![
                name,
                url,
                repo_type,
                priority,
                gpg_key_id,
                Utc::now().to_rfc3339(),
                config_path,
                "synced",
            ])
            .to_db_result()?;

            Ok(self.db.last_insert_rowid())
        }
    }

    /// Delete orphaned repositories (repos with no config file and no packages)
    /// Returns the number of deleted repositories
    pub fn delete_orphaned(&self) -> Result<usize, IiError> {
        // Delete repositories where:
        // 1. config_path IS NULL (no config file)
        // 2. No packages are installed from this repository
        let count = self
            .db
            .execute(
                "DELETE FROM repositories
                WHERE config_path IS NULL
                AND id NOT IN (SELECT DISTINCT repository_id FROM packages WHERE repository_id IS NOT NULL AND status = 'installed')",
                [],
            )
            .to_db_result()?;
        Ok(count)
    }

    /// Mark repositories as orphaned if they have packages but no config file
    /// Updates sync_status to 'orphaned' for repositories where config_path IS NULL
    /// but packages are still installed from them
    /// Returns the number of marked repositories
    pub fn mark_orphaned(&self) -> Result<usize, IiError> {
        let count = self
            .db
            .execute(
                "UPDATE repositories
        SET sync_status = 'orphaned'
        WHERE config_path IS NULL
        AND sync_status != 'orphaned'
        AND id IN (SELECT DISTINCT repository_id FROM packages WHERE repository_id IS NOT NULL AND status = 'installed')",
                [],
            )
            .to_db_result()?;
        Ok(count)
    }

    /// Update sync_status and last_synced_at for a repository
    pub fn update_sync_status(
        &self,
        name: &str,
        sync_status: &str,
        timestamp: Option<chrono::DateTime<Utc>>,
    ) -> Result<(), IiError> {
        let ts = timestamp.map(|t| t.to_rfc3339());
        self.db
            .execute(
                "UPDATE repositories SET sync_status = ?, last_synced_at = ? WHERE name = ?",
                params![sync_status, ts, name],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Update repository fields
    /// Updates url, repo_type, enabled, and last_synced_at
    pub fn update_repository(
        &self,
        name: &str,
        url: &str,
        repo_type: &str,
        enabled: bool,
    ) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE repositories SET url = ?, repo_type = ?, enabled = ?, last_synced_at = ? WHERE name = ?",
                params![url, repo_type, enabled as i32, Utc::now().to_rfc3339(), name],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Associate a key with a repository
    pub fn add_key_to_repository(
        &self,
        repository_id: i64,
        key_id: i64,
        priority: i32,
    ) -> Result<(), IiError> {
        self.db
            .execute(
                "INSERT OR REPLACE INTO repository_keys (repository_id, key_id, priority, added_at)
                VALUES (?, ?, ?, ?)",
                params![repository_id, key_id, priority, Utc::now().to_rfc3339()],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Get keys for a repository
    pub fn get_repository_keys(&self, repository_id: i64) -> Result<Vec<Key>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT k.id, k.fingerprint, k.key_id, k.name, k.email, k.created_at,
            k.expires_at, k.revoked_at, k.key_data, k.trust_level, k.imported_at, k.last_used_at
            FROM keys k
            JOIN repository_keys rk ON k.id = rk.key_id
            WHERE rk.repository_id = ?
            ORDER BY rk.priority DESC",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([repository_id], |row| {
                Ok(Key {
                    id: row.get(0)?,
                    fingerprint: row.get(1)?,
                    key_id: row.get(2)?,
                    name: row.get(3)?,
                    email: row.get(4)?,
                    created_at: parse_datetime(row.get(5)?)?,
                    expires_at: parse_optional_datetime(row.get(6)?)?,
                    revoked_at: parse_optional_datetime(row.get(7)?)?,
                    key_data: row.get(8)?,
                    trust_level: row.get(9)?,
                    imported_at: parse_datetime(row.get(10)?)?,
                    last_used_at: parse_optional_datetime(row.get(11)?)?,
                })
            })
            .to_db_result()?;

        let mut keys = Vec::new();
        for row in rows {
            keys.push(row.to_db_result()?);
        }
        Ok(keys)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::schema::SchemaManager;
    use tempfile::NamedTempFile;

    #[test]
    fn test_repository_crud() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let repo_mgr = RepositoryManager::new(&db);

        // Add repository
        let id = repo_mgr
            .add_repository("test-repo", "https://example.com", "deb", 100, None)
            .unwrap();
        assert!(id > 0);

        // Get repository
        let repo = repo_mgr.get_repository("test-repo").unwrap();
        assert!(repo.is_some());
        assert_eq!(repo.unwrap().name, "test-repo");

        // List repositories
        let repos = repo_mgr.list_repositories().unwrap();
        assert_eq!(repos.len(), 1);

        // Remove repository
        repo_mgr.remove_repository("test-repo").unwrap();
        let repo = repo_mgr.get_repository("test-repo").unwrap();
        assert!(repo.is_none());
    }

    #[test]
    fn test_get_by_name() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let repo_mgr = RepositoryManager::new(&db);

        // Add repository
        repo_mgr
            .add_repository("test-repo", "https://example.com", "deb", 100, None)
            .unwrap();

        // Get by name (alias for get_repository)
        let repo = repo_mgr.get_by_name("test-repo").unwrap();
        assert!(repo.is_some());
        assert_eq!(repo.unwrap().name, "test-repo");

        // Non-existent repo
        let repo = repo_mgr.get_by_name("non-existent").unwrap();
        assert!(repo.is_none());
    }

    #[test]
    fn test_upsert_repository_insert() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let repo_mgr = RepositoryManager::new(&db);

        // Insert new repository
        let id = repo_mgr
            .upsert_repository(
                "test-repo",
                "https://example.com",
                "deb",
                100,
                None,
                Some("/etc/ii/repos.d/test-repo.toml"),
            )
            .unwrap();
        assert!(id > 0);

        // Verify it was inserted
        let repo = repo_mgr.get_repository("test-repo").unwrap().unwrap();
        assert_eq!(repo.name, "test-repo");
        assert_eq!(repo.url, "https://example.com");
        assert_eq!(repo.repo_type, "deb");
        assert_eq!(repo.priority, 100);
        assert_eq!(
            repo.config_path,
            Some("/etc/ii/repos.d/test-repo.toml".to_string())
        );
        assert_eq!(repo.sync_status, "synced");
    }

    #[test]
    fn test_upsert_repository_update() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let repo_mgr = RepositoryManager::new(&db);

        // Insert initial repository
        let id1 = repo_mgr
            .upsert_repository(
                "test-repo",
                "https://example.com",
                "deb",
                100,
                None,
                Some("/etc/ii/repos.d/test-repo.toml"),
            )
            .unwrap();

        // Update the same repository
        let id2 = repo_mgr
            .upsert_repository(
                "test-repo",
                "https://updated.com",
                "rpm",
                200,
                None,
                Some("/etc/ii/repos.d/test-repo.toml"),
            )
            .unwrap();

        // ID should be the same
        assert_eq!(id1, id2);

        // Verify it was updated
        let repo = repo_mgr.get_repository("test-repo").unwrap().unwrap();
        assert_eq!(repo.url, "https://updated.com");
        assert_eq!(repo.repo_type, "rpm");
        assert_eq!(repo.priority, 200);
    }

    #[test]
    fn test_update_sync_status() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let repo_mgr = RepositoryManager::new(&db);

        // Add repository
        repo_mgr
            .add_repository("test-repo", "https://example.com", "deb", 100, None)
            .unwrap();

        // Update sync status
        let timestamp = Utc::now();
        repo_mgr
            .update_sync_status("test-repo", "drifted", Some(timestamp))
            .unwrap();

        // Verify
        let repo = repo_mgr.get_repository("test-repo").unwrap().unwrap();
        assert_eq!(repo.sync_status, "drifted");
        assert!(repo.last_synced_at.is_some());
    }

    #[test]
    fn test_delete_orphaned() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let repo_mgr = RepositoryManager::new(&db);

        // Add repository with config_path
        repo_mgr
            .upsert_repository(
                "repo-with-config",
                "https://example.com",
                "deb",
                100,
                None,
                Some("/etc/ii/repos.d/config.toml"),
            )
            .unwrap();

        // Add repository without config_path (orphaned candidate)
        repo_mgr
            .upsert_repository(
                "repo-no-config",
                "https://example2.com",
                "deb",
                100,
                None,
                None,
            )
            .unwrap();

        // Delete orphaned should remove repo-no-config
        let deleted = repo_mgr.delete_orphaned().unwrap();
        assert_eq!(deleted, 1);

        // Verify repo-no-config is gone
        let repo = repo_mgr.get_repository("repo-no-config").unwrap();
        assert!(repo.is_none());

        // Verify repo-with-config still exists
        let repo = repo_mgr.get_repository("repo-with-config").unwrap();
        assert!(repo.is_some());
    }

    #[test]
    fn test_mark_orphaned() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let repo_mgr = RepositoryManager::new(&db);

        // Add repository without config_path
        repo_mgr
            .upsert_repository("orphan-repo", "https://example.com", "deb", 100, None, None)
            .unwrap();

        // Get the repo ID first
        let repo = repo_mgr.get_repository("orphan-repo").unwrap().unwrap();

        // Insert a package from this repository to simulate installed packages
        db.execute(
            "INSERT INTO packages (name, version, source_name, source_type, install_mode, install_path, slot, repository_id, status)
VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'installed')",
            params![
                "test-package",
                "1.0.0",
                "orphan-repo",
                "native",
                "user",
                "/opt/test",
                "default",
                repo.id
            ],
        )
        .unwrap();

        // Mark orphaned
        let marked = repo_mgr.mark_orphaned().unwrap();
        assert_eq!(marked, 1);

        // Verify sync_status is now 'orphaned'
        let repo = repo_mgr.get_repository("orphan-repo").unwrap().unwrap();
        assert_eq!(repo.sync_status, "orphaned");
    }

    #[test]
    fn test_mark_orphaned_no_packages() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let repo_mgr = RepositoryManager::new(&db);

        // Add repository without config_path and without packages
        repo_mgr
            .upsert_repository(
                "no-package-repo",
                "https://example.com",
                "deb",
                100,
                None,
                None,
            )
            .unwrap();

        // Mark orphaned should not mark anything (no packages)
        let marked = repo_mgr.mark_orphaned().unwrap();
        assert_eq!(marked, 0);

        // Verify sync_status is still 'synced'
        let repo = repo_mgr.get_repository("no-package-repo").unwrap().unwrap();
        assert_eq!(repo.sync_status, "synced");
    }

    #[test]
    fn test_delete_orphaned_with_packages() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let repo_mgr = RepositoryManager::new(&db);

        // Add repository without config_path
        repo_mgr
            .upsert_repository(
                "repo-with-packages",
                "https://example.com",
                "deb",
                100,
                None,
                None,
            )
            .unwrap();

        // Get the repo ID first
        let repo = repo_mgr
            .get_repository("repo-with-packages")
            .unwrap()
            .unwrap();

        // Insert a package from this repository
        db.execute(
            "INSERT INTO packages (name, version, source_name, source_type, install_mode, install_path, slot, repository_id, status)
VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'installed')",
            params![
                "test-package",
                "1.0.0",
                "repo-with-packages",
                "native",
                "user",
                "/opt/test",
                "default",
                repo.id
            ],
        )
        .unwrap();

        // Delete orphaned should NOT delete because packages exist
        let deleted = repo_mgr.delete_orphaned().unwrap();
        assert_eq!(deleted, 0);

        // Verify repo still exists
        let repo = repo_mgr.get_repository("repo-with-packages").unwrap();
        assert!(repo.is_some());
    }
}
