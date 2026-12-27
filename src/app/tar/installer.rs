use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use tempfile::Builder;

use crate::app::tar::{TarInstallConfig, TarInstallError, TarInstallResult};

#[derive(Debug, Clone)]
pub struct TarInstallOutcome {
    pub install_dir: PathBuf,
    pub binary_symlinks: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default)]
pub struct TarInstaller;

impl TarInstaller {
    pub fn new() -> Self {
        Self
    }

    pub fn install(
        &self,
        archive_path: &Path,
        config: &TarInstallConfig,
    ) -> TarInstallResult<TarInstallOutcome> {
        if !archive_path.exists() {
            return Err(TarInstallError::Install(format!(
                "archive not found: {}",
                archive_path.display()
            )));
        }

        fs::create_dir_all(&config.install_root)?;
        fs::create_dir_all(&config.bin_dir)?;

        let install_dir =
            Self::slot_install_path(&config.install_root, &config.package, &config.slot);
        let staging_root = Builder::new()
            .prefix("ii-tar-install-")
            .tempdir_in(&config.install_root)?;
        let staged_install_dir = staging_root.path().join("install");
        fs::create_dir_all(&staged_install_dir)?;

        self.extract(archive_path, &staged_install_dir)?;

        let backup_dir = if install_dir.exists() {
            let backup = install_dir
                .parent()
                .unwrap_or_else(|| Path::new("/tmp"))
                .join(format!(
                    ".ii-backup-{}-{}",
                    config.package,
                    crate::infra::random::random_uuid_v4_simple().map_err(TarInstallError::from)?
                ));
            fs::rename(&install_dir, &backup)?;
            Some(backup)
        } else {
            None
        };

        if let Err(error) = fs::rename(&staged_install_dir, &install_dir) {
            if let Some(backup) = backup_dir.as_ref() {
                let _ = fs::rename(backup, &install_dir);
            }
            return Err(TarInstallError::Io(error));
        }

        if let Some(backup) = backup_dir {
            let _ = fs::remove_dir_all(backup);
        }

        let mut symlinks = self.create_slot_symlinks(config, &install_dir)?;

        if config.set_default {
            let default_links = Self::set_default_symlinks(
                &config.package,
                &install_dir,
                &config.install_root,
                &config.bin_dir,
            )?;
            symlinks.extend(default_links);
        }

        Ok(TarInstallOutcome {
            install_dir,
            binary_symlinks: symlinks,
        })
    }

    pub fn extract(&self, archive_path: &Path, destination: &Path) -> TarInstallResult<()> {
        crate::infra::safe_extract::extract(
            archive_path,
            destination,
            &crate::infra::safe_extract::ExtractPolicy::default(),
        )
        .map_err(TarInstallError::from)
    }

    pub fn slot_install_path(root: &Path, package: &str, slot: &str) -> PathBuf {
        if slot == "default" {
            root.join(package)
        } else {
            root.join(format!("{}-{}", package, slot))
        }
    }

    pub fn set_default_symlinks(
        package: &str,
        slot_install_dir: &Path,
        install_root: &Path,
        bin_dir: &Path,
    ) -> TarInstallResult<Vec<PathBuf>> {
        let mut created = Vec::new();
        let binaries = collect_bin_targets(slot_install_dir)?;
        for (name, target) in binaries {
            let default_link = bin_dir.join(name);
            upsert_symlink(&target, &default_link)?;
            created.push(default_link);
        }

        let package_link = install_root.join(package);
        upsert_symlink(slot_install_dir, &package_link)?;
        created.push(package_link);
        Ok(created)
    }

    fn create_slot_symlinks(
        &self,
        config: &TarInstallConfig,
        install_dir: &Path,
    ) -> TarInstallResult<Vec<PathBuf>> {
        let mut created = Vec::new();
        if config.slot == "default" {
            return Ok(created);
        }

        let binaries = collect_bin_targets(install_dir)?;
        for (name, target) in binaries {
            if name == config.package {
                let link = config.bin_dir.join(format!("{}-{}", name, config.slot));
                upsert_symlink(&target, &link)?;
                created.push(link);
            }
        }
        Ok(created)
    }
}

fn collect_bin_targets(install_dir: &Path) -> TarInstallResult<Vec<(String, PathBuf)>> {
    let bin_dir = install_dir.join("bin");
    if !bin_dir.exists() {
        return Ok(Vec::new());
    }
    let mut binaries = Vec::new();
    for entry in fs::read_dir(bin_dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let metadata = fs::metadata(&path)?;
        if metadata.permissions().mode() & 0o111 == 0 {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        binaries.push((name, path));
    }
    Ok(binaries)
}

fn upsert_symlink(target: &Path, link_path: &Path) -> TarInstallResult<()> {
    if link_path.exists() || link_path.is_symlink() {
        if link_path.is_dir() && !link_path.is_symlink() {
            fs::remove_dir_all(link_path)?;
        } else {
            fs::remove_file(link_path)?;
        }
    }
    std::os::unix::fs::symlink(target, link_path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::TarInstaller;
    use std::path::Path;

    #[test]
    fn slot_path_for_default_slot() {
        let path = TarInstaller::slot_install_path(Path::new("/tmp/apps"), "go", "default");
        assert_eq!(path, Path::new("/tmp/apps/go"));
    }

    #[test]
    fn slot_path_for_named_slot() {
        let path = TarInstaller::slot_install_path(Path::new("/tmp/apps"), "go", "1.22");
        assert_eq!(path, Path::new("/tmp/apps/go-1.22"));
    }
}
