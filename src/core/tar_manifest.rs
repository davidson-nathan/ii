use rusqlite::{params, Connection};

use crate::core::errors::{IiError, Result};
use crate::core::DbResultExt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TarManifest {
    pub name: String,
    pub version: String,
    pub source_url: String,
    pub checksum: String,
    pub checksum_type: String,
    pub install_path: String,
    pub slot: String,
    pub is_default: bool,
    pub binary_symlinks: Vec<String>,
}

impl TarManifest {
    pub fn save(&self, db: &Connection) -> Result<()> {
        // Insert or update the package record
        db.execute(
            "INSERT INTO packages (name, version, source_type, source_name, install_mode, install_path, slot, is_default, status)
             VALUES (?, ?, 'tar', ?, 'archive', ?, ?, ?, 'installed')
             ON CONFLICT(name, source_type, source_name, slot) DO UPDATE SET
                version = excluded.version,
                install_path = excluded.install_path,
                is_default = excluded.is_default,
                updated_at = CURRENT_TIMESTAMP",
            params![
                self.name,
                self.version,
                self.source_url,
                self.install_path,
                self.slot,
                if self.is_default { 1 } else { 0 },
            ],
        ).to_db_result()?;

        // Get the package ID
        let package_id: i64 = db.query_row(
            "SELECT id FROM packages WHERE name = ? AND source_type = 'tar' AND source_name = ? AND slot = ? AND status = 'installed'",
            params![self.name, self.source_url, self.slot],
            |row| row.get(0),
        ).map_err(IiError::DatabaseError)?;

        // Insert or update tar_package_details
        db.execute(
            "INSERT INTO tar_package_details (package_id, source_url, checksum, checksum_type)
             VALUES (?, ?, ?, ?)
             ON CONFLICT(package_id) DO UPDATE SET
                source_url = excluded.source_url,
                checksum = excluded.checksum,
                checksum_type = excluded.checksum_type",
            params![
                package_id,
                self.source_url,
                self.checksum,
                self.checksum_type
            ],
        )
        .to_db_result()?;

        // Save binary symlinks as package_binaries
        db.execute(
            "DELETE FROM package_binaries WHERE package_id = ?",
            params![package_id],
        )
        .to_db_result()?;

        for symlink in &self.binary_symlinks {
            let binary_name = symlink.rsplit('/').next().unwrap_or("binary");
            db.execute(
                "INSERT INTO package_binaries (package_id, binary_name, target_path, symlink_path, is_primary)
                 VALUES (?, ?, '', ?, 0)",
                params![package_id, binary_name, symlink],
            ).to_db_result()?;
        }

        Ok(())
    }

    pub fn load(db: &Connection, name: &str, slot: &str) -> Result<Option<Self>> {
        let result = db.query_row(
            "SELECT p.name, p.version, tpd.source_url, tpd.checksum, tpd.checksum_type,
                    p.install_path, p.slot, p.is_default
             FROM packages p
             JOIN tar_package_details tpd ON tpd.package_id = p.id
             WHERE p.name = ? AND p.slot = ? AND p.source_type = 'tar' AND p.status = 'installed'
             ORDER BY p.installed_at DESC
             LIMIT 1",
            params![name, slot],
            |row| {
                Ok(TarManifest {
                    name: row.get(0)?,
                    version: row.get(1)?,
                    source_url: row.get(2)?,
                    checksum: row.get(3)?,
                    checksum_type: row.get(4)?,
                    install_path: row.get(5)?,
                    slot: row.get(6)?,
                    is_default: row.get::<_, i32>(7)? != 0,
                    binary_symlinks: Vec::new(),
                })
            },
        );

        match result {
            Ok(mut manifest) => {
                // Load binary symlinks
                let package_id: i64 = db.query_row(
                    "SELECT id FROM packages WHERE name = ? AND slot = ? AND source_type = 'tar' AND status = 'installed'",
                    params![name, slot],
                    |row| row.get(0),
                ).unwrap_or(0);

                if package_id > 0 {
                    let mut stmt = db.prepare(
                        "SELECT symlink_path FROM package_binaries WHERE package_id = ?",
                    )?;
                    let symlinks: Vec<String> = stmt
                        .query_map(params![package_id], |row| row.get(0))?
                        .filter_map(|r| r.ok())
                        .collect();
                    manifest.binary_symlinks = symlinks;
                }
                Ok(Some(manifest))
            }
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(error) => Err(IiError::DatabaseError(error)),
        }
    }

