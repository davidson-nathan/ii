//! Cross-distro package updater
//!
//! This module provides functionality for updating cross-distro packages
//! with version comparison and dependency resolution.

use crate::backends::cross::manager::{PackageInfo, RepoManager};
use crate::config::Config;
use crate::core::dal::repository::RepositoryManager;
use crate::core::errors::{IiError, Result};
use crate::core::history::{History, VersionCompare};
use crate::core::repository_service::RepositoryService;
use std::sync::{Arc, Mutex};

/// Cross-distro package updater
#[derive(Debug)]
pub struct CrossUpdater {
    config: Arc<Config>,
    repo_manager: RepoManager,
}

impl CrossUpdater {
    /// Create a new cross-distro updater
    pub fn new(config: Arc<Config>) -> Self {
        Self {
            repo_manager: RepoManager::new(Arc::clone(&config)),
            config,
        }
    }

    /// Check for available updates for all installed packages
    pub async fn check_updates(&self, history: &History) -> Result<Vec<UpdateInfo>> {
        let installed_packages = history.list_packages()?;
        let repo_mgr = RepositoryManager::new(&history.db);
        let _repos = repo_mgr.list_enabled_repositories()?;
        let total = installed_packages.len();
        let mut updates = Vec::with_capacity(installed_packages.len());

        for (index, pkg) in installed_packages.iter().enumerate() {
            println!("==> Checking {}/{}: {}", index + 1, total, pkg.name);

            let repo_info = repo_mgr.get_by_name(&pkg.repo_name).ok().flatten();
            if let Some(repo_info) = repo_info {
                if !repo_info.enabled {
                    continue;
                }
                match self.repo_manager.search_repo(&repo_info, &pkg.name).await {
                    Ok(Some(latest)) => {
                        let comparison =
                            crate::core::history::compare_versions(&pkg.version, &latest.version);

                        if comparison == VersionCompare::Greater {
                            updates.push(UpdateInfo {
                                name: pkg.name.clone(),
                                current_version: pkg.version.clone(),
                                latest_version: latest.version.clone(),
                                repo_name: repo_info.name.clone(),
                                repo_type: repo_info.repo_type.clone(),
                                package_info: latest,
                            });
                        }
                    }
                    _ => {
                        tracing::warn!("Could not check for updates for {}", pkg.name);
                    }
                }
            }
        }

        Ok(updates)
    }

    /// Check for available updates for a specific package
    pub async fn check_update_for_package(
        &self,
        history: &History,
        package_name: &str,
    ) -> Result<Option<UpdateInfo>> {
        let installed = history.get_package(package_name)?;
        let installed = match installed {
            Some(pkg) => pkg,
            None => return Ok(None),
        };

        // Use RepositoryManager to query repository from database by name
        let repo_mgr = RepositoryManager::new(&history.db);
        let repo_info = repo_mgr.get_by_name(&installed.repo_name).ok().flatten();
        let repo_info = match repo_info {
            Some(r) => r,
            None => return Ok(None),
        };

        // Only check enabled repositories
        if !repo_info.enabled {
            return Ok(None);
        }

        match self
            .repo_manager
            .search_repo(&repo_info, package_name)
            .await
        {
            Ok(Some(latest)) => {
                let comparison =
                    crate::core::history::compare_versions(&installed.version, &latest.version);

                if comparison == VersionCompare::Greater {
                    Ok(Some(UpdateInfo {
                        name: installed.name.clone(),
                        current_version: installed.version.clone(),
                        latest_version: latest.version.clone(),
                        repo_name: repo_info.name.clone(),
                        repo_type: repo_info.repo_type.clone(),
                        package_info: latest,
                    }))
                } else {
                    Ok(None)
                }
            }
            _ => Ok(None),
        }
    }

    /// Update a single package
    pub async fn update_package(
        &self,
        history: &mut History,
        package_name: &str,
    ) -> Result<UpdateResult> {
        // Check if package is installed
        let installed = history.get_package(package_name)?;
        let installed = match installed {
            Some(pkg) => pkg,
            None => {
                return Ok(UpdateResult {
                    name: package_name.to_string(),
                    success: false,
                    message: format!("Package '{}' is not installed", package_name),
                });
            }
        };

        // Check for updates
        let update_info = match self.check_update_for_package(history, package_name).await? {
            Some(info) => info,
            None => {
                return Ok(UpdateResult {
                    name: package_name.to_string(),
                    success: true,
                    message: format!(
                        "Package '{}' is already up to date ({})",
                        package_name, installed.version
                    ),
                });
            }
        };

        // Perform the update
        match self.perform_update(&update_info).await {
            Ok(_) => {
                // Update database
                history.update_package_version(package_name, &update_info.latest_version)?;

                Ok(UpdateResult {
                    name: package_name.to_string(),
                    success: true,
                    message: format!(
                        "Successfully updated '{}' from {} to {}",
                        package_name, update_info.current_version, update_info.latest_version
                    ),
                })
            }
            Err(e) => Ok(UpdateResult {
                name: package_name.to_string(),
                success: false,
                message: format!("Failed to update '{}': {}", package_name, e),
            }),
        }
    }

