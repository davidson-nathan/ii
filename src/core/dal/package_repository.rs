//! Package Repository for the consolidated schema
//!
//! This is the canonical repository for package operations.
//! All package existence is determined by this table.

#[allow(unused_imports)]
use crate::core::time::Timestamp;
use rusqlite::{params, Connection, ToSql};
use std::str::FromStr;

use crate::core::db::columns::PACKAGE_COLUMNS;
use crate::core::db::enum_registry;
use crate::core::errors::IiError;
#[allow(unused_imports)]
use crate::core::models::{
    parse_extra, serialize_extra, InstallMode, Package, PackageExtra, PackageStatus, SourceType,
};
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
        self.validate_enums(package)?;
        let extra_json = serialize_extra(&package.extra);
        self.db
            .execute(
                "INSERT INTO packages (
                name, version, source_type, source_name, repository_id,
                install_mode, slot, install_path, launcher_path,
                installed_at, updated_at, last_checked_at, latest_available,
                is_default, is_self, status, arch, license, signed_by, extra
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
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
                    package.arch,
                    package.license,
                    package.signed_by,
                    extra_json,
                ],
            )
            .to_db_result()?;

        Ok(self.db.last_insert_rowid())
    }

    /// Upsert a package (insert or update on conflict)
    pub fn upsert(&self, package: &Package) -> Result<i64, IiError> {
        self.validate_enums(package)?;
        let extra_json = serialize_extra(&package.extra);
        self.db
            .execute(
                "INSERT INTO packages (
                name, version, source_type, source_name, repository_id,
                install_mode, slot, install_path, launcher_path,
                latest_available, is_default, is_self, status, updated_at,
                arch, license, signed_by, extra
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'installed', CURRENT_TIMESTAMP, ?, ?, ?, ?)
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
                updated_at = CURRENT_TIMESTAMP,
                arch = excluded.arch,
                license = excluded.license,
                signed_by = excluded.signed_by,
                extra = excluded.extra",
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
                    package.arch,
                    package.license,
                    package.signed_by,
                    extra_json,
                ],
            )
            .to_db_result()?;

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
        let sql = format!("SELECT {} FROM packages WHERE id = ?", PACKAGE_COLUMNS);
        let mut stmt = self.db.prepare(&sql).to_db_result()?;
        let result = stmt.query_row([id], Self::row_to_package);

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
        let sql = format!(
            "SELECT {} FROM packages
             WHERE name = ? AND source_type = ? AND source_name = ? AND slot = ?",
            PACKAGE_COLUMNS
        );
        let mut stmt = self.db.prepare(&sql).to_db_result()?;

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

    /// List all packages with filters (bound parameters; no string interpolation)
    pub fn list_packages(
        &self,
        status: Option<&str>,
        source_type: Option<&str>,
        name_filter: Option<&str>,
        slot: Option<&str>,
    ) -> Result<Vec<Package>, IiError> {
        let mut query = format!("SELECT {} FROM packages WHERE 1=1", PACKAGE_COLUMNS);
        let mut params_owned: Vec<String> = Vec::new();

        if status.is_some() {
            query.push_str(" AND status = ?");
        }
        if source_type.is_some() {
            query.push_str(" AND source_type = ?");
        }
        if name_filter.is_some() {
            query.push_str(" AND name LIKE ?");
        }
        if slot.is_some() {
            query.push_str(" AND slot = ?");
        }
        query.push_str(" ORDER BY name, source_type, source_name, slot");

        if let Some(s) = status {
            params_owned.push(s.to_string());
        }
        if let Some(st) = source_type {
            params_owned.push(st.to_string());
        }
        if let Some(n) = name_filter {
            params_owned.push(format!("%{}%", n));
        }
        if let Some(sl) = slot {
            params_owned.push(sl.to_string());
        }

        let param_refs: Vec<&dyn ToSql> = params_owned.iter().map(|s| s as &dyn ToSql).collect();

        let mut stmt = self.db.prepare(&query).to_db_result()?;
        let rows = stmt
            .query_map(param_refs.as_slice(), Self::row_to_package)
            .to_db_result()?;

        let mut packages = Vec::new();
        for row in rows {
            packages.push(row.to_db_result()?);
        }

        Ok(packages)
    }

    /// List installed packages by source type
    pub fn list_by_source_type(&self, source_type: &str) -> Result<Vec<Package>, IiError> {
        let sql = format!(
            "SELECT {} FROM packages
             WHERE status = 'installed' AND source_type = ?
             ORDER BY name, source_type, source_name, slot",
            PACKAGE_COLUMNS
        );
        let mut stmt = self.db.prepare(&sql).to_db_result()?;

        let rows = stmt
            .query_map([source_type], Self::row_to_package)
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
                params![status.as_str(), Timestamp::now().to_rfc3339(), id],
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
                params![version, Timestamp::now().to_rfc3339(), id],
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
        self.db
            .execute("UPDATE packages SET is_default = 0 WHERE name = ?", [name])
            .to_db_result()?;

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
        let sql = format!(
            "SELECT {} FROM packages
             WHERE name = ? AND is_default = 1 AND status = 'installed'",
            PACKAGE_COLUMNS
        );
        let mut stmt = self.db.prepare(&sql).to_db_result()?;

        let result = stmt.query_row([name], Self::row_to_package);

        match result {
            Ok(pkg) => Ok(Some(pkg)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Get packages with available updates
    pub fn list_with_updates(&self) -> Result<Vec<Package>, IiError> {
        let sql = format!(
            "SELECT {} FROM packages
             WHERE status = 'installed'
               AND latest_available IS NOT NULL
               AND latest_available != version
             ORDER BY name",
            PACKAGE_COLUMNS
        );
        let mut stmt = self.db.prepare(&sql).to_db_result()?;

        let rows = stmt.query_map([], Self::row_to_package).to_db_result()?;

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

    fn validate_enums(&self, package: &Package) -> Result<(), IiError> {
        enum_registry::require_canonical(
            &enum_registry::SOURCE_TYPE,
            package.source_type.as_str(),
            "source_type",
        )
        .map_err(IiError::ValidationError)?;
        enum_registry::require_canonical(
            &enum_registry::INSTALL_MODE,
            package.install_mode.as_str(),
            "install_mode",
        )
        .map_err(IiError::ValidationError)?;
        if !matches!(package.status, PackageStatus::Unknown(_)) {
            enum_registry::require_canonical(
                &enum_registry::PACKAGE_STATUS,
                package.status.as_str(),
                "status",
            )
            .map_err(IiError::ValidationError)?;
        }
        Ok(())
    }

    /// Convert a row to a Package struct using named column access.
    fn row_to_package(row: &rusqlite::Row) -> Result<Package, rusqlite::Error> {
        use crate::core::time::Timestamp;

        let source_type = SourceType::from_str(&row.get::<_, String>("source_type")?)
            .unwrap_or(SourceType::Manual);
        let install_mode = InstallMode::from_str(&row.get::<_, String>("install_mode")?)
            .unwrap_or(InstallMode::Manual);
        let status = PackageStatus::from_str(&row.get::<_, String>("status")?)
            .unwrap_or(PackageStatus::Installed);

        let installed_at = row.get::<_, String>("installed_at")?;
        let installed_at =
            crate::core::dal::utils::parse_datetime(installed_at).unwrap_or(Timestamp::now());

        let updated_at = row.get::<_, String>("updated_at")?;
        let updated_at =
            crate::core::dal::utils::parse_datetime(updated_at).unwrap_or(Timestamp::now());

        let last_checked_at: Option<String> = row.get("last_checked_at")?;
        let last_checked_at = last_checked_at
            .and_then(|s| crate::core::dal::utils::parse_optional_datetime(Some(s)).ok())
            .flatten();

        let extra_json: Option<String> = row.get("extra")?;
        let extra: PackageExtra = parse_extra(extra_json);

        Ok(Package {
            id: row.get("id")?,
            name: row.get("name")?,
            version: row.get("version")?,
            source_type,
            source_name: row.get("source_name")?,
            repository_id: row.get("repository_id")?,
            install_mode,
            slot: row.get("slot")?,
            install_path: row.get("install_path")?,
            launcher_path: row.get("launcher_path")?,
            installed_at,
            updated_at,
            last_checked_at,
            latest_available: row.get("latest_available")?,
            is_default: row.get::<_, i32>("is_default")? != 0,
            is_self: row.get::<_, i32>("is_self")? != 0,
            status,
            arch: row.get("arch")?,
            license: row.get("license")?,
            signed_by: row.get("signed_by")?,
            extra,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    fn open_test_db() -> (tempfile::NamedTempFile, Connection) {
        let temp = NamedTempFile::new().unwrap();
        let db = crate::core::db::open(temp.path()).unwrap();
        (temp, db)
    }

    #[test]
    fn test_package_insert_and_get() {
        let (_temp, db) = open_test_db();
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
        let (_temp, db) = open_test_db();
        let repo = PackageRepository::new(&db);

        let package = Package::new(
            "vim".to_string(),
            "9.0".to_string(),
            SourceType::Native,
            "main".to_string(),
            "/usr/bin/vim".to_string(),
        );

        let id1 = repo.upsert(&package).unwrap();

        let mut package2 = Package::new(
            "vim".to_string(),
            "9.1".to_string(),
            SourceType::Native,
            "main".to_string(),
            "/usr/bin/vim".to_string(),
        );
        package2.id = id1;
        let id2 = repo.upsert(&package2).unwrap();

        assert_eq!(id1, id2);

        let retrieved = repo.get_by_id(id1).unwrap();
        assert_eq!(retrieved.unwrap().version, "9.1");
    }

    #[test]
    fn test_list_installed() {
        let (_temp, db) = open_test_db();
        let repo = PackageRepository::new(&db);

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
        let (_temp, db) = open_test_db();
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
        let (_temp, db) = open_test_db();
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

    #[test]
    fn list_packages_sql_meta_in_name_filter_returns_zero_rows() {
        let (_temp, db) = open_test_db();
        let repo = PackageRepository::new(&db);

        // Empty table: filter with SQL meta-characters must not error or leak rows
        let result = repo.list_packages(None, None, Some("x' OR 1=1--"), None);
        assert!(result.is_ok());
        assert!(result.unwrap().is_empty());
    }

    #[test]
    fn test_extra_column_round_trip() {
        let (_temp, db) = open_test_db();
        let repo = PackageRepository::new(&db);

        let mut package = Package::new(
            "extra-pkg".to_string(),
            "1.0".to_string(),
            SourceType::Native,
            "main".to_string(),
            "/opt/extra".to_string(),
        );
        package.arch = Some("x86_64".to_string());
        package.license = Some("MIT".to_string());
        package.extra = PackageExtra {
            notes: Some("from test".to_string()),
            provenance: Some("ci".to_string()),
            build_flags: None,
        };

        let id = repo.insert(&package).unwrap();
        let got = repo.get_by_id(id).unwrap().unwrap();
        assert_eq!(got.arch.as_deref(), Some("x86_64"));
        assert_eq!(got.license.as_deref(), Some("MIT"));
        assert_eq!(got.extra.notes.as_deref(), Some("from test"));
        assert_eq!(got.extra.provenance.as_deref(), Some("ci"));
    }
}
