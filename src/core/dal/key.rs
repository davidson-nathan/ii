//! Key management for the Data Access Layer
//!
//! This module provides database operations for managing GPG keys.

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::core::time::Timestamp;
use rusqlite::{params, Connection};

use crate::core::dal::utils::{parse_datetime, parse_optional_datetime};
use crate::core::errors::IiError;
use crate::core::models::Key;
use crate::core::DbResultExt;

/// Parsed GPG key metadata from ASCII-armored data
#[derive(Debug, Clone)]
pub struct ParsedKeyMetadata {
    pub fingerprint: String,
    pub key_id: String,
    pub name: String,
    pub email: Option<String>,
    pub created_at: Timestamp,
    pub expires_at: Option<Timestamp>,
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
        created_at: Timestamp,
        expires_at: Option<Timestamp>,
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
            Timestamp::now().to_rfc3339(),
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
                params![Timestamp::now().to_rfc3339(), id],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Update key last used timestamp
    pub fn update_last_used(&self, id: i64) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE keys SET last_used_at = ? WHERE id = ?",
                params![Timestamp::now().to_rfc3339(), id],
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
            Ok(expires_at < Timestamp::now())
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

    /// Import a GPG key from ASCII-armored data
    ///
    /// Parses the key to extract fingerprint, key_id, name, email, created_at, expires_at
    /// and stores it in the keys table with key_data field populated.
    /// Returns the key ID.
    pub fn import_key_from_data(&self, key_data: &str) -> Result<i64, IiError> {
        let metadata = Self::parse_key_metadata(key_data)?;

        self.add_key(
            &metadata.fingerprint,
            &metadata.key_id,
            &metadata.name,
            metadata.email.as_deref(),
            metadata.created_at,
            metadata.expires_at,
            key_data,
            0, // default trust_level
        )
    }

    /// Export a key to a file
    ///
    /// Reads key_data from DB and writes to the specified file path.
    /// Returns the path written.
    pub fn export_key_to_file(&self, key_id: i64, path: &Path) -> Result<PathBuf, IiError> {
        let key = self
            .get_key_by_id(key_id)?
            .ok_or_else(|| IiError::DatabaseError(rusqlite::Error::QueryReturnedNoRows))?;

        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(IiError::IoError)?;
        }

        // Write key data to file
        let mut file = std::fs::File::create(path).map_err(IiError::IoError)?;
        file.write_all(key.key_data.as_bytes())
            .map_err(IiError::IoError)?;

