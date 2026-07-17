//! Package Binary Repository for schema v5
//!
//! Repository for tracking binaries/symlinks across all package types.

use rusqlite::{params, Connection};

use crate::core::errors::IiError;
use crate::core::models::PackageBinary;
use crate::core::DbResultExt;

/// Repository for package binaries
pub struct PackageBinaryRepository<'a> {
    db: &'a Connection,
}

impl<'a> PackageBinaryRepository<'a> {
    /// Create a new package binary repository
    pub fn new(db: &'a Connection) -> Self {
        Self { db }
    }

    /// Insert a package binary
    pub fn insert(&self, binary: &PackageBinary) -> Result<i64, IiError> {
        self.db
            .execute(
                "INSERT INTO package_binaries (
                package_id, binary_name, target_path, symlink_path, is_primary
            ) VALUES (?, ?, ?, ?, ?)",
                params![
                    binary.package_id,
                    binary.binary_name,
                    binary.target_path,
                    binary.symlink_path,
                    binary.is_primary as i32,
                ],
            )
            .to_db_result()?;

        Ok(self.db.last_insert_rowid())
    }

    /// Insert multiple binaries at once
    pub fn insert_batch(&self, binaries: &[PackageBinary]) -> Result<Vec<i64>, IiError> {
        let mut ids = Vec::with_capacity(binaries.len());

        for binary in binaries {
            let id = self.insert(binary)?;
            ids.push(id);
        }

        Ok(ids)
    }

    /// Get binary by ID
    pub fn get_by_id(&self, id: i64) -> Result<Option<PackageBinary>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, package_id, binary_name, target_path, symlink_path, is_primary
                FROM package_binaries WHERE id = ?",
            )
            .to_db_result()?;

        let result = stmt.query_row([id], |row| {
            Ok(PackageBinary {
                id: row.get("id")?,
                package_id: row.get("package_id")?,
                binary_name: row.get("binary_name")?,
                target_path: row.get("target_path")?,
                symlink_path: row.get("symlink_path")?,
                is_primary: row.get::<_, i32>("is_primary")? != 0,
            })
        });

        match result {
            Ok(binary) => Ok(Some(binary)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// List binaries for a package
    pub fn list_by_package_id(&self, package_id: i64) -> Result<Vec<PackageBinary>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, package_id, binary_name, target_path, symlink_path, is_primary
                FROM package_binaries WHERE package_id = ?
                ORDER BY is_primary DESC, binary_name",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([package_id], |row| {
                Ok(PackageBinary {
                    id: row.get("id")?,
                    package_id: row.get("package_id")?,
                    binary_name: row.get("binary_name")?,
                    target_path: row.get("target_path")?,
                    symlink_path: row.get("symlink_path")?,
                    is_primary: row.get::<_, i32>("is_primary")? != 0,
                })
            })
            .to_db_result()?;

        let mut binaries = Vec::new();
        for row in rows {
            binaries.push(row.to_db_result()?);
        }

        Ok(binaries)
    }

    /// Get binary by symlink path
    pub fn get_by_symlink(&self, symlink_path: &str) -> Result<Option<PackageBinary>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, package_id, binary_name, target_path, symlink_path, is_primary
                FROM package_binaries WHERE symlink_path = ?",
            )
            .to_db_result()?;

        let result = stmt.query_row([symlink_path], |row| {
            Ok(PackageBinary {
                id: row.get("id")?,
                package_id: row.get("package_id")?,
                binary_name: row.get("binary_name")?,
                target_path: row.get("target_path")?,
                symlink_path: row.get("symlink_path")?,
                is_primary: row.get::<_, i32>("is_primary")? != 0,
            })
        });

        match result {
            Ok(binary) => Ok(Some(binary)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Get binaries by binary name
    pub fn get_by_binary_name(&self, binary_name: &str) -> Result<Vec<PackageBinary>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, package_id, binary_name, target_path, symlink_path, is_primary
                FROM package_binaries WHERE binary_name = ?",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([binary_name], |row| {
                Ok(PackageBinary {
                    id: row.get("id")?,
                    package_id: row.get("package_id")?,
                    binary_name: row.get("binary_name")?,
                    target_path: row.get("target_path")?,
                    symlink_path: row.get("symlink_path")?,
                    is_primary: row.get::<_, i32>("is_primary")? != 0,
                })
            })
            .to_db_result()?;

        let mut binaries = Vec::new();
        for row in rows {
            binaries.push(row.to_db_result()?);
        }

        Ok(binaries)
    }

    /// Delete all binaries for a package
    pub fn delete_by_package_id(&self, package_id: i64) -> Result<(), IiError> {
        self.db
            .execute(
                "DELETE FROM package_binaries WHERE package_id = ?",
                [package_id],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Set primary binary for a package
    pub fn set_primary(&self, package_id: i64, binary_id: i64) -> Result<(), IiError> {
        // First, unset all primaries for this package
        self.db
            .execute(
                "UPDATE package_binaries SET is_primary = 0 WHERE package_id = ?",
                [package_id],
            )
            .to_db_result()?;

        // Then set the specified binary as primary
        self.db
            .execute(
                "UPDATE package_binaries SET is_primary = 1 WHERE id = ? AND package_id = ?",
                params![binary_id, package_id],
            )
            .to_db_result()?;

        Ok(())
    }

    /// Get the symlink path of the primary binary for a package.
    /// Falls back to the first binary if no primary is set.
    pub fn get_primary_binary_path(&self, package_id: i64) -> Result<Option<String>, IiError> {
        let binaries = self.list_by_package_id(package_id)?;
        Ok(binaries
            .iter()
            .find(|b| b.is_primary)
            .or(binaries.first())
            .map(|b| b.symlink_path.clone()))
    }

    /// Count binaries for a package
    pub fn count_by_package_id(&self, package_id: i64) -> Result<i64, IiError> {
        self.db
            .query_row(
                "SELECT COUNT(*) FROM package_binaries WHERE package_id = ?",
                [package_id],
                |row| row.get(0),
            )
            .to_db_result()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    #[test]
    fn test_insert_and_list() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        crate::core::schema::SchemaManager::initialize(&db).unwrap();

        // Create package first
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

        // Create binaries
        let repo = PackageBinaryRepository::new(&db);
        let mut binary1 = PackageBinary::new(
            pkg_id,
            "opencode".to_string(),
            "/opt/opencode/bin/opencode".to_string(),
            "/usr/bin/opencode".to_string(),
        );
        binary1.is_primary = true;
        repo.insert(&binary1).unwrap();

        let binary2 = PackageBinary::new(
            pkg_id,
            "opencode-cli".to_string(),
            "/opt/opencode/bin/opencode-cli".to_string(),
            "/usr/bin/opencode-cli".to_string(),
        );
        repo.insert(&binary2).unwrap();

        // List binaries
        let binaries = repo.list_by_package_id(pkg_id).unwrap();
        assert_eq!(binaries.len(), 2);
    }

    #[test]
    fn test_get_by_symlink() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        crate::core::schema::SchemaManager::initialize(&db).unwrap();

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

        let binary_repo = PackageBinaryRepository::new(&db);
        let binary = PackageBinary::new(
            pkg_id,
            "opencode".to_string(),
            "/opt/opencode/bin/opencode".to_string(),
            "/usr/bin/opencode".to_string(),
        );
        binary_repo.insert(&binary).unwrap();

        // Lookup by symlink
        let found = binary_repo.get_by_symlink("/usr/bin/opencode").unwrap();
        assert!(found.is_some());
    }
}
