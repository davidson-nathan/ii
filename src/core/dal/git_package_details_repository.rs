//! Git Package Details Repository for schema v5
//!
//! Repository for git-specific package metadata.

use rusqlite::{params, Connection};

use crate::core::errors::IiError;
use crate::core::models::GitPackageDetails;
use crate::core::DbResultExt;

/// Repository for git package details
pub struct GitPackageDetailsRepository<'a> {
    db: &'a Connection,
}

impl<'a> GitPackageDetailsRepository<'a> {
    /// Create a new git package details repository
    pub fn new(db: &'a Connection) -> Self {
        Self { db }
    }

    /// Insert git package details
    pub fn insert(&self, details: &GitPackageDetails) -> Result<(), IiError> {
        self.db
            .execute(
                "INSERT INTO git_package_details (
                package_id, repository_url, repository_owner, repository_name,
                branch, tag, commit_hash, asset_name, asset_format,
                checksum, checksum_type
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![
                    details.package_id,
                    details.repository_url,
                    details.repository_owner,
                    details.repository_name,
                    details.branch,
                    details.tag,
                    details.commit_hash,
                    details.asset_name,
                    details.asset_format,
                    details.checksum,
                    details.checksum_type,
                ],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Upsert git package details
    pub fn upsert(&self, details: &GitPackageDetails) -> Result<(), IiError> {
        self.db
            .execute(
                "INSERT INTO git_package_details (
                package_id, repository_url, repository_owner, repository_name,
                branch, tag, commit_hash, asset_name, asset_format,
                checksum, checksum_type
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(package_id)
            DO UPDATE SET
                repository_url = excluded.repository_url,
                repository_owner = excluded.repository_owner,
                repository_name = excluded.repository_name,
                branch = excluded.branch,
                tag = excluded.tag,
                commit_hash = excluded.commit_hash,
                asset_name = excluded.asset_name,
                asset_format = excluded.asset_format,
                checksum = excluded.checksum,
                checksum_type = excluded.checksum_type",
                params![
                    details.package_id,
                    details.repository_url,
                    details.repository_owner,
                    details.repository_name,
                    details.branch,
                    details.tag,
                    details.commit_hash,
                    details.asset_name,
                    details.asset_format,
                    details.checksum,
                    details.checksum_type,
                ],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Get git package details by package_id
    pub fn get_by_package_id(&self, package_id: i64) -> Result<Option<GitPackageDetails>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT package_id, repository_url, repository_owner, repository_name,
                       branch, tag, commit_hash, asset_name, asset_format,
                       checksum, checksum_type
                FROM git_package_details WHERE package_id = ?",
            )
            .to_db_result()?;

        let result = stmt.query_row([package_id], |row| {
            Ok(GitPackageDetails {
                package_id: row.get("package_id")?,
                repository_url: row.get("repository_url")?,
                repository_owner: row.get("repository_owner")?,
                repository_name: row.get("repository_name")?,
                branch: row.get("branch")?,
                tag: row.get("tag")?,
                commit_hash: row.get("commit_hash")?,
                asset_name: row.get("asset_name")?,
                asset_format: row.get("asset_format")?,
                checksum: row.get("checksum")?,
                checksum_type: row.get("checksum_type")?,
            })
        });

        match result {
            Ok(details) => Ok(Some(details)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Delete git package details by package_id
    pub fn delete(&self, package_id: i64) -> Result<(), IiError> {
        self.db
            .execute(
                "DELETE FROM git_package_details WHERE package_id = ?",
                [package_id],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Get all packages that have git details
    pub fn list_all(&self) -> Result<Vec<GitPackageDetails>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT package_id, repository_url, repository_owner, repository_name,
                       branch, tag, commit_hash, asset_name, asset_format,
                       checksum, checksum_type
                FROM git_package_details",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([], |row| {
                Ok(GitPackageDetails {
                    package_id: row.get("package_id")?,
                    repository_url: row.get("repository_url")?,
                    repository_owner: row.get("repository_owner")?,
                    repository_name: row.get("repository_name")?,
                    branch: row.get("branch")?,
                    tag: row.get("tag")?,
                    commit_hash: row.get("commit_hash")?,
                    asset_name: row.get("asset_name")?,
                    asset_format: row.get("asset_format")?,
                    checksum: row.get("checksum")?,
                    checksum_type: row.get("checksum_type")?,
                })
            })
            .to_db_result()?;

        let mut details = Vec::new();
        for row in rows {
            details.push(row.to_db_result()?);
        }

        Ok(details)
    }

    /// Get packages by repository URL
    pub fn get_by_url(&self, url: &str) -> Result<Vec<GitPackageDetails>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT package_id, repository_url, repository_owner, repository_name,
                       branch, tag, commit_hash, asset_name, asset_format,
                       checksum, checksum_type
                FROM git_package_details WHERE repository_url = ?",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([url], |row| {
                Ok(GitPackageDetails {
                    package_id: row.get("package_id")?,
                    repository_url: row.get("repository_url")?,
                    repository_owner: row.get("repository_owner")?,
                    repository_name: row.get("repository_name")?,
                    branch: row.get("branch")?,
                    tag: row.get("tag")?,
                    commit_hash: row.get("commit_hash")?,
                    asset_name: row.get("asset_name")?,
                    asset_format: row.get("asset_format")?,
                    checksum: row.get("checksum")?,
                    checksum_type: row.get("checksum_type")?,
                })
            })
            .to_db_result()?;

        let mut details = Vec::new();
        for row in rows {
            details.push(row.to_db_result()?);
        }

        Ok(details)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    #[test]
    fn test_insert_and_get() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        crate::core::schema::SchemaManager::initialize(&db).unwrap();

        // First create a package
        use crate::core::models::{Package, SourceType};
        let package_repo = crate::core::dal::PackageRepository::new(&db);
        let package = Package::new(
            "opencode".to_string(),
            "0.1.0".to_string(),
            SourceType::Github,
            "git-github".to_string(),
            "/opt/opencode".to_string(),
        );
        let pkg_id = package_repo.insert(&package).unwrap();

        // Now create git details
        let repo = GitPackageDetailsRepository::new(&db);
        let details = GitPackageDetails::new(pkg_id, "https://github.com/xyz/opencode".to_string());
        repo.insert(&details).unwrap();

        // Retrieve
        let retrieved = repo.get_by_package_id(pkg_id).unwrap();
        assert!(retrieved.is_some());
        assert_eq!(
            retrieved.unwrap().repository_url,
            "https://github.com/xyz/opencode"
        );
    }

    #[test]
    fn test_delete_cascades() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        crate::core::schema::SchemaManager::initialize(&db).unwrap();

        // Create package and details
        use crate::core::models::{Package, SourceType};
        let package_repo = crate::core::dal::PackageRepository::new(&db);
        let package = Package::new(
            "opencode".to_string(),
            "0.1.0".to_string(),
            SourceType::Github,
            "git-github".to_string(),
            "/opt/opencode".to_string(),
        );
        let pkg_id = package_repo.insert(&package).unwrap();

        let details_repo = GitPackageDetailsRepository::new(&db);
        let details = GitPackageDetails::new(pkg_id, "https://github.com/xyz/opencode".to_string());
        details_repo.insert(&details).unwrap();

        // Delete package should cascade
        package_repo.delete(pkg_id).unwrap();

        let retrieved = details_repo.get_by_package_id(pkg_id).unwrap();
        assert!(retrieved.is_none());
    }
}
