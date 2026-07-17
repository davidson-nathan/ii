//! URL Package Details Repository for schema v5
//!
//! Repository for URL download-specific package metadata.

use rusqlite::{params, Connection};

use crate::core::errors::IiError;
use crate::core::models::UrlPackageDetails;
use crate::core::DbResultExt;

/// Repository for URL package details
pub struct UrlPackageDetailsRepository<'a> {
    db: &'a Connection,
}

impl<'a> UrlPackageDetailsRepository<'a> {
    /// Create a new URL package details repository
    pub fn new(db: &'a Connection) -> Self {
        Self { db }
    }

    /// Insert URL package details
    pub fn insert(&self, details: &UrlPackageDetails) -> Result<(), IiError> {
        self.db
            .execute(
                "INSERT INTO url_package_details (
                package_id, original_url, final_url, cached_file_path,
                content_type, checksum, checksum_type,
                download_etag, download_last_modified
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![
                    details.package_id,
                    details.original_url,
                    details.final_url,
                    details.cached_file_path,
                    details.content_type,
                    details.checksum,
                    details.checksum_type,
                    details.download_etag,
                    details.download_last_modified,
                ],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Upsert URL package details
    pub fn upsert(&self, details: &UrlPackageDetails) -> Result<(), IiError> {
        self.db
            .execute(
                "INSERT INTO url_package_details (
                package_id, original_url, final_url, cached_file_path,
                content_type, checksum, checksum_type,
                download_etag, download_last_modified
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(package_id)
            DO UPDATE SET
                original_url = excluded.original_url,
                final_url = excluded.final_url,
                cached_file_path = excluded.cached_file_path,
                content_type = excluded.content_type,
                checksum = excluded.checksum,
                checksum_type = excluded.checksum_type,
                download_etag = excluded.download_etag,
                download_last_modified = excluded.download_last_modified",
                params![
                    details.package_id,
                    details.original_url,
                    details.final_url,
                    details.cached_file_path,
                    details.content_type,
                    details.checksum,
                    details.checksum_type,
                    details.download_etag,
                    details.download_last_modified,
                ],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Get URL package details by package_id
    pub fn get_by_package_id(&self, package_id: i64) -> Result<Option<UrlPackageDetails>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT package_id, original_url, final_url, cached_file_path,
                       content_type, checksum, checksum_type,
                       download_etag, download_last_modified
                FROM url_package_details WHERE package_id = ?",
            )
            .to_db_result()?;

        let result = stmt.query_row([package_id], |row| {
            Ok(UrlPackageDetails {
                package_id: row.get("package_id")?,
                original_url: row.get("original_url")?,
                final_url: row.get("final_url")?,
                cached_file_path: row.get("cached_file_path")?,
                content_type: row.get("content_type")?,
                checksum: row.get("checksum")?,
                checksum_type: row.get("checksum_type")?,
                download_etag: row.get("download_etag")?,
                download_last_modified: row.get("download_last_modified")?,
            })
        });

        match result {
            Ok(details) => Ok(Some(details)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Delete URL package details by package_id
    pub fn delete(&self, package_id: i64) -> Result<(), IiError> {
        self.db
            .execute(
                "DELETE FROM url_package_details WHERE package_id = ?",
                [package_id],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Get all URL packages
    pub fn list_all(&self) -> Result<Vec<UrlPackageDetails>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT package_id, original_url, final_url, cached_file_path,
                       content_type, checksum, checksum_type,
                       download_etag, download_last_modified
                FROM url_package_details",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([], |row| {
                Ok(UrlPackageDetails {
                    package_id: row.get("package_id")?,
                    original_url: row.get("original_url")?,
                    final_url: row.get("final_url")?,
                    cached_file_path: row.get("cached_file_path")?,
                    content_type: row.get("content_type")?,
                    checksum: row.get("checksum")?,
                    checksum_type: row.get("checksum_type")?,
                    download_etag: row.get("download_etag")?,
                    download_last_modified: row.get("download_last_modified")?,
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
