use std::fs;
use std::path::PathBuf;

use rusqlite::{params, Connection};

use crate::app::tar_install::{TarInstallError, TarInstallResult};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CleanupReport {
    pub removed_symlinks: usize,
    pub removed_slots: usize,
}

#[derive(Debug)]
pub struct SlotCleanup {
    db: Connection,
}

impl SlotCleanup {
    pub fn new(db: Connection) -> Self {
        Self { db }
    }

    pub fn cleanup_orphans(&self) -> TarInstallResult<CleanupReport> {
        let mut report = CleanupReport::default();
        let mut stmt = self.db.prepare(
            "SELECT b.id, b.symlink_path, s.id
             FROM tar_binaries b
             LEFT JOIN tar_slots s ON s.id = b.slot_id",
        )?;

        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<i64>>(2)?,
            ))
        })?;

        for row in rows {
            let (binary_id, symlink_path, slot_id) = row?;
            let path = PathBuf::from(&symlink_path);
            let orphaned = slot_id.is_none() || !path.exists();
            if orphaned {
                if path.exists() {
                    let _ = fs::remove_file(&path);
                }
                self.db
                    .execute("DELETE FROM tar_binaries WHERE id = ?", [binary_id])?;
                report.removed_symlinks += 1;
            }
        }
        Ok(report)
    }

    pub fn cleanup_slot(&self, package_name: &str, slot_name: &str) -> TarInstallResult<()> {
        let slot_row = self.db.query_row(
            "SELECT id, install_path FROM tar_slots WHERE package_name = ? AND slot_name = ?",
            params![package_name, slot_name],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
        );

        let (slot_id, install_path) = match slot_row {
            Ok(data) => data,
            Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(()),
            Err(error) => return Err(TarInstallError::Database(error)),
        };

        let mut stmt = self
            .db
            .prepare("SELECT symlink_path FROM tar_binaries WHERE slot_id = ?")?;
        let rows = stmt.query_map([slot_id], |row| row.get::<_, String>(0))?;
        for row in rows {
            let symlink = PathBuf::from(row?);
            if symlink.exists() {
                fs::remove_file(symlink)?;
            }
        }

        let install_dir = PathBuf::from(&install_path);
        if !is_safe_install_dir(&install_dir) {
            return Err(TarInstallError::Install(format!(
                "refusing to remove unsafe slot path '{}'",
                install_dir.display()
            )));
        }
        if install_dir.exists() {
            fs::remove_dir_all(install_dir)?;
        }

        self.db
            .execute("DELETE FROM tar_binaries WHERE slot_id = ?", [slot_id])?;
        self.db.execute(
            "DELETE FROM tar_packages WHERE name = ? AND slot = ?",
            params![package_name, slot_name],
        )?;
        self.db.execute(
            "DELETE FROM tar_slots WHERE package_name = ? AND slot_name = ?",
            params![package_name, slot_name],
        )?;
        Ok(())
    }
}

fn is_safe_install_dir(path: &PathBuf) -> bool {
    if path.as_os_str().is_empty() {
        return false;
    }
    path != &PathBuf::from("/")
}
