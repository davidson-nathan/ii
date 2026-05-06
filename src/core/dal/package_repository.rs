//! Package Repository for schema v5
//!
//! This is the canonical repository for package operations.
//! All package existence is determined by this table.

#[allow(unused_imports)]
use chrono::Utc;
use rusqlite::{params, Connection};
use std::str::FromStr;

// SourceType and InstallMode are used in test functions and row_to_package
use crate::core::errors::IiError;
#[allow(unused_imports)]
use crate::core::models::{InstallMode, Package, PackageStatus, SourceType};
use crate::core::DbResultExt;

/// Repository for package operations
pub struct PackageRepository<'a> {
    db: &'a Connection,
}

impl<'a> PackageRepository<'a> {
    /// Create a new package repository
    pub fn new(db: &'a Connection) -> Self {
        Self { db }
    }

    /// Insert a new package
    pub fn insert(&self, package: &Package) -> Result<i64, IiError> {
        self.db
            .execute(
                "INSERT INTO packages (
                name, version, source_type, source_name, repository_id,
                install_mode, slot, install_path, launcher_path,
                installed_at, updated_at, last_checked_at, latest_available,
                is_default, is_self, status
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![
                    package.name,
                    package.version,
                    package.source_type.as_str(),
                    package.source_name,
                    package.repository_id,
                    package.install_mode.as_str(),
                    package.slot,
                    package.install_path,
                    package.launcher_path,
                    package.installed_at.to_rfc3339(),
                    package.updated_at.to_rfc3339(),
                    package.last_checked_at.map(|dt| dt.to_rfc3339()),
                    package.latest_available,
                    package.is_default as i32,
                    package.is_self as i32,
                    package.status.as_str(),
                ],
            )
            .to_db_result()?;

        Ok(self.db.last_insert_rowid())
    }

    /// Upsert a package (insert or update on conflict)
    pub fn upsert(&self, package: &Package) -> Result<i64, IiError> {
        self.db
            .execute(
                "INSERT INTO packages (
                name, version, source_type, source_name, repository_id,
                install_mode, slot, install_path, launcher_path,
                latest_available, is_default, is_self, status, updated_at
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'installed', CURRENT_TIMESTAMP)
            ON CONFLICT(name, source_type, source_name, slot)
            DO UPDATE SET
                version = excluded.version,
                repository_id = excluded.repository_id,
                install_mode = excluded.install_mode,
                install_path = excluded.install_path,
                launcher_path = excluded.launcher_path,
                latest_available = excluded.latest_available,
                is_default = excluded.is_default,
                is_self = excluded.is_self,
                status = 'installed',
                updated_at = CURRENT_TIMESTAMP",
                params![
                    package.name,
                    package.version,
                    package.source_type.as_str(),
                    package.source_name,
                    package.repository_id,
                    package.install_mode.as_str(),
                    package.slot,
                    package.install_path,
                    package.launcher_path,
                    package.latest_available,
                    package.is_default as i32,
                    package.is_self as i32,
                ],
            )
            .to_db_result()?;