    /// Update all packages with available updates
    pub async fn update_all(&self, history: &mut History) -> Result<Vec<UpdateResult>> {
        let updates = self.check_updates(history).await?;

        if updates.is_empty() {
            return Ok(vec![UpdateResult {
                name: "all".to_string(),
                success: true,
                message: "All packages are up to date".to_string(),
            }]);
        }

        let mut results = Vec::new();

        for update in updates {
            let result = self.update_package(history, &update.name).await?;
            results.push(result);
        }

        Ok(results)
    }

    /// Perform the actual update operation
    pub async fn perform_update(&self, update_info: &UpdateInfo) -> Result<()> {
        // For tarball packages, use direct extraction (like install)
        if update_info.repo_type == "tarball" {
            return self.perform_tarball_update(update_info).await;
        }

        // For deb/rpm packages, use makepkg flow
        self.perform_makepkg_update(update_info).await
    }

    /// Update a tarball package using direct extraction
    async fn perform_tarball_update(&self, update_info: &UpdateInfo) -> Result<()> {
        let downloads_dir =
            crate::core::cache::CacheManager::new(self.config.cache_runtime_config())
                .map(|manager| manager.downloads_path())
                .unwrap_or_else(|_| self.config.cache_dir.clone());

        let download_path = downloads_dir.join(&update_info.package_info.filename);

        // Download if needed
        if !download_path.exists() {
            std::fs::create_dir_all(&downloads_dir)?;
            println!("==> Downloading source...");
            let mut downloader = crate::infra::download::Downloader::new()
                .with_rate_limiter(self.config.rate_limiter.clone());
            downloader
                .download_with_progress(&update_info.package_info.url, &download_path)
                .await?;
        }

        // Get install directory from config
        let is_root = crate::security::Security::is_root();
        let install_root = if is_root {
            std::path::PathBuf::from("/opt/ii/apps")
        } else {
            dirs::data_local_dir()
                .unwrap_or_else(|| std::path::PathBuf::from("~/.local/share"))
                .join("ii/apps")
        };
        let install_dir = install_root.join(&update_info.name);
        let backup_dir = install_root.join(format!("{}.backup", update_info.name));

        // Backup old installation (rename instead of delete)
        let had_old_install = install_dir.exists();
        if had_old_install {
            println!("==> Backing up old version...");
            // Remove old backup if exists
            if backup_dir.exists() {
                std::fs::remove_dir_all(&backup_dir)?;
            }
            // Rename current installation to backup
            std::fs::rename(&install_dir, &backup_dir)?;
        }

        // Create new installation directory
        std::fs::create_dir_all(&install_dir)?;

        // Extract tarball
        println!("==> Extracting package...");
        let extract_result =
            crate::app::cross_install::extract_tarball_with_progress(&download_path, &install_dir);

        // If extraction failed, restore backup
        if let Err(e) = extract_result {
            eprintln!("error: Extraction failed: {}", e);
            if had_old_install {
                println!("==> Restoring backup...");
                // Remove failed extraction
                let _ = std::fs::remove_dir_all(&install_dir);
                // Restore backup
                if let Err(restore_err) = std::fs::rename(&backup_dir, &install_dir) {
                    eprintln!("error: Failed to restore backup: {}", restore_err);
                    return Err(e);
                }
                println!("==> Backup restored successfully");
            }
            return Err(e);
        }

        // Fix chrome-sandbox permissions if needed
        let sandbox_result =
            crate::app::cross_install::check_and_fix_chromium_sandbox(&install_dir);
        if let Err(e) = sandbox_result {
            eprintln!("warning: Failed to fix chrome-sandbox permissions: {}", e);
            // Don't fail the whole update for this
        }

        // Create launcher
        let bin_dir = if is_root {
            std::path::PathBuf::from("/usr/local/bin")
        } else {
            dirs::executable_dir().unwrap_or_else(|| std::path::PathBuf::from("~/.local/bin"))
        };
        std::fs::create_dir_all(&bin_dir)?;

        let executable =
            crate::app::cross_install::find_best_executable(&install_dir, &update_info.name)?
                .ok_or_else(|| {
                    IiError::PackageOperationFailed("No executable found".to_string())
                })?;

        let launcher_path = bin_dir.join(&update_info.name);
        crate::app::cross_install::write_launcher_script(&launcher_path, &executable)?;

        // Create desktop entry
        let desktop_dir = if is_root {
            std::path::PathBuf::from("/usr/share/applications")
        } else {
            dirs::data_dir()
                .unwrap_or_else(|| std::path::PathBuf::from("~/.local/share"))
                .join("applications")
        };
        std::fs::create_dir_all(&desktop_dir)?;

        let desktop_path = desktop_dir.join(format!("{}.desktop", update_info.name));
        crate::app::cross_install::write_desktop_entry(
            &desktop_path,
            &update_info.name,
            &launcher_path,
            &install_dir,
        )?;

        // Success - remove backup
        if had_old_install && backup_dir.exists() {
            println!("==> Cleaning up backup...");
            std::fs::remove_dir_all(&backup_dir)?;
        }

        println!("==> Successfully updated {}", update_info.name);
        Ok(())
    }