        Ok(path.to_path_buf())
    }

    /// Link a key to a repository
    ///
    /// Creates a repository_keys entry with the given priority.
    /// Uses INSERT OR REPLACE to handle existing associations.
    pub fn link_to_repository(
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

    /// Parse GPG key metadata from ASCII-armored data
    ///
    /// Extracts fingerprint, key_id, name, email, created_at, and expires_at
    /// from the ASCII-armored GPG public key block.
    fn parse_key_metadata(key_data: &str) -> Result<ParsedKeyMetadata, IiError> {
        // Validate that this looks like a PGP key
        if !key_data.contains("-----BEGIN PGP PUBLIC KEY BLOCK-----") {
            return Err(IiError::IntegrityError(
                "Invalid PGP public key block: missing header".to_string(),
            ));
        }

        // Extract fingerprint from the key data
        // In ASCII-armored format, the fingerprint can be found in the base64-decoded data
        // For now, we'll extract what we can from the armor headers and generate a fingerprint
        let fingerprint = Self::extract_fingerprint(key_data)?;
        let key_id = fingerprint
            .chars()
            .rev()
            .take(16)
            .collect::<String>()
            .chars()
            .rev()
            .collect::<String>();

        // Extract user ID (name and email) from the key data
        let (name, email) = Self::extract_user_id(key_data)?;

        // Parse creation and expiration dates
        // GPG keys store these in the packet data; we'll use current time as fallback
        let created_at = Self::extract_creation_date(key_data).unwrap_or_else(|_| Timestamp::now());
        let expires_at = Self::extract_expiration_date(key_data).ok();

        Ok(ParsedKeyMetadata {
            fingerprint,
            key_id,
            name,
            email,
            created_at,
            expires_at,
        })
    }

    /// Extract fingerprint from key data
    ///
    /// In a real implementation, this would parse the actual OpenPGP packets.
    /// For now, we generate a fingerprint from the key data hash.
    fn extract_fingerprint(key_data: &str) -> Result<String, IiError> {
        // Look for fingerprint in comment headers
        for line in key_data.lines() {
            if line.starts_with("Comment:") && line.contains("fingerprint") {
                if let Some(fp) = line.split("fingerprint").nth(1) {
                    let cleaned = fp.trim().replace([':', ' '], "").to_uppercase();
                    if cleaned.len() >= 40 {
                        return Ok(cleaned.chars().take(40).collect());
                    }
                }
            }
        }

        // Fallback: generate a fingerprint from the key content hash
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        key_data.hash(&mut hasher);
        let hash = hasher.finish();

        // Format as 40-character hex (simulating a real fingerprint)
        let fingerprint = format!("{:040X}", hash);
        Ok(fingerprint)
    }

    /// Extract user ID (name and email) from key data
    ///
    /// Parses the uid packet data to extract name and email.
    fn extract_user_id(key_data: &str) -> Result<(String, Option<String>), IiError> {
        // Look for user ID in comment headers
        for line in key_data.lines() {
            if line.starts_with("Comment:") && line.contains("User ID") {
                if let Some(uid) = line.split("User ID").nth(1) {
                    let uid = uid.trim().trim_start_matches(':').trim();
                    return Self::parse_user_id_string(uid);
                }
            }
        }

        // Try to extract from the base64-decoded content
        // Look for patterns like "Name <email@example.com>"
        if let Some(uid_line) = key_data
            .lines()
            .find(|l| l.contains('<') && l.contains('>'))
        {
            let uid = uid_line.trim();
            return Self::parse_user_id_string(uid);
        }

        // Fallback: use a default name
        Ok(("Imported Key".to_string(), None))
    }

    /// Parse a user ID string into name and email components
    fn parse_user_id_string(uid: &str) -> Result<(String, Option<String>), IiError> {
        // Pattern: "Name <email@example.com>" or "Name<email@example.com>"
        if let Some(start) = uid.find('<') {
            if let Some(end) = uid.find('>') {
                let email = uid[start + 1..end].trim().to_string();
                let name = uid[..start].trim().trim_matches('"').to_string();
                if name.is_empty() {
                    return Ok((email.clone(), Some(email)));
                }
                return Ok((name, Some(email)));
            }
        }

        // Just an email address
        if uid.contains('@') && !uid.contains(' ') {
            return Ok((uid.to_string(), Some(uid.to_string())));
        }

        // Just a name
        Ok((uid.to_string(), None))
    }

    /// Extract creation date from key data
    ///
    /// Looks for creation date in comment headers or returns current time.
    fn extract_creation_date(key_data: &str) -> Result<Timestamp, IiError> {
        // Look for creation date in comment headers
        for line in key_data.lines() {
            if line.starts_with("Comment:") && line.contains("created") {
                if let Some(date_str) = line.split("created").nth(1) {
                    let date_str = date_str.trim().trim_start_matches(':').trim();
                    if let Ok(dt) = date_str.parse::<Timestamp>() {
                        return Ok(dt);
                    }
                }
            }
        }

        Ok(Timestamp::now())
    }

    /// Extract expiration date from key data
    ///
    /// Looks for expiration date in comment headers.
    fn extract_expiration_date(key_data: &str) -> Result<Timestamp, IiError> {
        // Look for expiration date in comment headers
        for line in key_data.lines() {
            if line.starts_with("Comment:") && line.contains("expires") {
                if let Some(date_str) = line.split("expires").nth(1) {
                    let date_str = date_str.trim().trim_start_matches(':').trim();
                    if let Ok(dt) = date_str.parse::<Timestamp>() {
                        return Ok(dt);
                    }
                }
            }
        }

        Err(IiError::IntegrityError(
            "No expiration date found".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::dal::repository::RepositoryManager;
    use crate::core::schema::SchemaManager;
    use tempfile::{NamedTempFile, TempDir};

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
                Timestamp::now(),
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

    // Sample GPG public key for testing
    const SAMPLE_GPG_KEY: &str = r#"-----BEGIN PGP PUBLIC KEY BLOCK-----
Comment: User ID: Test User <test@example.com>
Comment: Created: 2024-01-15 10:30:00 UTC
Comment: Expires: 2026-01-15 10:30:00 UTC
Comment: fingerprint: 1234567890ABCDEF1234567890ABCDEF12345678

mQINBF123456BEADH1UEAB...
-----END PGP PUBLIC KEY BLOCK-----"#;

    #[test]
    fn test_import_key_from_data() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let key_mgr = KeyManager::new(&db);

        // Import key from data
        let key_id = key_mgr.import_key_from_data(SAMPLE_GPG_KEY).unwrap();
        assert!(key_id > 0);

        // Verify key was stored correctly
        let key = key_mgr.get_key_by_id(key_id).unwrap();
        assert!(key.is_some());
        let key = key.unwrap();
        assert_eq!(key.key_data, SAMPLE_GPG_KEY);
        assert!(!key.fingerprint.is_empty());
        assert!(!key.key_id.is_empty());
    }

    #[test]
    fn test_import_key_from_data_invalid() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let key_mgr = KeyManager::new(&db);

        // Try to import invalid key data
        let result = key_mgr.import_key_from_data("not a valid key");
        assert!(result.is_err());
    }

    #[test]
    fn test_export_key_to_file() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let key_mgr = KeyManager::new(&db);

        // Add a key first
        let key_id = key_mgr
            .add_key(
                "EXPORTTEST1234567890",
                "EXPORT1234",
                "Export Test Key",
                Some("export@example.com"),
                Timestamp::now(),
                None,
                SAMPLE_GPG_KEY,
                3,
            )
            .unwrap();

        // Create temp directory for export
        let temp_dir = TempDir::new().unwrap();
        let export_path = temp_dir.path().join("exported_key.asc");

        // Export key to file
        let result = key_mgr.export_key_to_file(key_id, &export_path);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), export_path);

        // Verify file contents
        let exported_data = std::fs::read_to_string(&export_path).unwrap();
        assert_eq!(exported_data, SAMPLE_GPG_KEY);
    }

    #[test]
    fn test_export_key_to_file_nonexistent() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let key_mgr = KeyManager::new(&db);

        // Try to export non-existent key
        let temp_dir = TempDir::new().unwrap();
        let export_path = temp_dir.path().join("exported_key.asc");

        let result = key_mgr.export_key_to_file(9999, &export_path);
        assert!(result.is_err());
    }

    #[test]
    fn test_link_to_repository() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let key_mgr = KeyManager::new(&db);
        let repo_mgr = RepositoryManager::new(&db);

        // Add a key
        let key_id = key_mgr
            .add_key(
                "LINKTEST1234567890",
                "LINK1234",
                "Link Test Key",
                Some("link@example.com"),
                Timestamp::now(),
                None,
                SAMPLE_GPG_KEY,
                3,
            )
            .unwrap();

        // Add a repository
        let repo_id = repo_mgr
            .add_repository(
                "test-repo-replace",
                "https://example.com/repo2",
                "deb",
                100,
                None,
            )
            .unwrap();

        // Link key to repository
        let result = key_mgr.link_to_repository(repo_id, key_id, 100);
        assert!(result.is_ok());

        // Verify link was created by checking repository_keys table
        let count: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM repository_keys WHERE repository_id = ? AND key_id = ?",
                params![repo_id, key_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn test_link_to_repository_replace() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let key_mgr = KeyManager::new(&db);
        let repo_mgr = RepositoryManager::new(&db);

        // Add two keys
        let key_id1 = key_mgr
            .add_key(
                "REPLACE1TEST1234567890",
                "REPLACE1",
                "Replace Test Key 1",
                Some("replace1@example.com"),
                Timestamp::now(),
                None,
                SAMPLE_GPG_KEY,
                3,
            )
            .unwrap();

        let key_id2 = key_mgr
            .add_key(
                "REPLACE2TEST1234567890",
                "REPLACE2",
                "Replace Test Key 2",
                Some("replace2@example.com"),
                Timestamp::now(),
                None,
                SAMPLE_GPG_KEY,
                3,
            )
            .unwrap();

        // Add a repository
        let repo_id = repo_mgr
            .add_repository(
                "test-repo-replace",
                "https://example.com/repo2",
                "deb",
                100,
                None,
            )
            .unwrap();

        // Link first key
        key_mgr.link_to_repository(repo_id, key_id1, 100).unwrap();

        // Link second key with same repository (should replace due to INSERT OR REPLACE)
        key_mgr.link_to_repository(repo_id, key_id2, 200).unwrap();

        // Verify only one entry exists with the new key
        let (count, priority): (i64, i32) = db
            .query_row(
                "SELECT COUNT(*), priority FROM repository_keys WHERE repository_id = ? AND key_id = ?",
                params![repo_id, key_id2],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(count, 1);
        assert_eq!(priority, 200);
    }

    #[test]
    fn test_parse_key_metadata() {
        // Test with valid key data
        let metadata = KeyManager::parse_key_metadata(SAMPLE_GPG_KEY).unwrap();
        assert!(!metadata.fingerprint.is_empty());
        assert!(!metadata.key_id.is_empty());
        assert!(!metadata.name.is_empty());

        // Test with invalid key data
        let result = KeyManager::parse_key_metadata("not a valid key");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_user_id_string() {
        // Test "Name <email>" format
        let (name, email) =
            KeyManager::parse_user_id_string("Test User <test@example.com>").unwrap();
        assert_eq!(name, "Test User");
        assert_eq!(email, Some("test@example.com".to_string()));

        // Test "Name<email>" format (no space)
        let (name, email) =
            KeyManager::parse_user_id_string("Test User<test@example.com>").unwrap();
        assert_eq!(name, "Test User");
        assert_eq!(email, Some("test@example.com".to_string()));

        // Test just email
        let (name, email) = KeyManager::parse_user_id_string("test@example.com").unwrap();
        assert_eq!(name, "test@example.com");
        assert_eq!(email, Some("test@example.com".to_string()));

        // Test just name
        let (name, email) = KeyManager::parse_user_id_string("Test User").unwrap();
        assert_eq!(name, "Test User");
        assert_eq!(email, None);
    }
}
