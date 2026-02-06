//! Cross-distro package updater
//!
//! This module provides functionality for updating cross-distro packages
//! with version comparison and dependency resolution.

use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::{CrossPackageInfo, History, VersionCompare};
use crate::backends::cross::manager::{PackageInfo, RepoManager};

/// Cross-distro package updater
#[derive(Debug)]
pub struct CrossUpdater {
    config: Config,
    repo_manager: RepoManager,
}

impl CrossUpdater {
    /// Create a new cross-distro updater
    pub fn new(config: Config) -> Self {
        Self {
            repo_manager: RepoManager::new(config.clone()),
            config,
        }
    }

    /// Check for available updates for all installed packages
    pub async fn check_updates(&self, history: &History) -> Result<Vec<UpdateInfo>> {
        let installed_packages = history.list_cross_packages()?;
        let repos = self.config.list_repos()?;
        let mut updates = Vec::new();

        for pkg in &installed_packages {
            // Find the repository for this package
            let repo = repos.iter().find(|r| r.name == pkg.repo_name);
            if let Some(repo) = repo {
                match self.repo_manager.search_repo(repo, &pkg.name).await {
                    Ok(Some(latest)) => {
                        // Compare versions
                        let comparison = crate::core::history::compare_versions(&pkg.version, &latest.version);

                        if comparison == VersionCompare::Lesser {
                            updates.push(UpdateInfo {
                                name: pkg.name.clone(),
                                current_version: pkg.version.clone(),
                                latest_version: latest.version.clone(),
                                repo_name: pkg.repo_name.clone(),
                                repo_type: pkg.repo_type.clone(),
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
        let installed = history.get_cross_package(package_name)?;
        let installed = match installed {
            Some(pkg) => pkg,
            None => return Ok(None),
        };

        let repos = self.config.list_repos()?;
        let repo = repos.iter().find(|r| r.name == installed.repo_name);
        let repo = match repo {
            Some(r) => r,
            None => return Ok(None),
        };

        match self.repo_manager.search_repo(repo, package_name).await {
            Ok(Some(latest)) => {
                let comparison = crate::core::history::compare_versions(&installed.version, &latest.version);

                if comparison == VersionCompare::Lesser {
                    Ok(Some(UpdateInfo {
                        name: installed.name.clone(),
                        current_version: installed.version.clone(),
                        latest_version: latest.version.clone(),
                        repo_name: installed.repo_name.clone(),
                        repo_type: installed.repo_type.clone(),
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
        let installed = history.get_cross_package(package_name)?;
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
        match self.perform_update(&installed, &update_info).await {
            Ok(_) => {
                // Update database
                history.update_cross_package_version(package_name, &update_info.latest_version)?;

                Ok(UpdateResult {
                    name: package_name.to_string(),
                    success: true,
                    message: format!(
                        "Successfully updated '{}' from {} to {}",
                        package_name,
                        update_info.current_version,
                        update_info.latest_version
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
        _installed: &CrossPackageInfo,
        update_info: &UpdateInfo,
    ) -> Result<()> {
        // Download the package
        let download_path = self.config.cache_dir.join(&update_info.package_info.filename);
        let mut downloader = crate::infra::download::Downloader::new();
        downloader
            .download(&update_info.package_info.url, &download_path)
            .await?;

        // Generate PKGBUILD for the foreign package
        let build_dir = self
            .config
            .build_root
            .join(format!("ii-cross-{}", update_info.name));
        std::fs::create_dir_all(&build_dir)?;

        let pkgbuild_content = self.generate_pkgbuild_for_cross(&update_info.package_info)?;
        std::fs::write(build_dir.join("PKGBUILD"), pkgbuild_content)?;

        // Build the package
        let built_pkg = crate::builder::MakepkgBuilder::build(&build_dir.join("PKGBUILD"), true)?;

        // Install the package using pacman
        use std::process::Command;
        let status = Command::new("sudo")
            .args(["pacman", "-U", "--noconfirm", built_pkg.to_str().unwrap()])
            .status()
            .map_err(|e| IiError::IoError(e))?;

        if !status.success() {
            return Err(IiError::PackageOperationFailed(format!(
                "Failed to install package: exit code {:?}",
                status.code()
            )));
        }

        Ok(())
    }

    /// Generate PKGBUILD content for a cross-distro package
    fn generate_pkgbuild_for_cross(&self, pkg_info: &PackageInfo) -> Result<String> {
        use crate::config::RepoType;

        // Find the repository for this package
        let repos = self.config.list_repos()?;
        let repo = repos
            .iter()
            .find(|r| r.name == pkg_info.repo_name)
            .ok_or_else(|| IiError::RepoNotFound(pkg_info.repo_name.clone()))?;

        let pkgname = format!("ii-cross-{}", pkg_info.name);
        let pkgver = pkg_info.version.replace('-', "_");
        let source_url = &pkg_info.url;

        let (depends, makedepends, package_func) = match &repo.repo_type {
            RepoType::Deb { .. } => (
                "('dpkg')".to_string(),
                "()".to_string(),
                self.generate_deb_package_func(pkg_info),
            ),
            RepoType::Rpm { .. } => (
                "('rpmextract')".to_string(),
                "()".to_string(),
                self.generate_rpm_package_func(pkg_info),
            ),
            RepoType::Tarball { install_path, .. } => (
                "()".to_string(),
                "()".to_string(),
                self.generate_tarball_package_func(pkg_info, &install_path),
            ),
        };

        let content = format!(
            r#"# Maintainer: ii-cross-generator
pkgname={}
pkgver={}
pkgrel=1
pkgdesc="Cross-distro package: {}"
arch=('x86_64')
url="{}"
license=('unknown')
depends={}
makedepends={}
source=("{}")
sha256sums=('SKIP')

package() {{
{}
}}
"#,
            pkgname, pkgver, pkg_info.name, repo.url, depends, makedepends, source_url, package_func
        );

        Ok(content)
    }

    /// Generate package() function for DEB packages
    fn generate_deb_package_func(&self, pkg_info: &PackageInfo) -> String {
        format!(
            r#"    cd "$srcdir"
    ar x {}
    tar -xf data.tar.* -C "$pkgdir/"
"#,
            pkg_info.filename
        )
    }

    /// Generate package() function for RPM packages
    fn generate_rpm_package_func(&self, pkg_info: &PackageInfo) -> String {
        format!(
            r#"    cd "$srcdir"
    rpmextract.sh {}
    cp -r * "$pkgdir/"
"#,
            pkg_info.filename
        )
    }

    /// Generate package() function for Tarball packages
    fn generate_tarball_package_func(&self, pkg_info: &PackageInfo, install_path: &str) -> String {
        format!(
            r#"    cd "$srcdir"
    mkdir -p "$pkgdir{1}"
    tar -xf {0} -C "$pkgdir{1}" --strip-components=1
"#,
            pkg_info.filename, install_path
        )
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
pub fn cross_updater_check_updates_sync(updater: &CrossUpdater, history: &History) -> Result<Vec<UpdateInfo>> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| crate::core::errors::IiError::Unknown("No tokio runtime available".to_string()))?
        .block_on(async {
            updater.check_updates(history).await
        })
}

/// Synchronous wrapper for CrossUpdater::check_update_for_package
pub fn cross_updater_check_update_for_package_sync(
    updater: &CrossUpdater,
    history: &History,
    package_name: &str,
) -> Result<Option<UpdateInfo>> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| crate::core::errors::IiError::Unknown("No tokio runtime available".to_string()))?
        .block_on(async {
            updater.check_update_for_package(history, package_name).await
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
        .ok_or_else(|| crate::core::errors::IiError::Unknown("No tokio runtime available".to_string()))?
        .block_on(async {
            updater.update_package(history, package_name).await
        })
}

/// Synchronous wrapper for CrossUpdater::update_all
pub fn cross_updater_update_all_sync(
    updater: &CrossUpdater,
    history: &mut History,
) -> Result<Vec<UpdateResult>> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| crate::core::errors::IiError::Unknown("No tokio runtime available".to_string()))?
        .block_on(async {
            updater.update_all(history).await
        })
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
