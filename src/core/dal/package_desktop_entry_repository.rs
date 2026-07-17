//! Package Desktop Entry Repository for schema v5
//!
//! Repository for tracking desktop entries across all package types.

use rusqlite::{params, Connection};

use crate::core::errors::IiError;
use crate::core::models::PackageDesktopEntry;
use crate::core::DbResultExt;

/// Repository for package desktop entries
pub struct PackageDesktopEntryRepository<'a> {
    db: &'a Connection,
}

impl<'a> PackageDesktopEntryRepository<'a> {
    /// Create a new package desktop entry repository
    pub fn new(db: &'a Connection) -> Self {
        Self { db }
    }

    /// Insert a desktop entry
    pub fn insert(&self, entry: &PackageDesktopEntry) -> Result<i64, IiError> {
        self.db
            .execute(
                "INSERT INTO package_desktop_entries (
                package_id, name, desktop_entry_path
            ) VALUES (?, ?, ?)",
                params![entry.package_id, entry.name, entry.desktop_entry_path,],
            )
            .to_db_result()?;

        Ok(self.db.last_insert_rowid())
    }

    /// Insert multiple desktop entries at once
    pub fn insert_batch(&self, entries: &[PackageDesktopEntry]) -> Result<Vec<i64>, IiError> {
        let mut ids = Vec::with_capacity(entries.len());

        for entry in entries {
            let id = self.insert(entry)?;
            ids.push(id);
        }

        Ok(ids)
    }

    /// Get desktop entry by ID
    pub fn get_by_id(&self, id: i64) -> Result<Option<PackageDesktopEntry>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, package_id, name, desktop_entry_path
                FROM package_desktop_entries WHERE id = ?",
            )
            .to_db_result()?;

        let result = stmt.query_row([id], |row| {
            Ok(PackageDesktopEntry {
                id: row.get("id")?,
                package_id: row.get("package_id")?,
                name: row.get("name")?,
                desktop_entry_path: row.get("desktop_entry_path")?,
            })
        });

        match result {
            Ok(entry) => Ok(Some(entry)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// List desktop entries for a package
    pub fn list_by_package_id(&self, package_id: i64) -> Result<Vec<PackageDesktopEntry>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, package_id, name, desktop_entry_path
                FROM package_desktop_entries WHERE package_id = ?
                ORDER BY name",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([package_id], |row| {
                Ok(PackageDesktopEntry {
                    id: row.get("id")?,
                    package_id: row.get("package_id")?,
                    name: row.get("name")?,
                    desktop_entry_path: row.get("desktop_entry_path")?,
                })
            })
            .to_db_result()?;

        let mut entries = Vec::new();
        for row in rows {
            entries.push(row.to_db_result()?);
        }

        Ok(entries)
    }

    /// Get desktop entry by path
    pub fn get_by_path(&self, path: &str) -> Result<Option<PackageDesktopEntry>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, package_id, name, desktop_entry_path
                FROM package_desktop_entries WHERE desktop_entry_path = ?",
            )
            .to_db_result()?;

        let result = stmt.query_row([path], |row| {
            Ok(PackageDesktopEntry {
                id: row.get("id")?,
                package_id: row.get("package_id")?,
                name: row.get("name")?,
                desktop_entry_path: row.get("desktop_entry_path")?,
            })
        });

        match result {
            Ok(entry) => Ok(Some(entry)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Delete all desktop entries for a package
    pub fn delete_by_package_id(&self, package_id: i64) -> Result<(), IiError> {
        self.db
            .execute(
                "DELETE FROM package_desktop_entries WHERE package_id = ?",
                [package_id],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Count desktop entries for a package
    pub fn count_by_package_id(&self, package_id: i64) -> Result<i64, IiError> {
        self.db
            .query_row(
                "SELECT COUNT(*) FROM package_desktop_entries WHERE package_id = ?",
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

        // Create desktop entry
        let repo = PackageDesktopEntryRepository::new(&db);
        let entry = PackageDesktopEntry::new(
            pkg_id,
            "OpenCode".to_string(),
            "/usr/share/applications/opencode.desktop".to_string(),
        );
        repo.insert(&entry).unwrap();

        // List desktop entries
        let entries = repo.list_by_package_id(pkg_id).unwrap();
        assert_eq!(entries.len(), 1);
    }
}
