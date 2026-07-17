//! Snapshot manager for point-in-time system state recovery
//!
//! This module provides snapshot creation, restoration, and management
//! capabilities for full system rollback.

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::core::errors::IiError;
use crate::core::DbResultExt;

/// Snapshot type
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotType {
    Auto,
    Manual,
    PreTransaction,
    /// Value written by a newer ii; preserved for forward compatibility
    Unknown(String),
}

impl SnapshotType {
    pub fn as_str(&self) -> &str {
        match self {
            SnapshotType::Auto => "auto",
            SnapshotType::Manual => "manual",
            SnapshotType::PreTransaction => "pre_tx",
            SnapshotType::Unknown(s) => s.as_str(),
        }
    }
}

impl std::str::FromStr for SnapshotType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        use crate::core::db::enum_registry;
        match enum_registry::canonicalize(&enum_registry::SNAPSHOT_TYPE, s) {
            Some("auto") => Ok(SnapshotType::Auto),
            Some("manual") => Ok(SnapshotType::Manual),
            Some("pre_tx") => Ok(SnapshotType::PreTransaction),
            Some(other) => Ok(SnapshotType::Unknown(other.to_string())),
            None => Ok(SnapshotType::Unknown(s.to_string())),
        }
    }
}

/// Package state for snapshot
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageState {
    pub name: String,
    pub version: String,
    pub repo_name: String,
    pub install_mode: String,
    pub install_date: String,
}

/// Snapshot information
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub snapshot_type: SnapshotType,
    pub created_at: DateTime<Utc>,
    pub package_state: Vec<PackageState>,
    pub file_backup_path: Option<String>,
    pub storage_size: Option<i64>,
    pub is_automatic: bool,
    pub parent_snapshot_id: Option<i64>,
}

/// Snapshot manager
pub struct SnapshotManager<'a> {
    db: &'a Connection,
    snapshots_dir: PathBuf,
}

impl<'a> SnapshotManager<'a> {
    /// Create a new snapshot manager
    pub fn new(db: &'a Connection, snapshots_dir: &Path) -> Self {
        Self {
            db,
            snapshots_dir: snapshots_dir.to_path_buf(),
        }
    }

