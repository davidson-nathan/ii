//! Tar Package Details Repository for schema v5
//!
//! Repository for tar/archive-specific package metadata.

use rusqlite::{params, Connection};

use crate::core::errors::IiError;
use crate::core::models::TarPackageDetails;
use crate::core::DbResultExt;

/// Repository for tar package details
pub struct TarPackageDetailsRepository<'a> {
    db: &'a Connection,
}

impl<'a> TarPackageDetailsRepository<'a> {
    /// Create a new tar package details repository
    pub fn new(db: &'a Connection) -> Self {
        Self { db }
    }

    /// Insert tar package details
    pub fn insert(&self, details: &TarPackageDetails) -> Result<(), IiError> {
        self.db
            .execute(
                "INSERT INTO tar_package_details (
                package_id, source_url, archive_path, archive_format,
                checksum, checksum_type, extracted_root
            ) VALUES (?, ?, ?, ?, ?, ?, ?)",
                params![
                    details.package_id,
                    details.source_url,
                    details.archive_path,
                    details.archive_format,
                    details.checksum,
                    details.checksum_type,
                    details.extracted_root,
                ],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Upsert tar package details
    pub fn upsert(&self, details: &TarPackageDetails) -> Result<(), IiError> {
        self.db
            .execute(
                "INSERT INTO tar_package_details (
                package_id, source_url, archive_path, archive_format,
                checksum, checksum_type, extracted_root
            )
            VALUES (?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(package_id)
            DO UPDATE SET
                source_url = excluded.source_url,
                archive_path = excluded.archive_path,
                archive_format = excluded.archive_format,
                checksum = excluded.checksum,
                checksum_type = excluded.checksum_type,
                extracted_root = excluded.extracted_root",
                params![
                    details.package_id,
                    details.source_url,
                    details.archive_path,
                    details.archive_format,
                    details.checksum,
                    details.checksum_type,
                    details.extracted_root,
                ],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Get tar package details by package_id
    pub fn get_by_package_id(&self, package_id: i64) -> Result<Option<TarPackageDetails>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT package_id, source_url, archive_path, archive_format,
                       checksum, checksum_type, extracted_root
                FROM tar_package_details WHERE package_id = ?",
            )
            .to_db_result()?;

        let result = stmt.query_row([package_id], |row| {
            Ok(TarPackageDetails {
                package_id: row.get("package_id")?,
                source_url: row.get("source_url")?,
                archive_path: row.get("archive_path")?,
                archive_format: row.get("archive_format")?,
                checksum: row.get("checksum")?,
                checksum_type: row.get("checksum_type")?,
                extracted_root: row.get("extracted_root")?,
            })
        });

        match result {
            Ok(details) => Ok(Some(details)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Delete tar package details by package_id
    pub fn delete(&self, package_id: i64) -> Result<(), IiError> {
        self.db
            .execute(
                "DELETE FROM tar_package_details WHERE package_id = ?",
                [package_id],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Get all packages that have tar details
    pub fn list_all(&self) -> Result<Vec<TarPackageDetails>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT package_id, source_url, archive_path, archive_format,
                       checksum, checksum_type, extracted_root
                FROM tar_package_details",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([], |row| {
                Ok(TarPackageDetails {
                    package_id: row.get("package_id")?,
                    source_url: row.get("source_url")?,
                    archive_path: row.get("archive_path")?,
                    archive_format: row.get("archive_format")?,
                    checksum: row.get("checksum")?,
                    checksum_type: row.get("checksum_type")?,
                    extracted_root: row.get("extracted_root")?,
                })
            })
            .to_db_result()?;

        let mut details = Vec::new();
        for row in rows {
            details.push(row.to_db_result()?);
        }

        Ok(details)
    }

    /// Get packages by source URL
    pub fn get_by_url(&self, url: &str) -> Result<Option<TarPackageDetails>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT package_id, source_url, archive_path, archive_format,
                       checksum, checksum_type, extracted_root
                FROM tar_package_details WHERE source_url = ?",
            )
            .to_db_result()?;

        let result = stmt.query_row([url], |row| {
            Ok(TarPackageDetails {
                package_id: row.get("package_id")?,
                source_url: row.get("source_url")?,
                archive_path: row.get("archive_path")?,
                archive_format: row.get("archive_format")?,
                checksum: row.get("checksum")?,
                checksum_type: row.get("checksum_type")?,
                extracted_root: row.get("extracted_root")?,
            })
        });

        match result {
            Ok(details) => Ok(Some(details)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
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
            "mytool".to_string(),
            "1.0.0".to_string(),
            SourceType::Tar,
            "local-tar".to_string(),
            "/opt/mytool".to_string(),
        );
        let pkg_id = package_repo.insert(&package).unwrap();

        // Now create tar details
        let repo = TarPackageDetailsRepository::new(&db);
        let details = TarPackageDetails::new(
            pkg_id,
            "https://example.com/mytool.tar.gz".to_string(),
            "abc123".to_string(),
        );
        repo.insert(&details).unwrap();

        // Retrieve
        let retrieved = repo.get_by_package_id(pkg_id).unwrap();
        assert!(retrieved.is_some());
    }
}
