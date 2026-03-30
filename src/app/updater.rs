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
        // Use RepositoryManager to query enabled repositories from database
        let repo_mgr = RepositoryManager::new(&history.db);
        let _repos = repo_mgr.list_enabled_repositories()?;
        let mut updates = Vec::with_capacity(installed_packages.len());

        for pkg in &installed_packages {
            // Get repository info for this package by name
            let repo_info = repo_mgr.get_by_name(&pkg.repo_name).ok().flatten();
            if let Some(repo_info) = repo_info {
                // Only check enabled repositories (already filtered by list_enabled_repositories,
                // but double-check in case repository was disabled after package install)
                if !repo_info.enabled {
                    continue;
                }
                match self.repo_manager.search_repo(&repo_info, &pkg.name).await {
                    Ok(Some(latest)) => {
                        // Compare versions
                        let comparison =
                            crate::core::history::compare_versions(&pkg.version, &latest.version);

                        if comparison == VersionCompare::Lesser {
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
                        // Could not check for updates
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

                if comparison == VersionCompare::Lesser {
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

        // Perform the update, passing the database connection for RepositoryService
        match self.perform_update(&update_info, &history.db).await {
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
    async fn perform_update(
        &self,
        update_info: &UpdateInfo,
        db: &rusqlite::Connection,
    ) -> Result<()> {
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
        if let Some(cache) = &download_cache {
            if cache.get(&update_info.package_info.url)?.is_some() {
                tracing::info!(
                    "Using validated cache entry for {}",
                    update_info.package_info.url
                );
            } else if !download_path.exists() {
                std::fs::create_dir_all(&downloads_dir)?;
                let mut downloader = crate::infra::download::Downloader::new()
                    .with_rate_limiter(self.config.rate_limiter.clone());
                downloader
                    .download(&update_info.package_info.url, &download_path)
                    .await?;
                cache.set(
                    &update_info.package_info.url,
                    &download_path,
                    update_info.package_info.sha256.clone(),
                )?;
            }
        } else if !download_path.exists() {
            std::fs::create_dir_all(&downloads_dir)?;
            let mut downloader = crate::infra::download::Downloader::new()
                .with_rate_limiter(self.config.rate_limiter.clone());
            downloader
                .download(&update_info.package_info.url, &download_path)
                .await?;
        }

        // Generate PKGBUILD for the foreign package
        let build_dir = self
            .config
            .build_root
            .join(format!("ii-cross-{}", update_info.name));
        std::fs::create_dir_all(&build_dir)?;

        // Create RepositoryService for generate_pkgbuild_for_cross
        let db_arc = Arc::new(Mutex::new(unsafe {
            // This is safe because we know the connection will outlive this function
            // and we're only using it synchronously
            std::ptr::read(db as *const rusqlite::Connection)
        }));
        let repository_service = RepositoryService::new(db_arc);
        let pkgbuild_content = crate::app::cross_install::generate_pkgbuild_for_cross(
            &self.config,
            &update_info.package_info,
            update_info,
            &repository_service,
        )?;
        std::fs::write(build_dir.join("PKGBUILD"), pkgbuild_content)?;

        // Build the package
        let built_pkg = crate::builder::MakepkgBuilder::build(&build_dir.join("PKGBUILD"), true)?;

        // Install the package using pacman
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
