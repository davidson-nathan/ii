//! Repository management for the Data Access Layer
//!
//! This module provides database operations for managing repositories.

use crate::core::time::Timestamp;
use rusqlite::{params, Connection};

use crate::core::dal::utils::{parse_datetime, parse_optional_datetime};
use crate::core::db::columns::REPOSITORY_COLUMNS;
use crate::core::errors::IiError;
use crate::core::models::{parse_extra, Key, Repository, RepositoryExtra};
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
            Timestamp::now().to_rfc3339(),
        ])
        .to_db_result()?;

        Ok(self.db.last_insert_rowid())
    }

    /// Get a repository by name
    pub fn get_repository(&self, name: &str) -> Result<Option<Repository>, IiError> {
        let sql = format!(
            "SELECT {} FROM repositories WHERE name = ?",
            REPOSITORY_COLUMNS
        );
        let mut stmt = self.db.prepare(&sql).to_db_result()?;

        let result = stmt.query_row([name], Self::row_to_repository);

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
        let sql = format!(
            "SELECT {} FROM repositories WHERE id = ?",
            REPOSITORY_COLUMNS
        );
        let mut stmt = self.db.prepare(&sql).to_db_result()?;

        let result = stmt.query_row([id], Self::row_to_repository);

        match result {
            Ok(repo) => Ok(Some(repo)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// List all repositories
    pub fn list_repositories(&self) -> Result<Vec<Repository>, IiError> {
        let sql = format!(
            "SELECT {} FROM repositories ORDER BY priority DESC, name",
            REPOSITORY_COLUMNS
        );
        let mut stmt = self.db.prepare(&sql).to_db_result()?;

        let rows = stmt.query_map([], Self::row_to_repository).to_db_result()?;

        let mut repos = Vec::new();
        for row in rows {
            repos.push(row.to_db_result()?);
        }
        Ok(repos)
    }

    /// List enabled repositories
    pub fn list_enabled_repositories(&self) -> Result<Vec<Repository>, IiError> {
        let sql = format!(
            "SELECT {} FROM repositories WHERE enabled = 1 ORDER BY priority DESC, name",
            REPOSITORY_COLUMNS
        );
        let mut stmt = self.db.prepare(&sql).to_db_result()?;

        let rows = stmt.query_map([], Self::row_to_repository).to_db_result()?;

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
                params![Timestamp::now().to_rfc3339(), status, name],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Insert or update a repository based on name
    pub fn upsert_repository(
        &self,
        name: &str,
        url: &str,
        repo_type: &str,
        priority: i32,
        gpg_key_id: Option<i64>,
        config_path: Option<&str>,
    ) -> Result<i64, IiError> {
        let existing = self.get_repository(name)?;

        if let Some(repo) = existing {
            self.db.execute(
                "UPDATE repositories SET url = ?, repo_type = ?, priority = ?, gpg_key_id = ?, config_path = ? WHERE name = ?",
                params![url, repo_type, priority, gpg_key_id, config_path, name],
            ).to_db_result()?;
            Ok(repo.id)
        } else {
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
                Timestamp::now().to_rfc3339(),
                config_path,
                "synced",
            ])
            .to_db_result()?;

            Ok(self.db.last_insert_rowid())
        }
    }

    /// Delete orphaned repositories (repos with no config file and no packages)
    pub fn delete_orphaned(&self) -> Result<usize, IiError> {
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
        timestamp: Option<Timestamp>,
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
                params![url, repo_type, enabled as i32, Timestamp::now().to_rfc3339(), name],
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
                params![
                    repository_id,
                    key_id,
                    priority,
                    Timestamp::now().to_rfc3339()
                ],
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
                    id: row.get("id")?,
                    fingerprint: row.get("fingerprint")?,
                    key_id: row.get("key_id")?,
                    name: row.get("name")?,
                    email: row.get("email")?,
                    created_at: parse_datetime(row.get("created_at")?)?,
                    expires_at: parse_optional_datetime(row.get("expires_at")?)?,
                    revoked_at: parse_optional_datetime(row.get("revoked_at")?)?,
                    key_data: row.get("key_data")?,
                    trust_level: row.get("trust_level")?,
                    imported_at: parse_datetime(row.get("imported_at")?)?,
                    last_used_at: parse_optional_datetime(row.get("last_used_at")?)?,
                })
            })
            .to_db_result()?;

        let mut keys = Vec::new();
        for row in rows {
            keys.push(row.to_db_result()?);
        }
        Ok(keys)
    }

    fn row_to_repository(row: &rusqlite::Row) -> Result<Repository, rusqlite::Error> {
        let extra_json: Option<String> = row.get("extra")?;
        Ok(Repository {
            id: row.get("id")?,
            name: row.get("name")?,
            url: row.get("url")?,
            repo_type: row.get("repo_type")?,
            enabled: row.get::<_, i32>("enabled")? != 0,
            priority: row.get("priority")?,
            gpg_key_id: row.get("gpg_key_id")?,
            added_at: parse_datetime(row.get("added_at")?)?,
            last_refreshed_at: parse_optional_datetime(row.get("last_refreshed_at")?)?,
            last_refresh_status: row.get("last_refresh_status")?,
            config_path: row.get("config_path")?,
            last_synced_at: parse_optional_datetime(row.get("last_synced_at")?)?,
            sync_status: row.get("sync_status")?,
            distro: row.get("distro")?,
            suite: row.get("suite")?,
            allow_unsigned: row.get::<_, i32>("allow_unsigned")? != 0,
            extra: parse_extra::<RepositoryExtra>(extra_json),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    fn open_test_db() -> (NamedTempFile, Connection) {
        let temp = NamedTempFile::new().unwrap();
        let db = crate::core::db::open(temp.path()).unwrap();
        (temp, db)
    }

    #[test]
    fn test_repository_crud() {
        let (_temp, db) = open_test_db();
        let repo_mgr = RepositoryManager::new(&db);

        let id = repo_mgr
            .add_repository("test-repo", "https://example.com", "deb", 100, None)
            .unwrap();
        assert!(id > 0);

        let repo = repo_mgr.get_repository("test-repo").unwrap();
        assert!(repo.is_some());
        assert_eq!(repo.unwrap().name, "test-repo");

        let repos = repo_mgr.list_repositories().unwrap();
        assert_eq!(repos.len(), 1);

        repo_mgr.remove_repository("test-repo").unwrap();
        let repo = repo_mgr.get_repository("test-repo").unwrap();
        assert!(repo.is_none());
    }

    #[test]
    fn test_get_by_name() {
        let (_temp, db) = open_test_db();
        let repo_mgr = RepositoryManager::new(&db);

        repo_mgr
            .add_repository("test-repo", "https://example.com", "deb", 100, None)
            .unwrap();

        let repo = repo_mgr.get_by_name("test-repo").unwrap();
        assert!(repo.is_some());
        assert_eq!(repo.unwrap().name, "test-repo");

        let repo = repo_mgr.get_by_name("non-existent").unwrap();
        assert!(repo.is_none());
    }

    #[test]
    fn test_upsert_repository_insert() {
        let (_temp, db) = open_test_db();
        let repo_mgr = RepositoryManager::new(&db);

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
        let (_temp, db) = open_test_db();
        let repo_mgr = RepositoryManager::new(&db);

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

        assert_eq!(id1, id2);

        let repo = repo_mgr.get_repository("test-repo").unwrap().unwrap();
        assert_eq!(repo.url, "https://updated.com");
        assert_eq!(repo.repo_type, "rpm");
        assert_eq!(repo.priority, 200);
    }

    #[test]
    fn test_update_sync_status() {
        let (_temp, db) = open_test_db();
        let repo_mgr = RepositoryManager::new(&db);

        repo_mgr
            .add_repository("test-repo", "https://example.com", "deb", 100, None)
            .unwrap();

        let timestamp = Timestamp::now();
        repo_mgr
            .update_sync_status("test-repo", "drifted", Some(timestamp))
            .unwrap();

        let repo = repo_mgr.get_repository("test-repo").unwrap().unwrap();
        assert_eq!(repo.sync_status, "drifted");
        assert!(repo.last_synced_at.is_some());
    }

    #[test]
    fn test_delete_orphaned() {
        let (_temp, db) = open_test_db();
        let repo_mgr = RepositoryManager::new(&db);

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

        let deleted = repo_mgr.delete_orphaned().unwrap();
        assert_eq!(deleted, 1);

        let repo = repo_mgr.get_repository("repo-no-config").unwrap();
        assert!(repo.is_none());

        let repo = repo_mgr.get_repository("repo-with-config").unwrap();
        assert!(repo.is_some());
    }

    #[test]
    fn test_mark_orphaned() {
        let (_temp, db) = open_test_db();
        let repo_mgr = RepositoryManager::new(&db);

        repo_mgr
            .upsert_repository("orphan-repo", "https://example.com", "deb", 100, None, None)
            .unwrap();

        let repo = repo_mgr.get_repository("orphan-repo").unwrap().unwrap();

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

        let marked = repo_mgr.mark_orphaned().unwrap();
        assert_eq!(marked, 1);

        let repo = repo_mgr.get_repository("orphan-repo").unwrap().unwrap();
        assert_eq!(repo.sync_status, "orphaned");
    }

    #[test]
    fn test_mark_orphaned_no_packages() {
        let (_temp, db) = open_test_db();
        let repo_mgr = RepositoryManager::new(&db);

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

        let marked = repo_mgr.mark_orphaned().unwrap();
        assert_eq!(marked, 0);

        let repo = repo_mgr.get_repository("no-package-repo").unwrap().unwrap();
        assert_eq!(repo.sync_status, "synced");
    }

    #[test]
    fn test_delete_orphaned_with_packages() {
        let (_temp, db) = open_test_db();
        let repo_mgr = RepositoryManager::new(&db);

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

        let repo = repo_mgr
            .get_repository("repo-with-packages")
            .unwrap()
            .unwrap();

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

        let deleted = repo_mgr.delete_orphaned().unwrap();
        assert_eq!(deleted, 0);

        let repo = repo_mgr.get_repository("repo-with-packages").unwrap();
        assert!(repo.is_some());
    }
}