    /// Update a deb/rpm package using makepkg
    async fn perform_makepkg_update(&self, update_info: &UpdateInfo) -> Result<()> {
        let downloads_dir =
            crate::core::cache::CacheManager::new(self.config.cache_runtime_config())
                .map(|manager| manager.downloads_path())
                .unwrap_or_else(|_| self.config.cache_dir.clone());
        let download_cache =
            crate::core::cache::CacheManager::new(self.config.cache_runtime_config())
                .ok()
                .map(|manager| manager.download_cache());

        // Download the package
        let download_path = downloads_dir.join(&update_info.package_info.filename);

        // Check if we need to download (either doesn't exist or is corrupt)
        let need_download = if download_path.exists() {
            if let Some(expected_sha256) = &update_info.package_info.sha256 {
                if let Ok(metadata) = std::fs::metadata(&download_path) {
                    if metadata.len() == 0 {
                        true
                    } else {
                        let downloader = crate::infra::download::Downloader::new();
                        match downloader.verify_sha256(&download_path, expected_sha256) {
                            Ok(true) => false,
                            _ => {
                                let _ = std::fs::remove_file(&download_path);
                                true
                            }
                        }
                    }
                } else {
                    true
                }
            } else {
                if let Ok(metadata) = std::fs::metadata(&download_path) {
                    metadata.len() == 0
                } else {
                    true
                }
            }
        } else {
            true
        };

        if need_download {
            std::fs::create_dir_all(&downloads_dir)?;
            println!(
                "==> Downloading source ({} MiB)...",
                download_path
                    .metadata()
                    .map(|m| m.len() / 1_048_576)
                    .unwrap_or(0)
                    .max(1)
            );
            let mut downloader = crate::infra::download::Downloader::new()
                .with_rate_limiter(self.config.rate_limiter.clone());
            downloader
                .download_with_progress(&update_info.package_info.url, &download_path)
                .await?;

            if let Some(expected_sha256) = &update_info.package_info.sha256 {
                let downloader = crate::infra::download::Downloader::new();
                if let Ok(false) = downloader.verify_sha256(&download_path, expected_sha256) {
                    return Err(IiError::VerificationFailed(format!(
                        "Downloaded file {} has invalid hash",
                        update_info.package_info.filename
                    )));
                }
            }

            if let Some(cache) = &download_cache {
                cache.set(
                    &update_info.package_info.url,
                    &download_path,
                    update_info.package_info.sha256.clone(),
                )?;
            }
        }

        // Generate PKGBUILD for the foreign package
        let build_dir = self
            .config
            .build_root
            .join(format!("ii-cross-{}", update_info.name));
        std::fs::create_dir_all(&build_dir)?;

        // Copy the downloaded package to build source directory
        let src_dir = build_dir.join("src");
        std::fs::create_dir_all(&src_dir)?;
        let src_file = src_dir.join(&update_info.package_info.filename);
        if src_file.exists() {
            std::fs::remove_file(&src_file)?;
        }
        std::fs::copy(&download_path, &src_file)?;

        // Create RepositoryService with a NEW connection to the same database
        let db_conn =
            rusqlite::Connection::open(&self.config.db_path).map_err(IiError::DatabaseError)?;
        let db_arc = Arc::new(Mutex::new(db_conn));
        let repository_service = RepositoryService::new(db_arc);
        let pkgbuild_content = crate::app::cross_install::generate_pkgbuild_for_cross(
            &self.config,
            &update_info.package_info,
            update_info,
            &repository_service,
        )?;

        // Modify PKGBUILD to use local source file
        let pkgbuild_path = build_dir.join("PKGBUILD");
        let pkgbuild_with_local_source = pkgbuild_content.replace(
            &update_info.package_info.url,
            &src_file.display().to_string(),
        );
        std::fs::write(&pkgbuild_path, pkgbuild_with_local_source)?;

        // Build the package (unsandboxed - bwrap may not be available)
        println!("==> Building package...");
        let built_pkg =
            crate::builder::MakepkgBuilder::build_unsandboxed(&build_dir.join("PKGBUILD"), true)?;

        // Install the package using pacman
        println!("==> Installing package...");
        use std::process::Command;
        let built_pkg_str = built_pkg
            .to_str()
            .ok_or_else(|| IiError::InvalidPath(built_pkg.clone()))?;
        let status = Command::new("sudo")
            .args(["pacman", "-U", "--noconfirm", built_pkg_str])
            .status()
            .map_err(IiError::IoError)?;

        if !status.success() {
            return Err(IiError::PackageOperationFailed(format!(
                "Failed to install package: exit code {:?}",
                status.code()
            )));
        }

        Ok(())
    }

