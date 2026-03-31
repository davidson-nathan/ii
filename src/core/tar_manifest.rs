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
        let binary_symlinks = serde_json::to_string(&self.binary_symlinks)?;
        db.execute(
            "INSERT INTO tar_packages (
                name, version, source_url, checksum, checksum_type, install_path, slot, is_default, binary_symlinks
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(name, version, slot)
            DO UPDATE SET
                source_url = excluded.source_url,
                checksum = excluded.checksum,
                checksum_type = excluded.checksum_type,
                install_path = excluded.install_path,
                is_default = excluded.is_default,
                binary_symlinks = excluded.binary_symlinks",
            params![
                self.name,
                self.version,
                self.source_url,
                self.checksum,
                self.checksum_type,
                self.install_path,
                self.slot,
                if self.is_default { 1 } else { 0 },
                binary_symlinks,
            ],
        )
        .to_db_result()?;
        Ok(())
    }

    pub fn load(db: &Connection, name: &str, slot: &str) -> Result<Option<Self>> {
        let mut stmt = db
            .prepare(
                "SELECT name, version, source_url, checksum, checksum_type, install_path, slot, is_default, binary_symlinks
                 FROM tar_packages
                 WHERE name = ? AND slot = ?
                 ORDER BY installed_at DESC
                 LIMIT 1",
            )
            .to_db_result()?;

        let row = stmt.query_row(params![name, slot], |row| {
            let binary_symlinks_raw: Option<String> = row.get(8)?;
            let binary_symlinks = match binary_symlinks_raw {
                Some(value) => serde_json::from_str(&value).unwrap_or_default(),
                None => Vec::new(),
            };

            Ok(TarManifest {
                name: row.get(0)?,
                version: row.get(1)?,
                source_url: row.get(2)?,
                checksum: row.get(3)?,
                checksum_type: row.get(4)?,
                install_path: row.get(5)?,
                slot: row.get(6)?,
                is_default: row.get::<_, i64>(7)? != 0,
                binary_symlinks,
            })
        });

        match row {
            Ok(manifest) => Ok(Some(manifest)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(error) => Err(IiError::DatabaseError(error)),
        }
    }

    pub fn list_installed(db: &Connection, package: Option<&str>) -> Result<Vec<Self>> {
        let query = if package.is_some() {
            "SELECT name, version, source_url, checksum, checksum_type, install_path, slot, is_default, binary_symlinks
             FROM tar_packages
             WHERE name = ?
             ORDER BY name, slot, version"
        } else {
            "SELECT name, version, source_url, checksum, checksum_type, install_path, slot, is_default, binary_symlinks
             FROM tar_packages
             ORDER BY name, slot, version"
        };

        let mut stmt = db.prepare(query).to_db_result()?;
        let mut manifests = Vec::new();
        if let Some(name) = package {
            let rows = stmt.query_map([name], map_manifest_row).to_db_result()?;
            for row in rows {
                manifests.push(row.to_db_result()?);
            }
        } else {
            let rows = stmt.query_map([], map_manifest_row).to_db_result()?;
            for row in rows {
                manifests.push(row.to_db_result()?);
            }
        }
        Ok(manifests)
    }
}

fn map_manifest_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TarManifest> {
    let binary_symlinks_raw: Option<String> = row.get(8)?;
    let binary_symlinks = match binary_symlinks_raw {
        Some(value) => serde_json::from_str(&value).unwrap_or_default(),
        None => Vec::new(),
    };
    Ok(TarManifest {
        name: row.get(0)?,
        version: row.get(1)?,
        source_url: row.get(2)?,
        checksum: row.get(3)?,
        checksum_type: row.get(4)?,
        install_path: row.get(5)?,
        slot: row.get(6)?,
        is_default: row.get::<_, i64>(7)? != 0,
        binary_symlinks,
    })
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
}
