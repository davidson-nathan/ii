use crate::core::errors::{IiError, Result};
use crate::core::history::History;
use std::path::PathBuf;

pub fn remove_git_package(
    history: &mut History,
    package_name: &str,
    slot: Option<&str>,
) -> Result<()> {
    let slot_name = slot.unwrap_or("default");

    let lookup = history.db.query_row(
        "SELECT id, install_path as install_dir, launcher_path
         FROM packages
         WHERE name = ? AND slot = ? AND source_type IN ('git-github', 'git-gitlab')
         AND status = 'installed'
         LIMIT 1",
        rusqlite::params![package_name, slot_name],
        |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        },
    );

    let (row_id, install_dir, launcher_path) = match lookup {
        Ok(data) => data,
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            return Err(IiError::PackageNotInstalled(format!(
                "{}@{}",
                package_name, slot_name
            )))
        }
        Err(e) => return Err(IiError::DatabaseError(e)),
    };

    let desktop_paths: Vec<PathBuf> =
        crate::core::dal::PackageDesktopEntryRepository::new(&history.db)
            .list_by_package_id(row_id)?
            .into_iter()
            .map(|entry| PathBuf::from(entry.desktop_entry_path))
            .filter(|path| path.extension().is_some_and(|ext| ext == "desktop"))
            .collect();

    if let Some(path) = launcher_path {
        let launcher = PathBuf::from(path);
        if launcher.symlink_metadata().is_ok() {
            std::fs::remove_file(&launcher).map_err(IiError::IoError)?;
        }
    }

    for desktop in desktop_paths {
        if desktop.symlink_metadata().is_ok() {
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
            "DELETE FROM packages WHERE id = ?",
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
        crate::core::schema::SchemaManager::initialize(&history.db).unwrap();

        let install_dir = temp.path().join("app");
        std::fs::create_dir_all(&install_dir).unwrap();
        let executable = install_dir.join("binary");
        std::fs::write(&executable, "binary").unwrap();
        let launcher = temp.path().join("bat");
        std::os::unix::fs::symlink(&executable, &launcher).unwrap();

        history
            .upsert_git_package_metadata(
                "bat",
                "git-github",
                "https://github.com/example/bat",
                "1.0.0",
                None,
                install_dir.to_str().unwrap(),
                executable.to_str().unwrap(),
                launcher.to_str().unwrap(),
                None,
                None,
                false,
                None,
                None,
                "default",
            )
            .unwrap();
        let (target, link): (String, String) = history
            .db
            .query_row(
                "SELECT target_path, symlink_path FROM package_binaries",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(PathBuf::from(target), executable);
        assert_eq!(PathBuf::from(link), launcher);

        remove_git_package(&mut history, "bat", None).unwrap();

        assert!(launcher.symlink_metadata().is_err());
        assert!(!install_dir.exists());

        let count: i64 = history
            .db
            .query_row(
                "SELECT COUNT(*) FROM packages WHERE name = 'bat'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }
}
