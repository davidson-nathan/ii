use crate::core::errors::{IiError, Result};
use crate::core::history::History;

pub fn remove_git_package(
    history: &mut History,
    package_name: &str,
    slot: Option<&str>,
) -> Result<()> {
    let slot_name = slot.unwrap_or("default");

    let lookup = history.db.query_row(
        "SELECT id, install_dir, launcher_path, desktop_entry_path
         FROM installed_packages
         WHERE name = ? AND slot = ? AND source IN ('git-github', 'git-gitlab')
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

    let (row_id, install_dir, launcher_path, desktop_entry_path) = match lookup {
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
            std::fs::remove_file(&launcher).map_err(IiError::IoError)?;
        }
    }

    if let Some(path) = desktop_entry_path {
        let desktop = std::path::PathBuf::from(path);
        if desktop.exists() {
            std::fs::remove_file(&desktop).map_err(IiError::IoError)?;
        }
    }

    if let Some(path) = install_dir {
        let install = std::path::PathBuf::from(path);
        if install.exists() {
            std::fs::remove_dir_all(&install).map_err(IiError::IoError)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_git_package_cleans_files_and_db_metadata() {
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

        let install_dir = temp.path().join("app");
        std::fs::create_dir_all(&install_dir).unwrap();
        let launcher = temp.path().join("bat");
        let desktop = temp.path().join("bat.desktop");
        std::fs::write(&launcher, "binary").unwrap();
        std::fs::write(&desktop, "[Desktop Entry]").unwrap();

        history
            .db
            .execute(
                "INSERT INTO installed_packages (
                    name, version, repo_name, install_mode, install_date, install_dir,
                    launcher_path, desktop_entry_path, source, slot
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                rusqlite::params![
                    "bat",
                    "1.0.0",
                    "git-github-sharkdp-bat",
                    "user",
                    "2026-01-01T00:00:00Z",
                    install_dir.to_string_lossy(),
                    launcher.to_string_lossy(),
                    desktop.to_string_lossy(),
                    "git-github",
                    "default",
                ],
            )
            .unwrap();

        remove_git_package(&mut history, "bat", None).unwrap();

        assert!(!launcher.exists());
        assert!(!desktop.exists());
        assert!(!install_dir.exists());

        let count: i64 = history
            .db
            .query_row("SELECT COUNT(*) FROM installed_packages", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, 0);
    }
}
