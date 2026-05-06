use std::fs;
use std::path::PathBuf;

use rusqlite::Connection;

use crate::app::tar::{TarInstallError, TarInstallResult};
use crate::core::dal::{PackageRepository, PackageBinaryRepository};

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
            "SELECT pb.id, pb.symlink_path, p.id
             FROM package_binaries pb
             LEFT JOIN packages p ON p.id = pb.package_id
             WHERE p.source_type = 'tar'",
        )?;

        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<i64>>(2)?,
            ))
        })?;

        for row in rows {
            let (binary_id, symlink_path, package_id) = row?;
            let path = PathBuf::from(&symlink_path);
            let orphaned = package_id.is_none() || !path.exists();
            if orphaned {
                if path.exists() {
                    let _ = fs::remove_file(&path);
                }
                self.db
                    .execute("DELETE FROM package_binaries WHERE id = ?", [binary_id])?;
                report.removed_symlinks += 1;
            }
        }
        Ok(report)
    }

    pub fn cleanup_slot(&self, package_name: &str, slot_name: &str) -> TarInstallResult<()> {
        let pkg_repo = PackageRepository::new(&self.db);
        let package = pkg_repo.get_by_identity(
            package_name,
            "tar",
            "local-tar",
            slot_name,
        )?;

        let (package_id, install_path) = match package {
            Some(pkg) => (pkg.id, pkg.install_path),
            None => return Ok(()),
        };

        let binary_repo = PackageBinaryRepository::new(&self.db);
        let binaries = binary_repo.list_by_package_id(package_id)?;

        for binary in binaries {
            let symlink = PathBuf::from(&binary.symlink_path);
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

        // Delete binaries and package
        binary_repo.delete_by_package_id(package_id)?;
        pkg_repo.delete(package_id)?;

        Ok(())
    }
}

fn is_safe_install_dir(path: &PathBuf) -> bool {
    if path.as_os_str().is_empty() {
        return false;
    }
    path != &PathBuf::from("/")
}