    /// Reinstall a package (for --overwrite flag)
    pub async fn reinstall_package(
        &self,
        history: &mut History,
        package_name: &str,
        pkg_info: &PackageInfo,
    ) -> Result<UpdateResult> {
        let update_info = UpdateInfo {
            name: package_name.to_string(),
            current_version: history
                .get_package(package_name)?
                .map(|p| p.version)
                .unwrap_or_else(|| "unknown".to_string()),
            latest_version: pkg_info.version.clone(),
            repo_name: pkg_info.repo_name.clone(),
            repo_type: "tarball".to_string(),
            package_info: pkg_info.clone(),
        };

        match self.perform_update(&update_info).await {
            Ok(_) => {
                history.update_package_version(package_name, &update_info.latest_version)?;
                Ok(UpdateResult {
                    name: package_name.to_string(),
                    success: true,
                    message: format!("Successfully reinstalled '{}'", package_name),
                })
            }
            Err(e) => Ok(UpdateResult {
                name: package_name.to_string(),
                success: false,
                message: format!("Failed to reinstall '{}': {}", package_name, e),
            }),
        }
    }
}

/// Information about an available update
#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub name: String,
    pub current_version: String,
    pub latest_version: String,
    pub repo_name: String,
    pub repo_type: String,
    pub package_info: PackageInfo,
}

/// Result of an update operation
#[derive(Debug, Clone)]
pub struct UpdateResult {
    pub name: String,
    pub success: bool,
    pub message: String,
}

/// Synchronous wrapper for CrossUpdater::check_updates
pub fn cross_updater_check_updates_sync(
    updater: &CrossUpdater,
    history: &History,
) -> Result<Vec<UpdateInfo>> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| {
            crate::core::errors::IiError::Unknown("No tokio runtime available".to_string())
        })?
        .block_on(async { updater.check_updates(history).await })
}

/// Synchronous wrapper for CrossUpdater::check_update_for_package
pub fn cross_updater_check_update_for_package_sync(
    updater: &CrossUpdater,
    history: &History,
    package_name: &str,
) -> Result<Option<UpdateInfo>> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| {
            crate::core::errors::IiError::Unknown("No tokio runtime available".to_string())
        })?
        .block_on(async {
            updater
                .check_update_for_package(history, package_name)
                .await
        })
}

/// Synchronous wrapper for CrossUpdater::update_package
pub fn cross_updater_update_package_sync(
    updater: &CrossUpdater,
    history: &mut History,
    package_name: &str,
) -> Result<UpdateResult> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| {
            crate::core::errors::IiError::Unknown("No tokio runtime available".to_string())
        })?
        .block_on(async { updater.update_package(history, package_name).await })
}

/// Synchronous wrapper for CrossUpdater::update_all
pub fn cross_updater_update_all_sync(
    updater: &CrossUpdater,
    history: &mut History,
) -> Result<Vec<UpdateResult>> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| {
            crate::core::errors::IiError::Unknown("No tokio runtime available".to_string())
        })?
        .block_on(async { updater.update_all(history).await })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_update_result() {
        let result = UpdateResult {
            name: "test-pkg".to_string(),
            success: true,
            message: "Successfully updated".to_string(),
        };

        assert_eq!(result.name, "test-pkg");
        assert!(result.success);
    }
}
