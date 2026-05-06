//! AppImage removal logic.

use super::types::AppImageHandler;
use crate::core::errors::{IiError, Result};
use crate::core::history::History;
use crate::core::IoResultExt;
use std::fs;

impl AppImageHandler {
    pub fn remove_installed_slot(
        history: &mut History,
        package_name: &str,
        slot: Option<&str>,
    ) -> Result<()> {
        let slot_name = slot.unwrap_or("default");

        let lookup = history.db.query_row(
            "SELECT id, install_path as install_dir, launcher_path, NULL as desktop_entry_path
             FROM packages
             WHERE name = ? AND slot = ? AND source_type = 'appimage'
             AND status = 'installed'
             LIMIT 1",
            rusqlite::params![package_name, slot_name],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            },
        );

        let (row_id, install_path, launcher_path, desktop_entry_path) = match lookup {
            Ok(data) => data,
            Err(rusqlite::Error::QueryReturnedNoRows) => {
                return Err(IiError::PackageNotInstalled(format!(
                    "{}@{}",
                    package_name, slot_name
                )))
            }
            Err(e) => return Err(IiError::DatabaseError(e)),
        };

        if let Some(path) = launcher_path {
            let launcher = std::path::PathBuf::from(path);
            if launcher.exists() {
                fs::remove_file(&launcher).to_io_result()?;
            }
        }

        if let Some(path) = desktop_entry_path {
            let desktop = std::path::PathBuf::from(path);
            if desktop.exists() {
                fs::remove_file(&desktop).to_io_result()?;
            }
        }

        if let Some(path) = install_path {
            let appimage = std::path::PathBuf::from(path);
            if appimage.exists() {
                fs::remove_file(&appimage).to_io_result()?;
            }
        }

        history.record_remove_for_installed(package_name, Some(slot_name))?;
        history
            .db
            .execute(
                "DELETE FROM packages WHERE id = ?",
                rusqlite::params![row_id],
            )
            .map_err(IiError::DatabaseError)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_installed_slot_removes_files_and_row() {
        let temp = tempfile::tempdir().unwrap();
        let db_path = temp.path().join("history.db");
        let mut history = History::new(&db_path).unwrap();
        crate::core::schema::SchemaManager::initialize(&history.db).unwrap();

        let installed = temp.path().join("firefox.AppImage");
        let launcher = temp.path().join("firefox");
        std::fs::write(&installed, "binary").unwrap();
        std::fs::write(&launcher, "launcher").unwrap();

        history
            .db
            .execute(
                "INSERT INTO packages (name, version, source_name, source_type, install_mode, install_path, launcher_path, slot, status)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'installed')",
                rusqlite::params![
                    "firefox",
                    "123.0",
                    "appimage",
                    "appimage",
                    "user",
                    installed.to_string_lossy(),
                    launcher.to_string_lossy(),
                    "default",
                ],
            )
            .unwrap();

        AppImageHandler::remove_installed_slot(&mut history, "firefox", None).unwrap();

        assert!(!installed.exists());
        assert!(!launcher.exists());

        let count: i64 = history
            .db
            .query_row(
                "SELECT COUNT(*) FROM packages WHERE name = 'firefox'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }
}
