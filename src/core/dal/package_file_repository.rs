//! Package File Repository for schema v5
//!
//! Repository for tracking file ownership across all package types.

use rusqlite::{params, Connection};
use std::str::FromStr;

use crate::core::errors::IiError;
use crate::core::models::{FileType, PackageFile};
use crate::core::DbResultExt;

/// Repository for package files
pub struct PackageFileRepository<'a> {
    db: &'a Connection,
}

impl<'a> PackageFileRepository<'a> {
    /// Create a new package file repository
    pub fn new(db: &'a Connection) -> Self {
        Self { db }
    }

    /// Insert a package file
    pub fn insert(&self, file: &PackageFile) -> Result<i64, IiError> {
        self.db
            .execute(
                "INSERT INTO package_files (
                package_id, file_path, file_type,
                checksum, checksum_type, permissions, size, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                params![
                    file.package_id,
                    file.file_path,
                    file.file_type.as_str(),
                    file.checksum,
                    file.checksum_type,
                    file.permissions,
                    file.size,
                    file.created_at.to_rfc3339(),
                ],
            )
            .to_db_result()?;

        Ok(self.db.last_insert_rowid())
    }

    /// Insert multiple package files at once
    pub fn insert_batch(&self, files: &[PackageFile]) -> Result<Vec<i64>, IiError> {
        let mut ids = Vec::with_capacity(files.len());

        for file in files {
            let id = self.insert(file)?;
            ids.push(id);
        }

        Ok(ids)
    }

    /// Get file by ID
    pub fn get_by_id(&self, id: i64) -> Result<Option<PackageFile>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, package_id, file_path, file_type,
                       checksum, checksum_type, permissions, size, created_at
                FROM package_files WHERE id = ?",
            )
            .to_db_result()?;

        let result = stmt.query_row([id], |row| {
            Ok(PackageFile {
                id: row.get("id")?,
                package_id: row.get("package_id")?,
                file_path: row.get("file_path")?,
                file_type: FileType::from_str(&row.get::<_, String>("file_type")?)
                    .map_err(|_| rusqlite::Error::InvalidQuery)?,
                checksum: row.get("checksum")?,
                checksum_type: row.get("checksum_type")?,
                permissions: row.get("permissions")?,
                size: row.get("size")?,
                created_at: crate::core::dal::utils::parse_datetime(row.get("created_at")?)
                    .map_err(|_| rusqlite::Error::InvalidQuery)?,
            })
        });

        match result {
            Ok(file) => Ok(Some(file)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// List files for a package
    pub fn list_by_package_id(&self, package_id: i64) -> Result<Vec<PackageFile>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, package_id, file_path, file_type,
                       checksum, checksum_type, permissions, size, created_at
                FROM package_files WHERE package_id = ?
                ORDER BY file_path",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([package_id], |row| {
                Ok(PackageFile {
                    id: row.get("id")?,
                    package_id: row.get("package_id")?,
                    file_path: row.get("file_path")?,
                    file_type: FileType::from_str(&row.get::<_, String>("file_type")?)
                        .map_err(|_| rusqlite::Error::InvalidQuery)?,
                    checksum: row.get("checksum")?,
                    checksum_type: row.get("checksum_type")?,
                    permissions: row.get("permissions")?,
                    size: row.get("size")?,
                    created_at: crate::core::dal::utils::parse_datetime(row.get("created_at")?)
                        .map_err(|_| rusqlite::Error::InvalidQuery)?,
                })
            })
            .to_db_result()?;

        let mut files = Vec::new();
        for row in rows {
            files.push(row.to_db_result()?);
        }

        Ok(files)
    }

    /// Find file owner by path
    pub fn find_owner(&self, file_path: &str) -> Result<Option<PackageFile>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, package_id, file_path, file_type,
                       checksum, checksum_type, permissions, size, created_at
                FROM package_files WHERE file_path = ?",
            )
            .to_db_result()?;

        let result = stmt.query_row([file_path], |row| {
            Ok(PackageFile {
                id: row.get("id")?,
                package_id: row.get("package_id")?,
                file_path: row.get("file_path")?,
                file_type: FileType::from_str(&row.get::<_, String>("file_type")?)
                    .map_err(|_| rusqlite::Error::InvalidQuery)?,
                checksum: row.get("checksum")?,
                checksum_type: row.get("checksum_type")?,
                permissions: row.get("permissions")?,
                size: row.get("size")?,
                created_at: crate::core::dal::utils::parse_datetime(row.get("created_at")?)
                    .map_err(|_| rusqlite::Error::InvalidQuery)?,
            })
        });

        match result {
            Ok(file) => Ok(Some(file)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Delete all files for a package
    pub fn delete_by_package_id(&self, package_id: i64) -> Result<(), IiError> {
        self.db
            .execute(
                "DELETE FROM package_files WHERE package_id = ?",
                [package_id],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Count files for a package
    pub fn count_by_package_id(&self, package_id: i64) -> Result<i64, IiError> {
        self.db
            .query_row(
                "SELECT COUNT(*) FROM package_files WHERE package_id = ?",
                [package_id],
                |row| row.get(0),
            )
            .to_db_result()
    }
}
