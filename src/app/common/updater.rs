//! Cross-distro package updater
//!
//! This module provides functionality for updating cross-distro packages
//! with version comparison and dependency resolution.

use crate::backends::cross::manager::RepoManager;
use crate::config::Config;
use crate::core::dal::repository::RepositoryManager;
use crate::core::errors::{IiError, Result};
use crate::core::history::{History, VersionCompare};
use crate::core::models::package_info::PackageInfo;
use std::sync::Arc;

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
            crate::cli::output::info(format!("Checking {}/{}: {}", index + 1, total, pkg.name));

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
                // Update database (scoped to the slot the caller has in scope
                // via `history.get_package` above).
                history.update_package_version(
                    package_name,
                    &installed.slot,
                    &update_info.latest_version,
                )?;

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

    /// Update a tarball package using direct extraction (safe atomic update)
    async fn perform_tarball_update(&self, update_info: &UpdateInfo) -> Result<()> {
        use crate::app::git::install as git_install;
        // ============================================================
        // STEP 1: Download the tarball to cache
        // ============================================================
        let downloads_dir =
            crate::core::cache::CacheManager::new(self.config.cache_runtime_config())
                .map(|manager| manager.downloads_path())
                .unwrap_or_else(|_| self.config.cache_dir.clone());

        crate::infra::verification::validate_asset_name(&update_info.package_info.filename)?;
        let checksum = self.config.verification.expected(
            &update_info.package_info.url,
            update_info.package_info.sha256.clone(),
        )?;
        let download_path = downloads_dir.join(&update_info.package_info.filename);

        if !download_path.exists() {
            std::fs::create_dir_all(&downloads_dir)?;
            crate::cli::output::info("Downloading source...");
            let mut downloader = crate::infra::download::Downloader::new()
                .with_rate_limiter(self.config.rate_limiter.clone());
            crate::infra::verification::download(
                &mut downloader,
                &update_info.package_info.url,
                &download_path,
                checksum.as_deref(),
            )
            .await?;
        }

        crate::infra::verification::verify_file(&download_path, checksum.as_deref())?;
        crate::infra::verification::verify_download(
            &self.config,
            &update_info.package_info.url,
            &download_path,
            false,
        )
        .await?;

        // ============================================================
        // STEP 2: Extract to TEMPORARY location
        // DON'T touch existing files yet!
        // ============================================================
        crate::cli::output::info("Extracting package to temporary location...");

        let is_root = crate::security::Security::is_root();
        let install_root = if is_root {
            std::path::PathBuf::from("/opt/ii/apps")
        } else {
            dirs::data_local_dir()
                .unwrap_or_else(|| std::path::PathBuf::from("~/.local/share"))
                .join("ii/apps")
        };

        let install_dir = install_root.join(&update_info.name);

        // Create a temp directory for extraction
        // Use a sibling temp directory to ensure same filesystem for atomic rename
        let temp_extract_dir = install_dir.with_extension("tmp");
        if temp_extract_dir.exists() {
            std::fs::remove_dir_all(&temp_extract_dir)?;
        }
        std::fs::create_dir_all(&temp_extract_dir)?;

        // Extract to temp directory
        let extract_result = crate::infra::safe_extract::extract_verified(
            &download_path,
            &temp_extract_dir,
            &crate::infra::safe_extract::ExtractPolicy::default(),
            checksum.as_deref(),
            |_| {},
        );

        // If extraction failed, clean up temp and return error
        if let Err(ref extract_err) = extract_result {
            eprintln!("error: Extraction failed: {}", extract_err);
            let _ = std::fs::remove_dir_all(&temp_extract_dir);
            return extract_result;
        }

        // ============================================================
        // STEP 3: Extraction succeeded! Now rename old version to backup
        // This is our backup - use mv (fast!)
        // ============================================================
        crate::cli::output::info("Backing up current version...");

        let backup_dir = if install_dir.exists() {
            let backup = install_dir.with_extension("old");
            if backup.exists() {
                std::fs::remove_dir_all(&backup)?;
            }
            std::fs::rename(&install_dir, &backup)?;
            Some(backup)
        } else {
            None
        };

        // ============================================================
        // STEP 4: Move extracted files to final location (atomic)
        // ============================================================
        crate::cli::output::info("Installing new version...");

        let install_result = || -> Result<()> {
            // Move temp extract to final location
            std::fs::rename(&temp_extract_dir, &install_dir)
                .map_err(crate::core::errors::IiError::IoError)?;

            // Detect and prompt to fix chrome-sandbox if present
            use crate::app::common::sandbox_fix;
            let _ = sandbox_fix::detect_and_prompt_sandbox_fix(
                &install_dir,
                crate::cli::prompts::PromptBehavior::default(),
            );

            // Find executable
            let executable = git_install::find_executable(&install_dir, &update_info.name, None)
                .ok_or_else(|| {
                    // Restore backup if executable not found
                    if let Some(ref backup) = backup_dir {
                        let _ = std::fs::remove_dir_all(&install_dir);
                        let _ = std::fs::rename(backup, &install_dir);
                    }
                    crate::core::errors::IiError::PackageOperationFailed(
                        "No executable found".to_string(),
                    )
                })?;

            // Create launcher symlink
            let bin_dir = if is_root {
                std::path::PathBuf::from("/usr/local/bin")
            } else {
                dirs::executable_dir().unwrap_or_else(|| std::path::PathBuf::from("~/.local/bin"))
            };
            std::fs::create_dir_all(&bin_dir)?;

            let launcher_path = bin_dir.join(&update_info.name);
            git_install::create_symlink(&executable, &launcher_path)?;

            // Create desktop entry: only if one already existed (user opted in
            // during install) or ask the user interactively.  Never create one
            // silently for the first time during an update.
            let desktop_dir = if is_root {
                std::path::PathBuf::from("/usr/share/applications")
            } else {
                dirs::data_dir()
                    .unwrap_or_else(|| std::path::PathBuf::from("~/.local/share"))
                    .join("applications")
            };
            std::fs::create_dir_all(&desktop_dir)?;

            let desktop_path = desktop_dir.join(format!("{}.desktop", update_info.name));

            if desktop_path.exists() {
                // Desktop entry already existed: refresh it in-place (user opted in)
                let _ = git_install::write_desktop_entry(
                    &update_info.name,
                    &desktop_path,
                    &launcher_path,
                    None,
                );
            } else {
                // No previous desktop entry: ask the user
                let should_create = crate::app::cross::helpers::prompt_for_desktop_creation(
                    &update_info.name,
                    true,
                )?;
                if should_create {
                    let _ = git_install::write_desktop_entry(
                        &update_info.name,
                        &desktop_path,
                        &launcher_path,
                        None,
                    );
                }
            }

            Ok(())
        }();

        // ============================================================
        // STEP 5: Handle result
        // ============================================================
        match install_result {
            Ok(_) => {
                // Success! Clean up backup
                if let Some(backup) = backup_dir {
                    crate::cli::output::info("Cleaning up backup...");
                    let _ = std::fs::remove_dir_all(&backup);
                }

                // Clean up temp dir if it still exists
                if temp_extract_dir.exists() {
                    let _ = std::fs::remove_dir_all(&temp_extract_dir);
                }

                crate::cli::output::success(format!("Successfully updated {}", update_info.name));
                Ok(())
            }
            Err(e) => {
                // Installation failed - restore backup
                eprintln!("error: Installation failed: {}", e);
                crate::cli::output::info("Restoring previous version...");

                if let Some(backup) = backup_dir {
                    // Delete failed installation
                    if install_dir.exists() {
                        let _ = std::fs::remove_dir_all(&install_dir);
                    }

                    // Move backup back
                    if let Err(restore_err) = std::fs::rename(&backup, &install_dir) {
                        eprintln!("error: Failed to restore backup: {}", restore_err);
                        return Err(e);
                    }

                    crate::cli::output::success("Backup restored successfully");
                }

                // Clean up temp dir
                if temp_extract_dir.exists() {
                    let _ = std::fs::remove_dir_all(&temp_extract_dir);
                }

                Err(e)
            }
        }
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

        // Download the package (basename only: metadata href may be "Packages/foo.rpm")
        let artifact_name = std::path::Path::new(&update_info.package_info.filename)
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(update_info.package_info.filename.as_str());
        crate::infra::verification::validate_asset_name(artifact_name)?;
        let checksum = self.config.verification.expected(
            &update_info.package_info.url,
            update_info.package_info.sha256.clone(),
        )?;
        let download_path = downloads_dir.join(artifact_name);

        // Check if we need to download (either doesn't exist or is corrupt)
        let need_download = if download_path.exists() {
            if let Some(expected_sha256) = &checksum {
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
            } else if let Ok(metadata) = std::fs::metadata(&download_path) {
                metadata.len() == 0
            } else {
                true
            }
        } else {
            true
        };

        if need_download {
            std::fs::create_dir_all(&downloads_dir)?;
            crate::cli::output::info(format!(
                "Downloading source ({} MiB)...",
                download_path
                    .metadata()
                    .map(|m| m.len() / 1_048_576)
                    .unwrap_or(0)
                    .max(1)
            ));
            let mut downloader = crate::infra::download::Downloader::new()
                .with_rate_limiter(self.config.rate_limiter.clone());
            crate::infra::verification::download(
                &mut downloader,
                &update_info.package_info.url,
                &download_path,
                checksum.as_deref(),
            )
            .await?;

            if let Some(expected_sha256) = &checksum {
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
                    checksum.clone(),
                )?;
            }
        }

        // Generate PKGBUILD for the foreign package
        let build_dir = self
            .config
            .build_root
            .join(format!("ii-cross-{}", update_info.name));
        std::fs::create_dir_all(&build_dir)?;

        // Copy the downloaded package next to PKGBUILD (makepkg source=file://...)
        let src_file = build_dir.join(artifact_name);
        if src_file.exists() {
            std::fs::remove_file(&src_file)?;
        }
        crate::infra::verification::verify_file(&download_path, checksum.as_deref())?;
        std::fs::copy(&download_path, &src_file)?;

        // PKGBUILD source=file:// uses basename under build_dir
        let mut pkg_for_build = update_info.package_info.clone();
        pkg_for_build.filename = artifact_name.to_string();
        let pkgbuild_content =
            crate::app::cross::generate_pkgbuild_for_cross(&pkg_for_build, &build_dir)?;

        let pkgbuild_path = build_dir.join("PKGBUILD");
        std::fs::write(&pkgbuild_path, pkgbuild_content)?;

        // Build the package (unsandboxed - bwrap may not be available)
        crate::cli::output::info("Building package...");
        let built_pkg =
            crate::builder::MakepkgBuilder::build_unsandboxed(&build_dir.join("PKGBUILD"), true)?;

        // Install the package using pacman
        crate::cli::output::info("Installing package...");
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
        // Look up the installed row so we can scope the version write to
        // a specific slot instead of polluting every slot of this name.
        let installed = history.get_package(package_name)?;
        let installed_slot = installed
            .as_ref()
            .map(|p| p.slot.clone())
            .unwrap_or_else(|| "default".to_string());
        let update_info = UpdateInfo {
            name: package_name.to_string(),
            current_version: installed
                .map(|p| p.version)
                .unwrap_or_else(|| "unknown".to_string()),
            latest_version: pkg_info.version.clone(),
            repo_name: pkg_info.repo_name.clone(),
            repo_type: "tarball".to_string(),
            package_info: pkg_info.clone(),
        };

        match self.perform_update(&update_info).await {
            Ok(_) => {
                history.update_package_version(
                    package_name,
                    &installed_slot,
                    &update_info.latest_version,
                )?;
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

    #[test]
    fn test_temp_extract_dir_same_parent_as_install_dir() {
        // Test that temp_extract_dir is created as a sibling of install_dir
        // This ensures they're on the same filesystem for atomic rename
        let install_root = std::path::PathBuf::from("/opt/ii/apps");
        let package_name = "vscode";

        let install_dir = install_root.join(package_name);
        let temp_extract_dir = install_dir.with_extension("tmp");

        // Verify they have the same parent directory
        assert_eq!(
            install_dir.parent(),
            temp_extract_dir.parent(),
            "temp_extract_dir and install_dir must be in the same parent directory"
        );

        // Verify the temp directory has the correct extension
        assert_eq!(
            temp_extract_dir.extension().unwrap_or_default(),
            "tmp",
            "temp_extract_dir should have .tmp extension"
        );

        // Verify the install_dir has the correct name
        assert_eq!(
            install_dir.file_name().unwrap_or_default(),
            package_name,
            "install_dir should be named after the package"
        );
    }

    #[test]
    fn test_temp_extract_dir_path_construction() {
        // Test path construction for various install_root scenarios
        let test_cases = vec![
            ("/opt/ii/apps", "vscode", "/opt/ii/apps/vscode.tmp"),
            (
                "/home/user/.local/share/ii/apps",
                "node",
                "/home/user/.local/share/ii/apps/node.tmp",
            ),
            ("/usr/local", "myapp", "/usr/local/myapp.tmp"),
        ];

        for (install_root, package_name, expected_temp) in test_cases {
            let install_root = std::path::PathBuf::from(install_root);
            let install_dir = install_root.join(package_name);
            let temp_extract_dir = install_dir.with_extension("tmp");

            assert_eq!(
                temp_extract_dir.to_str().unwrap(),
                expected_temp,
                "temp_extract_dir path should be correct for install_root: {}",
                install_root.display()
            );
        }
    }
}