    /// Ensure snapshots directory exists
    fn ensure_snapshots_dir(&self) -> Result<(), IiError> {
        if !self.snapshots_dir.exists() {
            fs::create_dir_all(&self.snapshots_dir).map_err(|e| {
                IiError::IoError(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    format!("Failed to create snapshots directory: {}", e),
                ))
            })?;
        }
        Ok(())
    }

    /// Create a new snapshot
    pub fn create_snapshot(
        &self,
        name: &str,
        description: Option<&str>,
        snapshot_type: SnapshotType,
        parent_snapshot_id: Option<i64>,
        backup_files: bool,
    ) -> Result<i64, IiError> {
        self.ensure_snapshots_dir()?;

        // Capture current package state
        let package_state = self.capture_package_state()?;

        // Serialize package state
        let state_json = serde_json::to_string(&package_state).map_err(|e| {
            IiError::IoError(std::io::Error::new(
                std::io::ErrorKind::Other,
                format!("Failed to serialize package state: {}", e),
            ))
        })?;

        // Create file backup if requested
        let file_backup_path = if backup_files {
            Some(self.create_file_backup(name)?)
        } else {
            None
        };

        // Calculate storage size
        let storage_size = if let Some(ref path) = file_backup_path {
            self.calculate_storage_size(path)?
        } else {
            None
        };

        // Insert snapshot into database
        let mut stmt = self.db.prepare(
            "INSERT INTO system_snapshots (name, description, snapshot_type, created_at, package_state, file_backup_path, storage_size, is_automatic, parent_snapshot_id)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)"
        ).to_db_result()?;

        stmt.execute(params![
            name,
            description,
            snapshot_type.as_str(),
            Utc::now().to_rfc3339(),
            state_json,
            file_backup_path,
            storage_size,
            snapshot_type == SnapshotType::Auto,
            parent_snapshot_id,
        ])
        .to_db_result()?;

        Ok(self.db.last_insert_rowid())
    }

    /// Capture current package state
    fn capture_package_state(&self) -> Result<Vec<PackageState>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT p.name, p.version, COALESCE(r.name, p.source_name) as repo_name, p.install_mode, p.installed_at as install_date
                FROM packages p
                LEFT JOIN repositories r ON p.repository_id = r.id
                WHERE p.status = 'installed'
                ORDER BY p.name",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([], |row| {
                Ok(PackageState {
                    name: row.get("name")?,
                    version: row.get("version")?,
                    repo_name: row.get("repo_name")?,
                    install_mode: row.get("install_mode")?,
                    install_date: row.get("install_date")?,
                })
            })
            .to_db_result()?;

        let mut packages = Vec::new();
        for row in rows {
            packages.push(row.to_db_result()?);
        }
        Ok(packages)
    }

    /// Create file backup for a snapshot
    fn create_file_backup(&self, snapshot_name: &str) -> Result<String, IiError> {
        let backup_dir = self.snapshots_dir.join(snapshot_name);
        fs::create_dir_all(&backup_dir).map_err(|e| {
            IiError::IoError(std::io::Error::new(
                std::io::ErrorKind::Other,
                format!("Failed to create backup directory: {}", e),
            ))
        })?;

        // Backup system files (configurations, etc.)
        // This is a simplified version - in production, you'd backup more files
        let config_backup = backup_dir.join("configs");
        fs::create_dir_all(&config_backup).map_err(|e| {
            IiError::IoError(std::io::Error::new(
                std::io::ErrorKind::Other,
                format!("Failed to create config backup directory: {}", e),
            ))
        })?;

        Ok(backup_dir.to_string_lossy().to_string())
    }

    /// Calculate storage size for a backup
    fn calculate_storage_size(&self, backup_path: &str) -> Result<Option<i64>, IiError> {
        let path = Path::new(backup_path);
        if !path.exists() {
            return Ok(None);
        }

        fn calculate_dir_size(dir: &Path) -> std::io::Result<i64> {
            let mut size = 0i64;
            if dir.is_dir() {
                for entry in fs::read_dir(dir)? {
                    let entry = entry?;
                    let path = entry.path();
                    if path.is_dir() {
                        size += calculate_dir_size(&path)?;
                    } else {
                        size += entry.metadata()?.len() as i64;
                    }
                }
            }
            Ok(size)
        }

        let total_size = calculate_dir_size(path).map_err(|e| {
            IiError::IoError(std::io::Error::new(
                std::io::ErrorKind::Other,
                format!("Failed to calculate storage size: {}", e),
            ))
        })?;

        Ok(Some(total_size))
    }

    /// Get a snapshot by ID
    pub fn get_snapshot(&self, id: i64) -> Result<Option<Snapshot>, IiError> {
        let mut stmt = self.db.prepare(
            "SELECT id, name, description, snapshot_type, created_at, package_state, file_backup_path, storage_size, is_automatic, parent_snapshot_id
             FROM system_snapshots WHERE id = ?"
        ).to_db_result()?;

        let result = stmt.query_row([id], |row| {
            let state_json: String = row.get("package_state")?;
            let package_state: Vec<PackageState> = serde_json::from_str(&state_json)
                .map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))?;

            Ok(Snapshot {
                id: row.get("id")?,
                name: row.get("name")?,
                description: row.get("description")?,
                snapshot_type: row
                    .get::<_, String>("snapshot_type")?
                    .parse::<SnapshotType>()
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))?,
                created_at: parse_datetime(row.get("created_at")?)?,
                package_state,
                file_backup_path: row.get("file_backup_path")?,
                storage_size: row.get("storage_size")?,
                is_automatic: row.get::<_, i32>("is_automatic")? != 0,
                parent_snapshot_id: row.get("parent_snapshot_id")?,
            })
        });

        match result {
            Ok(snapshot) => Ok(Some(snapshot)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// List all snapshots
    pub fn list_snapshots(&self, limit: Option<usize>) -> Result<Vec<Snapshot>, IiError> {
        let limit = limit.unwrap_or(50);

        let mut stmt = self.db.prepare(
            "SELECT id, name, description, snapshot_type, created_at, package_state, file_backup_path, storage_size, is_automatic, parent_snapshot_id
             FROM system_snapshots ORDER BY created_at DESC LIMIT ?"
        ).to_db_result()?;

        let rows = stmt
            .query_map([limit as i64], |row| {
                let state_json: String = row.get("package_state")?;
                let package_state: Vec<PackageState> = serde_json::from_str(&state_json)
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))?;

                Ok(Snapshot {
                    id: row.get("id")?,
                    name: row.get("name")?,
                    description: row.get("description")?,
                    snapshot_type: row
                        .get::<_, String>("snapshot_type")?
                        .parse::<SnapshotType>()
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))?,
                    created_at: parse_datetime(row.get("created_at")?)?,
                    package_state,
                    file_backup_path: row.get("file_backup_path")?,
                    storage_size: row.get("storage_size")?,
                    is_automatic: row.get::<_, i32>("is_automatic")? != 0,
                    parent_snapshot_id: row.get("parent_snapshot_id")?,
                })
            })
            .to_db_result()?;

        let mut snapshots = Vec::new();
        for row in rows {
            snapshots.push(row.to_db_result()?);
        }
        Ok(snapshots)
    }

    /// Delete a snapshot
    pub fn delete_snapshot(&self, id: i64) -> Result<(), IiError> {
        // Get snapshot to check for file backup
        let snapshot = self
            .get_snapshot(id)?
            .ok_or_else(|| IiError::DatabaseError(rusqlite::Error::QueryReturnedNoRows))?;

        // Delete file backup if exists
        if let Some(ref backup_path) = snapshot.file_backup_path {
            let path = Path::new(backup_path);
            if path.exists() {
                fs::remove_dir_all(path).map_err(|e| {
                    IiError::IoError(std::io::Error::new(
                        std::io::ErrorKind::Other,
                        format!("Failed to delete backup directory: {}", e),
                    ))
                })?;
            }
        }

        // Delete from database
        self.db
            .execute("DELETE FROM system_snapshots WHERE id = ?", [id])
            .to_db_result()?;

        Ok(())
    }

    /// Restore a snapshot
    pub fn restore_snapshot(&self, id: i64) -> Result<RestorePlan, IiError> {
        let snapshot = self
            .get_snapshot(id)?
            .ok_or_else(|| IiError::DatabaseError(rusqlite::Error::QueryReturnedNoRows))?;

        // Get current package state
        let current_state = self.capture_package_state()?;

        // Create restore plan
        let mut install_packages = Vec::new();
        let mut remove_packages = Vec::new();
        let mut update_packages = Vec::new();

        // Build maps for comparison
        let current_map: HashMap<&str, &PackageState> =
            current_state.iter().map(|p| (p.name.as_str(), p)).collect();
        let snapshot_map: HashMap<&str, &PackageState> = snapshot
            .package_state
            .iter()
            .map(|p| (p.name.as_str(), p))
            .collect();

        // Find packages to install (in snapshot but not current)
        for (name, pkg) in &snapshot_map {
            if !current_map.contains_key(name) {
                install_packages.push(RestorePackage {
                    name: name.to_string(),
                    version: pkg.version.clone(),
                    repo_name: pkg.repo_name.clone(),
                });
            }
        }

        // Find packages to remove (in current but not snapshot)
        for (name, pkg) in &current_map {
            if !snapshot_map.contains_key(name) {
                remove_packages.push(RestorePackage {
                    name: name.to_string(),
                    version: pkg.version.clone(),
                    repo_name: pkg.repo_name.clone(),
                });
            }
        }

        // Find packages to update (different versions)
        for (name, snapshot_pkg) in &snapshot_map {
            if let Some(current_pkg) = current_map.get(name) {
                if snapshot_pkg.version != current_pkg.version {
                    update_packages.push(RestoreUpdate {
                        name: name.to_string(),
                        old_version: current_pkg.version.clone(),
                        new_version: snapshot_pkg.version.clone(),
                        repo_name: snapshot_pkg.repo_name.clone(),
                    });
                }
            }
        }

        Ok(RestorePlan {
            snapshot_id: id,
            snapshot_name: snapshot.name.clone(),
            install_packages,
            remove_packages,
            update_packages,
            restore_files: snapshot.file_backup_path.is_some(),
        })
    }

    /// Get total storage used by snapshots
    pub fn get_total_storage(&self) -> Result<i64, IiError> {
        let total: i64 = self
            .db
            .query_row(
                "SELECT COALESCE(SUM(storage_size), 0) FROM system_snapshots",
                [],
                |row| row.get(0),
            )
            .to_db_result()?;
        Ok(total)
    }

    /// Garbage collect old automatic snapshots
    pub fn garbage_collect_snapshots(&self, keep_count: usize) -> Result<usize, IiError> {
        // Get automatic snapshots sorted by creation date (oldest first)
        let mut stmt = self
            .db
            .prepare(
                "SELECT id FROM system_snapshots
             WHERE is_automatic = 1
             ORDER BY created_at ASC",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([], |row| row.get::<_, i64>(0))
            .to_db_result()?;

        let mut snapshot_ids = Vec::new();
        for row in rows {
            snapshot_ids.push(row.to_db_result()?);
        }

        // Delete snapshots beyond keep_count
        let mut deleted = 0;
        for id in snapshot_ids.iter().skip(keep_count) {
            self.delete_snapshot(*id)?;
            deleted += 1;
        }

        Ok(deleted)
    }

    /// Create a pre-transaction snapshot
    pub fn create_pre_transaction_snapshot(&self, transaction_id: i64) -> Result<i64, IiError> {
        let name = format!("pre-tx-{}", transaction_id);
        let desc_string = format!("Automatic snapshot before transaction {}", transaction_id);
        let description = Some(desc_string.as_str());
        self.create_snapshot(
            &name,
            description,
            SnapshotType::PreTransaction,
            None,
            false, // Don't backup files for pre-tx snapshots
        )
    }
}

