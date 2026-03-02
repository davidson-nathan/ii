//! Data Access Layer for repositories and keys
//!
//! This module provides high-level abstractions for managing repositories
//! and GPG keys with proper referential integrity.

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};

use crate::core::errors::IiError;
use crate::core::DbResultExt;

/// Repository information
#[derive(Debug, Clone)]
pub struct Repository {
    pub id: i64,
    pub name: String,
    pub url: String,
    pub repo_type: String,
    pub enabled: bool,
    pub priority: i32,
    pub gpg_key_id: Option<i64>,
    pub added_at: DateTime<Utc>,
    pub last_refreshed_at: Option<DateTime<Utc>>,
    pub last_refresh_status: Option<String>,
    pub metadata: Option<String>,
}

/// GPG key information
#[derive(Debug, Clone)]
pub struct Key {
    pub id: i64,
    pub fingerprint: String,
    pub key_id: String,
    pub name: String,
    pub email: Option<String>,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub key_data: String,
    pub trust_level: i32,
    pub imported_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

/// Repository-Key association
#[derive(Debug, Clone)]
pub struct RepositoryKey {
    pub repository_id: i64,
    pub key_id: i64,
    pub priority: i32,
    pub added_at: DateTime<Utc>,
}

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
                    added_at, last_refreshed_at, last_refresh_status, metadata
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
                metadata: row.get(10)?,
            })
        });

        match result {
            Ok(repo) => Ok(Some(repo)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Get a repository by ID
    pub fn get_repository_by_id(&self, id: i64) -> Result<Option<Repository>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, name, url, repo_type, enabled, priority, gpg_key_id,
                    added_at, last_refreshed_at, last_refresh_status, metadata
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
                metadata: row.get(10)?,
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
                    added_at, last_refreshed_at, last_refresh_status, metadata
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
                    metadata: row.get(10)?,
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
                    added_at, last_refreshed_at, last_refresh_status, metadata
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
                    metadata: row.get(10)?,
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
        let mut stmt = self.db.prepare(
            "SELECT k.id, k.fingerprint, k.key_id, k.name, k.email, k.created_at,
                    k.expires_at, k.revoked_at, k.key_data, k.trust_level, k.imported_at, k.last_used_at
             FROM keys k
             JOIN repository_keys rk ON k.id = rk.key_id
             WHERE rk.repository_id = ?
             ORDER BY rk.priority DESC"
        ).to_db_result()?;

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

/// Key manager for database operations
pub struct KeyManager<'a> {
    db: &'a Connection,
}

impl<'a> KeyManager<'a> {
    /// Create a new key manager
    pub fn new(db: &'a Connection) -> Self {
        Self { db }
    }

    /// Add a new GPG key
    #[allow(clippy::too_many_arguments)]
    pub fn add_key(
        &self,
        fingerprint: &str,
        key_id: &str,
        name: &str,
        email: Option<&str>,
        created_at: DateTime<Utc>,
        expires_at: Option<DateTime<Utc>>,
        key_data: &str,
        trust_level: i32,
    ) -> Result<i64, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "INSERT INTO keys (fingerprint, key_id, name, email, created_at, expires_at,
                              key_data, trust_level, imported_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .to_db_result()?;

        stmt.execute(params![
            fingerprint,
            key_id,
            name,
            email,
            created_at.to_rfc3339(),
            expires_at.map(|d| d.to_rfc3339()),
            key_data,
            trust_level,
            Utc::now().to_rfc3339(),
        ])
        .to_db_result()?;

        Ok(self.db.last_insert_rowid())
    }

    /// Get a key by fingerprint
    pub fn get_key_by_fingerprint(&self, fingerprint: &str) -> Result<Option<Key>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, fingerprint, key_id, name, email, created_at, expires_at,
                    revoked_at, key_data, trust_level, imported_at, last_used_at
             FROM keys WHERE fingerprint = ?",
            )
            .to_db_result()?;

        let result = stmt.query_row([fingerprint], |row| {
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
        });

        match result {
            Ok(key) => Ok(Some(key)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Get a key by ID
    pub fn get_key_by_id(&self, id: i64) -> Result<Option<Key>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, fingerprint, key_id, name, email, created_at, expires_at,
                    revoked_at, key_data, trust_level, imported_at, last_used_at
             FROM keys WHERE id = ?",
            )
            .to_db_result()?;

        let result = stmt.query_row([id], |row| {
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
        });

        match result {
            Ok(key) => Ok(Some(key)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// List all keys
    pub fn list_keys(&self) -> Result<Vec<Key>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, fingerprint, key_id, name, email, created_at, expires_at,
                    revoked_at, key_data, trust_level, imported_at, last_used_at
             FROM keys ORDER BY imported_at DESC",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([], |row| {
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

    /// Remove a key (will fail if used by repositories)
    pub fn remove_key(&self, id: i64) -> Result<(), IiError> {
        self.db
            .execute("DELETE FROM keys WHERE id = ?", [id])
            .to_db_result()?;
        Ok(())
    }

    /// Mark a key as revoked
    pub fn revoke_key(&self, id: i64) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE keys SET revoked_at = ? WHERE id = ?",
                params![Utc::now().to_rfc3339(), id],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Update key last used timestamp
    pub fn update_last_used(&self, id: i64) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE keys SET last_used_at = ? WHERE id = ?",
                params![Utc::now().to_rfc3339(), id],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Check if a key is expired
    pub fn is_key_expired(&self, id: i64) -> Result<bool, IiError> {
        let key = self
            .get_key_by_id(id)?
            .ok_or_else(|| IiError::DatabaseError(rusqlite::Error::QueryReturnedNoRows))?;

        if let Some(expires_at) = key.expires_at {
            Ok(expires_at < Utc::now())
        } else {
            Ok(false)
        }
    }

    /// Check if a key is revoked
    pub fn is_key_revoked(&self, id: i64) -> Result<bool, IiError> {
        let key = self
            .get_key_by_id(id)?
            .ok_or_else(|| IiError::DatabaseError(rusqlite::Error::QueryReturnedNoRows))?;

        Ok(key.revoked_at.is_some())
    }
}

/// Helper function to parse datetime strings
fn parse_datetime(s: String) -> Result<DateTime<Utc>, rusqlite::Error> {
    s.parse()
        .map_err(|e: chrono::ParseError| rusqlite::Error::ToSqlConversionFailure(e.into()))
}

/// Helper function to parse optional datetime strings
fn parse_optional_datetime(s: Option<String>) -> Result<Option<DateTime<Utc>>, rusqlite::Error> {
    match s {
        Some(s) => parse_datetime(s).map(Some),
        None => Ok(None),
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
    fn test_key_crud() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let key_mgr = KeyManager::new(&db);

        // Add key
        let id = key_mgr
            .add_key(
                "ABCDEF1234567890",
                "ABCD1234",
                "Test Key",
                Some("test@example.com"),
                Utc::now(),
                None,
                "-----BEGIN PGP PUBLIC KEY BLOCK-----\n-----END PGP PUBLIC KEY BLOCK-----",
                3,
            )
            .unwrap();
        assert!(id > 0);

        // Get key
        let key = key_mgr.get_key_by_fingerprint("ABCDEF1234567890").unwrap();
        assert!(key.is_some());
        assert_eq!(key.unwrap().name, "Test Key");

        // List keys
        let keys = key_mgr.list_keys().unwrap();
        assert_eq!(keys.len(), 1);
    }
}
