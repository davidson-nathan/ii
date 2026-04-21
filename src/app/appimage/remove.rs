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
            "SELECT id, install_dir, launcher_path, desktop_entry_path
             FROM installed_packages
             WHERE name = ? AND slot = ? AND source = 'appimage'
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
                "DELETE FROM installed_packages WHERE id = ?",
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
        history.init().unwrap();

        history
            .db
            .execute(
                "CREATE TABLE IF NOT EXISTS installed_packages (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL,
                    version TEXT NOT NULL,
                    repo_name TEXT,
                    install_mode TEXT NOT NULL,
                    install_date TEXT NOT NULL,
                    last_checked TEXT,
                    latest_available TEXT,
                    install_dir TEXT,
                    launcher_path TEXT,
                    desktop_entry_path TEXT,
                    source TEXT NOT NULL DEFAULT 'native',
                    slot TEXT NOT NULL DEFAULT 'default'
                )",
                [],
            )
            .unwrap();

        let installed = temp.path().join("firefox.AppImage");
        let launcher = temp.path().join("firefox");
        let desktop = temp.path().join("firefox.desktop");
        std::fs::write(&installed, "binary").unwrap();
        std::fs::write(&launcher, "launcher").unwrap();
        std::fs::write(&desktop, "[Desktop Entry]").unwrap();

        history
            .db
            .execute(
                "INSERT INTO installed_packages (
                    name, version, repo_name, install_mode, install_date, install_dir,
                    launcher_path, desktop_entry_path, source, slot
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                rusqlite::params![
                    "firefox",
                    "123.0",
                    "appimage",
                    "user",
                    "2026-01-01T00:00:00Z",
                    installed.to_string_lossy(),
                    launcher.to_string_lossy(),
                    desktop.to_string_lossy(),
                    "appimage",
                    "default",
                ],
            )
            .unwrap();

        AppImageHandler::remove_installed_slot(&mut history, "firefox", None).unwrap();

        assert!(!installed.exists());
        assert!(!launcher.exists());
        assert!(!desktop.exists());

        let count: i64 = history
            .db
            .query_row("SELECT COUNT(*) FROM installed_packages", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, 0);
    }
}