        // Get the ID explicitly after upsert
        self.get_by_identity(
            &package.name,
            package.source_type.as_str(),
            &package.source_name,
            &package.slot,
        )?
        .map(|p| p.id)
        .ok_or_else(|| IiError::DatabaseError(rusqlite::Error::QueryReturnedNoRows))
    }

    /// Get package by ID
    pub fn get_by_id(&self, id: i64) -> Result<Option<Package>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, name, version, source_type, source_name, repository_id,
                       install_mode, slot, install_path, launcher_path,
                       installed_at, updated_at, last_checked_at, latest_available,
                       is_default, is_self, status
                FROM packages WHERE id = ?",
            )
            .to_db_result()?;

        let result = stmt.query_row([id], |row| Self::row_to_package(row));

        match result {
            Ok(pkg) => Ok(Some(pkg)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Get package by identity (name + source_type + source_name + slot)
    pub fn get_by_identity(
        &self,
        name: &str,
        source_type: &str,
        source_name: &str,
        slot: &str,
    ) -> Result<Option<Package>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, name, version, source_type, source_name, repository_id,
                       install_mode, slot, install_path, launcher_path,
                       installed_at, updated_at, last_checked_at, latest_available,
                       is_default, is_self, status
                FROM packages
                WHERE name = ? AND source_type = ? AND source_name = ? AND slot = ?",
            )
            .to_db_result()?;

        let result = stmt.query_row(params![name, source_type, source_name, slot], |row| {
            Self::row_to_package(row)
        });

        match result {
            Ok(pkg) => Ok(Some(pkg)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// List all installed packages
    pub fn list_installed(&self) -> Result<Vec<Package>, IiError> {
        self.list_packages(Some("installed"), None, None, None)
    }

    /// Get packages by name (first match)
    pub fn get_by_name(&self, name: &str) -> Result<Option<Package>, IiError> {
        let packages = self.list_packages(None, None, Some(name), None)?;
        Ok(packages.into_iter().next())
    }

    /// List all packages with filters
    pub fn list_packages(
        &self,
        status: Option<&str>,
        source_type: Option<&str>,
        name_filter: Option<&str>,
        slot: Option<&str>,
    ) -> Result<Vec<Package>, IiError> {
        let mut query = String::from(
            "SELECT id, name, version, source_type, source_name, repository_id,
                   install_mode, slot, install_path, launcher_path,
                   installed_at, updated_at, last_checked_at, latest_available,
                   is_default, is_self, status
            FROM packages WHERE 1=1",
        );

        let mut conditions = Vec::new();
        if let Some(s) = status {
            conditions.push(format!("status = '{}'", s));
        }
        if let Some(st) = source_type {
            conditions.push(format!("source_type = '{}'", st));
        }
        if let Some(n) = name_filter {
            conditions.push(format!("name LIKE '%{}%'", n));
        }
        if let Some(slot) = slot {
            conditions.push(format!("slot = '{}'", slot));
        }

        for condition in conditions {
            query.push_str(" AND ");
            query.push_str(&condition);
        }

        query.push_str(" ORDER BY name, source_type, source_name, slot");

        let mut stmt = self.db.prepare(&query).to_db_result()?;

        let rows = stmt
            .query_map([], |row| Self::row_to_package(row))
            .to_db_result()?;

        let mut packages = Vec::new();
        for row in rows {
            packages.push(row.to_db_result()?);
        }

        Ok(packages)
    }

    /// List installed packages by source type
    pub fn list_by_source_type(&self, source_type: &str) -> Result<Vec<Package>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, name, version, source_type, source_name, repository_id,
                       install_mode, slot, install_path, launcher_path,
                       installed_at, updated_at, last_checked_at, latest_available,
                       is_default, is_self, status
                FROM packages
                WHERE status = 'installed' AND source_type = ?
                ORDER BY name, source_type, source_name, slot",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([source_type], |row| Self::row_to_package(row))
            .to_db_result()?;

        let mut packages = Vec::new();
        for row in rows {
            packages.push(row.to_db_result()?);
        }

        Ok(packages)
    }

    /// Update package status
    pub fn update_status(&self, id: i64, status: &PackageStatus) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE packages SET status = ?, updated_at = ? WHERE id = ?",
                params![status.as_str(), Utc::now().to_rfc3339(), id],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Mark package as removed
    pub fn mark_as_removed(&self, id: i64) -> Result<(), IiError> {
        self.update_status(id, &PackageStatus::Removed)
    }

    /// Update latest available version
    pub fn update_latest_available(&self, id: i64, version: &str) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE packages SET latest_available = ?, last_checked_at = ? WHERE id = ?",
                params![version, Utc::now().to_rfc3339(), id],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Delete package (cascades to detail tables)
    pub fn delete(&self, id: i64) -> Result<(), IiError> {
        self.db
            .execute("DELETE FROM packages WHERE id = ?", [id])
            .to_db_result()?;
        Ok(())
    }

    /// Set default slot for a package
    pub fn set_default(&self, name: &str, slot: &str) -> Result<(), IiError> {
        // First, unset all defaults for this name
        self.db
            .execute("UPDATE packages SET is_default = 0 WHERE name = ?", [name])
            .to_db_result()?;

        // Then set the specified slot as default
        self.db
            .execute(
                "UPDATE packages SET is_default = 1 WHERE name = ? AND slot = ?",
                params![name, slot],
            )
            .to_db_result()?;

        Ok(())
    }

    /// Get default slot for a package
    pub fn get_default(&self, name: &str) -> Result<Option<Package>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, name, version, source_type, source_name, repository_id,
                       install_mode, slot, install_path, launcher_path,
                       installed_at, updated_at, last_checked_at, latest_available,
                       is_default, is_self, status
                FROM packages
                WHERE name = ? AND is_default = 1 AND status = 'installed'",
            )
            .to_db_result()?;

        let result = stmt.query_row([name], |row| Self::row_to_package(row));

        match result {
            Ok(pkg) => Ok(Some(pkg)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Get packages with available updates
    pub fn list_with_updates(&self) -> Result<Vec<Package>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, name, version, source_type, source_name, repository_id,
                       install_mode, slot, install_path, launcher_path,
                       installed_at, updated_at, last_checked_at, latest_available,
                       is_default, is_self, status
                FROM packages
                WHERE status = 'installed'
                  AND latest_available IS NOT NULL
                  AND latest_available != version
                ORDER BY name",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([], |row| Self::row_to_package(row))
            .to_db_result()?;

        let mut packages = Vec::new();
        for row in rows {
            packages.push(row.to_db_result()?);
        }

        Ok(packages)
    }

    /// Count installed packages
    pub fn count(&self) -> Result<i64, IiError> {
        self.db
            .query_row(
                "SELECT COUNT(*) FROM packages WHERE status = 'installed'",
                [],
                |row| row.get(0),
            )
            .to_db_result()
    }

    /// Convert a row to a Package struct
    fn row_to_package(row: &rusqlite::Row) -> Result<Package, rusqlite::Error> {
        use crate::core::models::{InstallMode, PackageStatus, SourceType};
        use chrono::Utc;

        let source_type =
            SourceType::from_str(&row.get::<_, String>(3)?).unwrap_or(SourceType::Manual);
        let install_mode =
            InstallMode::from_str(&row.get::<_, String>(6)?).unwrap_or(InstallMode::Manual);
        let status =
            PackageStatus::from_str(&row.get::<_, String>(16)?).unwrap_or(PackageStatus::Installed);

        let installed_at = row.get::<_, String>(10)?;
        let installed_at =
            crate::core::dal::utils::parse_datetime(installed_at).unwrap_or(Utc::now());

        let updated_at = row.get::<_, String>(11)?;
        let updated_at = crate::core::dal::utils::parse_datetime(updated_at).unwrap_or(Utc::now());

        let last_checked_at: Option<String> = row.get(12)?;
        let last_checked_at = last_checked_at
            .and_then(|s| crate::core::dal::utils::parse_optional_datetime(Some(s)).ok())
            .flatten();

        Ok(Package {
            id: row.get(0)?,
            name: row.get(1)?,
            version: row.get(2)?,
            source_type,
            source_name: row.get(4)?,
            repository_id: row.get(5)?,
            install_mode,
            slot: row.get(7)?,
            install_path: row.get(8)?,
            launcher_path: row.get(9)?,
            installed_at,
            updated_at,
            last_checked_at,
            latest_available: row.get(13)?,
            is_default: row.get::<_, i32>(14)? != 0,
            is_self: row.get::<_, i32>(15)? != 0,
            status,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    #[test]
    fn test_package_insert_and_get() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        crate::core::schema::SchemaManager::initialize(&db).unwrap();

        let repo = PackageRepository::new(&db);

        let package = Package::new(
            "vim".to_string(),
            "9.0".to_string(),
            SourceType::Native,
            "main".to_string(),
            "/usr/bin/vim".to_string(),
        );

        let id = repo.insert(&package).unwrap();
        assert!(id > 0);

        let retrieved = repo.get_by_id(id).unwrap();
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().name, "vim");
    }

    #[test]
    fn test_package_upsert() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        crate::core::schema::SchemaManager::initialize(&db).unwrap();

        let repo = PackageRepository::new(&db);

        let package = Package::new(
            "vim".to_string(),
            "9.0".to_string(),
            SourceType::Native,
            "main".to_string(),
            "/usr/bin/vim".to_string(),
        );

        let id1 = repo.upsert(&package).unwrap();

        // Update version
        let mut package2 = Package::new(
            "vim".to_string(),
            "9.1".to_string(),
            SourceType::Native,
            "main".to_string(),
            "/usr/bin/vim".to_string(),
        );
        package2.id = id1;
        let id2 = repo.upsert(&package2).unwrap();

        // Should be same ID
        assert_eq!(id1, id2);

        // Verify version updated
        let retrieved = repo.get_by_id(id1).unwrap();
        assert_eq!(retrieved.unwrap().version, "9.1");
    }

    #[test]
    fn test_list_installed() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        crate::core::schema::SchemaManager::initialize(&db).unwrap();

        let repo = PackageRepository::new(&db);

        // Insert packages
        for name in &["vim", "curl", "git"] {
            let package = Package::new(
                name.to_string(),
                "1.0".to_string(),
                SourceType::Native,
                "main".to_string(),
                format!("/usr/bin/{}", name),
            );
            repo.insert(&package).unwrap();
        }

        let installed = repo.list_installed().unwrap();
        assert_eq!(installed.len(), 3);
    }

    #[test]
    fn test_mark_as_removed() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        crate::core::schema::SchemaManager::initialize(&db).unwrap();

        let repo = PackageRepository::new(&db);

        let package = Package::new(
            "vim".to_string(),
            "9.0".to_string(),
            SourceType::Native,
            "main".to_string(),
            "/usr/bin/vim".to_string(),
        );

        let id = repo.insert(&package).unwrap();
        repo.mark_as_removed(id).unwrap();

        let retrieved = repo.get_by_id(id).unwrap();
        assert_eq!(retrieved.unwrap().status, PackageStatus::Removed);
    }

    #[test]
    fn test_delete_cascades() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        crate::core::schema::SchemaManager::initialize(&db).unwrap();

        let repo = PackageRepository::new(&db);

        let package = Package::new(
            "vim".to_string(),
            "9.0".to_string(),
            SourceType::Native,
            "main".to_string(),
            "/usr/bin/vim".to_string(),
        );

        let id = repo.insert(&package).unwrap();
        repo.delete(id).unwrap();

        let retrieved = repo.get_by_id(id).unwrap();
        assert!(retrieved.is_none());
    }
}