/// Restore plan for snapshot restoration
#[derive(Debug, Clone)]
pub struct RestorePlan {
    pub snapshot_id: i64,
    pub snapshot_name: String,
    pub install_packages: Vec<RestorePackage>,
    pub remove_packages: Vec<RestorePackage>,
    pub update_packages: Vec<RestoreUpdate>,
    pub restore_files: bool,
}

/// Package to install during restore
#[derive(Debug, Clone)]
pub struct RestorePackage {
    pub name: String,
    pub version: String,
    pub repo_name: String,
}

/// Package to update during restore
#[derive(Debug, Clone)]
pub struct RestoreUpdate {
    pub name: String,
    pub old_version: String,
    pub new_version: String,
    pub repo_name: String,
}

/// Helper function to parse datetime strings
fn parse_datetime(s: String) -> Result<DateTime<Utc>, rusqlite::Error> {
    s.parse()
        .map_err(|e: chrono::ParseError| rusqlite::Error::ToSqlConversionFailure(e.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::schema::SchemaManager;
    use crate::infra::temp::create_temp_dir;
    use tempfile::NamedTempFile;

    #[test]
    fn test_snapshot_creation() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let temp_dir = create_temp_dir().unwrap();
        let snapshot_mgr = SnapshotManager::new(&db, temp_dir.path());

        // Create snapshot
        let id = snapshot_mgr
            .create_snapshot(
                "test-snapshot",
                Some("Test snapshot"),
                SnapshotType::Manual,
                None,
                false,
            )
            .unwrap();
        assert!(id > 0);

        // Get snapshot
        let snapshot = snapshot_mgr.get_snapshot(id).unwrap();
        assert!(snapshot.is_some());
        assert_eq!(snapshot.unwrap().name, "test-snapshot");
    }

    #[test]
    fn test_snapshot_list() {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let temp_dir = create_temp_dir().unwrap();
        let snapshot_mgr = SnapshotManager::new(&db, temp_dir.path());

        // Create multiple snapshots
        snapshot_mgr
            .create_snapshot("snap1", None, SnapshotType::Manual, None, false)
            .unwrap();
        snapshot_mgr
            .create_snapshot("snap2", None, SnapshotType::Manual, None, false)
            .unwrap();

        // List snapshots
        let snapshots = snapshot_mgr.list_snapshots(None).unwrap();
        assert_eq!(snapshots.len(), 2);
    }
}