    pub fn list_installed(db: &Connection, package: Option<&str>) -> Result<Vec<Self>> {
        let base_query =
            "SELECT p.name, p.version, tpd.source_url, tpd.checksum, tpd.checksum_type,
                      p.install_path, p.slot, p.is_default
                      FROM packages p
                      JOIN tar_package_details tpd ON tpd.package_id = p.id
                      WHERE p.source_type = 'tar' AND p.status = 'installed'";

        let query = if package.is_some() {
            format!(
                "{} AND p.name = ? ORDER BY p.name, p.slot, p.version",
                base_query
            )
        } else {
            format!("{} ORDER BY p.name, p.slot, p.version", base_query)
        };

        let mut stmt = db.prepare(&query).to_db_result()?;
        let mut manifests = Vec::new();
        if let Some(name) = package {
            let rows = stmt
                .query_map(params![name], |row| {
                    Ok(TarManifest {
                        name: row.get(0)?,
                        version: row.get(1)?,
                        source_url: row.get(2)?,
                        checksum: row.get(3)?,
                        checksum_type: row.get(4)?,
                        install_path: row.get(5)?,
                        slot: row.get(6)?,
                        is_default: row.get::<_, i32>(7)? != 0,
                        binary_symlinks: Vec::new(),
                    })
                })
                .to_db_result()?;
            for row in rows {
                manifests.push(row.to_db_result()?);
            }
        } else {
            let rows = stmt
                .query_map([], |row| {
                    Ok(TarManifest {
                        name: row.get(0)?,
                        version: row.get(1)?,
                        source_url: row.get(2)?,
                        checksum: row.get(3)?,
                        checksum_type: row.get(4)?,
                        install_path: row.get(5)?,
                        slot: row.get(6)?,
                        is_default: row.get::<_, i32>(7)? != 0,
                        binary_symlinks: Vec::new(),
                    })
                })
                .to_db_result()?;
            for row in rows {
                manifests.push(row.to_db_result()?);
            }
        }
        Ok(manifests)
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::TarManifest;
    use crate::core::schema::SchemaManager;

    #[test]
    fn save_and_load_manifest() {
        let db = Connection::open_in_memory().unwrap();
        SchemaManager::initialize(&db).unwrap();
        let manifest = TarManifest {
            name: "go".to_string(),
            version: "1.22.5".to_string(),
            source_url: "https://go.dev/dl/go1.22.5.linux-amd64.tar.gz".to_string(),
            checksum: "abc".to_string(),
            checksum_type: "sha256".to_string(),
            install_path: "/tmp/go-1.22".to_string(),
            slot: "1.22".to_string(),
            is_default: true,
            binary_symlinks: vec!["/tmp/bin/go".to_string()],
        };
        manifest.save(&db).unwrap();

        let loaded = TarManifest::load(&db, "go", "1.22").unwrap().unwrap();
        assert_eq!(loaded.name, "go");
        assert!(loaded.is_default);
        assert_eq!(loaded.binary_symlinks.len(), 1);
    }

    #[test]
    fn lists_installed_manifests() {
        let db = Connection::open_in_memory().unwrap();
        SchemaManager::initialize(&db).unwrap();
        let manifest = TarManifest {
            name: "go".to_string(),
            version: "1.22.5".to_string(),
            source_url: "https://go.dev/dl/go1.22.5.linux-amd64.tar.gz".to_string(),
            checksum: "abc".to_string(),
            checksum_type: "sha256".to_string(),
            install_path: "/tmp/go-1.22".to_string(),
            slot: "1.22".to_string(),
            is_default: true,
            binary_symlinks: vec![],
        };
        manifest.save(&db).unwrap();

        let list = TarManifest::list_installed(&db, Some("go")).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].slot, "1.22");
    }

    #[test]
    fn rejects_sql_meta_in_package_filter() {
        let db = Connection::open_in_memory().unwrap();
        SchemaManager::initialize(&db).unwrap();
        let result = TarManifest::list_installed(&db, Some("go' OR '1'='1"));
        assert!(result.is_ok());
        assert!(result.unwrap().is_empty());
    }
}
