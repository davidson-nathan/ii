use crate::config::{Config, RepoConfig, RepoType};
use crate::core::dal::Repository;
use crate::core::errors::{IiError, Result};
use crate::core::repository_service::RepositoryService;
use std::sync::{Arc, Mutex};

use super::deb::DebParser;
use super::rpm::RpmParser;
use super::tarball::TarballHandler;
use super::SkippedPackage;
use crate::core::history::VersionCompare;

/// Package information structure
#[derive(Debug, Clone)]
pub struct PackageInfo {
    pub name: String,
    pub version: String,
    pub filename: String,
    pub sha256: Option<String>,
    pub url: String,
    pub repo_name: String,
    pub dependencies: Vec<String>,
    // Installation paths (populated after installation)
    pub install_dir: Option<String>,
    pub launcher_path: Option<String>,
    pub desktop_entry_path: Option<String>,
}

/// Repository manager for handling package operations
#[derive(Debug, Clone)]
pub struct RepoManager {
    repo_service: RepositoryService,
}

impl RepoManager {
    /// Create a new repository manager
    pub fn new(config: Arc<Config>) -> Self {
        let db_conn = rusqlite::Connection::open(&config.db_path)
            .expect("Failed to open database connection");
        let repo_service = RepositoryService::new(Arc::new(Mutex::new(db_conn)));
        Self { repo_service }
    }

    /// Add a new repository
    pub fn add(&self, repo: RepoConfig) -> Result<()> {
        // Check if repo already exists
        if self.repo_service.exists(&repo.name)? {
            return Err(IiError::RepoAlreadyExists(repo.name));
        }

        // Convert RepoConfig to database repository
        let repo_type_str = match &repo.repo_type {
            RepoType::Deb { .. } => "deb",
            RepoType::Rpm { .. } => "rpm",
            RepoType::Tarball { .. } => "tarball",
            RepoType::Zst { .. } => "zst",
        };

        self.repo_service
            .upsert(&repo.name, &repo.url, repo_type_str, 100, None)?;

        tracing::info!("Added repository: {}", repo.name);

        Ok(())
    }

    /// List all configured repositories
    pub fn list(&self) -> Result<Vec<RepoConfig>> {
        let repos = self.repo_service.list()?;
        self.repo_service.to_repo_configs(&repos)
    }

    /// Get a specific repository by name
    pub fn get(&self, name: &str) -> Result<RepoConfig> {
        let repo = self
            .repo_service
            .get_by_name(name)?
            .ok_or_else(|| IiError::RepoNotFound(name.to_string()))?;
        self.repo_service.to_repo_config(&repo)
    }

    /// Get a specific repository by ID
    pub fn get_by_id(&self, id: i64) -> Result<Option<Repository>> {
        self.repo_service.get_by_id(id)
    }

    /// Remove a repository
    pub fn remove(&self, name: &str) -> Result<()> {
        self.repo_service.remove(name)?;
        tracing::info!("Removed repository: {}", name);

        Ok(())
    }

    /// Find a package in all configured repositories
    pub async fn find_package(&self, package: &str) -> Result<(Repository, PackageInfo)> {
        let repos = self.repo_service.list_enabled()?;
        let mut errors: Vec<(String, IiError)> = Vec::new();

        for repo in repos {
            if !repo.enabled {
                continue;
            }

            match self.search_repo(&repo, package).await {
                Ok(Some(pkg_info)) => return Ok((repo, pkg_info)),
                Err(e) => {
                    tracing::warn!("Error searching repo {}: {}", repo.name, e);
                    errors.push((repo.name.clone(), e));
                    continue;
                }
                Ok(None) => continue,
            }
        }

        let error_msg = if errors.is_empty() {
            format!("Package '{}' not found in any enabled repository", package)
        } else {
            let error_details: Vec<String> = errors
                .iter()
                .map(|(repo, err)| format!("{}: {}", repo, err))
                .collect();
            format!(
                "Package '{}' not found. Errors encountered during search:\n{}",
                package,
                error_details.join("\n")
            )
        };

        Err(IiError::PackageNotFoundInRepo(
            package.to_string(),
            error_msg,
        ))
    }

    /// Search a specific repository for a package
    pub async fn search_repo(
        &self,
        repo: &Repository,
        package: &str,
    ) -> Result<Option<PackageInfo>> {
        // Convert Repository to RepoConfig for the parsers
        let repo_config = self.repo_service.to_repo_config(repo)?;

        match &repo_config.repo_type {
            RepoType::Deb { .. } => {
                let parser = DebParser;
                match parser.find_package(&repo_config, &repo.name, package).await {
                    Ok(Some(mut pkg)) => {
                        pkg.repo_name = repo.name.clone();
                        Ok(Some(pkg))
                    }
                    Ok(None) => Ok(None),
                    Err(e) => Err(e),
                }
            }
            RepoType::Rpm { .. } => {
                let parser = RpmParser;
                match parser.find_package(&repo_config, &repo.name, package).await {
                    Ok(Some(mut pkg)) => {
                        pkg.repo_name = repo.name.clone();
                        Ok(Some(pkg))
                    }
                    Ok(None) => Ok(None),
                    Err(e) => Err(e),
                }
            }
            RepoType::Tarball { .. } => {
                let handler = TarballHandler;
                match handler
                    .find_package(&repo_config, &repo.name, package)
                    .await
                {
                    Ok(Some(mut pkg)) => {
                        pkg.repo_name = repo.name.clone();
                        Ok(Some(pkg))
                    }
                    Ok(None) => Ok(None),
                    Err(e) => Err(e),
                }
            }
            RepoType::Zst { .. } => {
                let handler = TarballHandler;
                match handler
                    .find_package(&repo_config, &repo.name, package)
                    .await
                {
                    Ok(Some(mut pkg)) => {
                        pkg.repo_name = repo.name.clone();
                        Ok(Some(pkg))
                    }
                    Ok(None) => Ok(None),
                    Err(e) => Err(e),
                }
            }
        }
    }

    /// List all packages in a repository
    pub async fn list_packages(&self, repo: &Repository) -> Result<Vec<PackageInfo>> {
        let repo_config = self.repo_service.to_repo_config(repo)?;
        let (mut packages, skipped): (Vec<PackageInfo>, Vec<SkippedPackage>) =
            match &repo_config.repo_type {
                RepoType::Deb { .. } => {
                    let parser = DebParser;
                    parser.list_packages(&repo_config, &repo.name).await?
                }
                RepoType::Rpm { .. } => {
                    let parser = RpmParser;
                    parser.list_packages(&repo_config, &repo.name).await?
                }
                RepoType::Tarball { .. } => {
                    let handler = TarballHandler;
                    // Tarball handler doesn't return skipped packages yet
                    let mut packages = handler.list_packages(&repo_config, &repo.name).await?;
                    // Set repo_name for all packages
                    for pkg in &mut packages {
                        pkg.repo_name = repo.name.clone();
                    }
                    (packages, Vec::new())
                }
                RepoType::Zst { .. } => {
                    let handler = TarballHandler;
                    // Tarball handler doesn't return skipped packages yet
                    let mut packages = handler.list_packages(&repo_config, &repo.name).await?;
                    // Set repo_name for all packages
                    for pkg in &mut packages {
                        pkg.repo_name = repo.name.clone();
                    }
                    (packages, Vec::new())
                }
            };

        // Set repo_name for all packages
        for pkg in &mut packages {
            pkg.repo_name = repo.name.clone();
        }

        // Report skipped packages to the user
        if !skipped.is_empty() {
            self.report_skipped_packages(&skipped);
        }

        Ok(packages)
    }

    /// Report skipped packages to the user
    fn report_skipped_packages(&self, skipped: &[SkippedPackage]) {
        let count = skipped.len();
        if count == 1 {
            let pkg = &skipped[0];
            tracing::warn!(
                "Warning: Skipped 1 suspicious package: {} ({})",
                pkg.name,
                pkg.reason
            );
            if let Some(details) = &pkg.details {
                tracing::warn!("  Details: {}", details);
            }
        } else {
            let details: Vec<String> = skipped
                .iter()
                .map(|pkg| {
                    if let Some(detail) = &pkg.details {
                        format!("{} ({})", pkg.name, detail)
                    } else {
                        format!("{} ({})", pkg.name, pkg.reason)
                    }
                })
                .collect();
            tracing::warn!(
                "Warning: Skipped {} suspicious packages: {}",
                count,
                details.join(", ")
            );
        }
        tracing::warn!("This could indicate a malicious repository.");
    }

    /// Get enabled repositories
    pub fn list_repos(&self) -> Result<Vec<Repository>> {
        self.repo_service.list_enabled()
    }

    /// Enable a repository
    pub fn enable(&self, name: &str) -> Result<()> {
        self.repo_service.enable(name)?;
        tracing::info!("Enabled repository: {}", name);
        Ok(())
    }

    /// Disable a repository
    pub fn disable(&self, name: &str) -> Result<()> {
        self.repo_service.disable(name)?;
        tracing::info!("Disabled repository: {}", name);
        Ok(())
    }

    /// Refresh repository metadata (download Packages.gz for DEB, repodata for RPM, check tarball latest)
    pub async fn refresh_repo(&self, repo: &Repository) -> Result<()> {
        let repo_config = self.repo_service.to_repo_config(repo)?;
        match &repo_config.repo_type {
            RepoType::Deb { .. } => {
                let parser = DebParser;
                // Fetch metadata to cache
                parser.fetch_metadata(&repo_config).await?;
                self.repo_service
                    .update_refresh_status(&repo.name, Some("success"))?;
                Ok(())
            }
            RepoType::Rpm { .. } => {
                let parser = RpmParser;
                // Fetch metadata to cache
                parser.fetch_metadata(&repo_config).await?;
                self.repo_service
                    .update_refresh_status(&repo.name, Some("success"))?;
                Ok(())
            }
            RepoType::Tarball { .. } => {
                let handler = TarballHandler;
                // For tarballs, just verify the latest version is accessible
                // This uses HEAD requests only, no full download
                handler.check_latest_version(&repo_config).await?;
                self.repo_service
                    .update_refresh_status(&repo.name, Some("success"))?;
                Ok(())
            }
            RepoType::Zst { .. } => {
                let handler = TarballHandler;
                // For zst, just verify the latest version is accessible
                // This uses HEAD requests only, no full download
                handler.check_latest_version(&repo_config).await?;
                self.repo_service
                    .update_refresh_status(&repo.name, Some("success"))?;
                Ok(())
            }
        }
    }

    /// Compare two version strings
    ///
    /// This is a convenience method that delegates to the history module's
    /// compare_versions function, which handles different package formats:
    /// - RPM versions (with tilde and caret separators)
    /// - DEB versions (with epoch and debian revision)
    /// - SemVer (major.minor.patch[-prerelease][+build])
    /// - Plain version strings
    pub fn compare_versions(&self, current: &str, latest: &str) -> VersionCompare {
        crate::core::history::compare_versions(current, latest)
    }
}

/// Synchronous wrapper for RepoManager::find_package
pub fn repo_manager_find_package_sync(
    manager: &RepoManager,
    package: &str,
) -> Result<(Repository, PackageInfo)> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| {
            crate::core::errors::IiError::Unknown("No tokio runtime available".to_string())
        })?
        .block_on(async { manager.find_package(package).await })
}

/// Synchronous wrapper for RepoManager::search_repo
pub fn repo_manager_search_repo_sync(
    manager: &RepoManager,
    repo: &Repository,
    package: &str,
) -> Result<Option<PackageInfo>> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| {
            crate::core::errors::IiError::Unknown("No tokio runtime available".to_string())
        })?
        .block_on(async { manager.search_repo(repo, package).await })
}

/// Synchronous wrapper for RepoManager::list_packages
pub fn repo_manager_list_packages_sync(
    manager: &RepoManager,
    repo: &Repository,
) -> Result<Vec<PackageInfo>> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| {
            crate::core::errors::IiError::Unknown("No tokio runtime available".to_string())
        })?
        .block_on(async { manager.list_packages(repo).await })
}

/// Synchronous wrapper for RepoManager::refresh_repo
pub fn repo_manager_refresh_repo_sync(manager: &RepoManager, repo: &Repository) -> Result<()> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| {
            crate::core::errors::IiError::Unknown("No tokio runtime available".to_string())
        })?
        .block_on(async { manager.refresh_repo(repo).await })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, RepoConfig, RepoType};
    use tempfile::TempDir;

    fn create_test_config(temp_dir: &TempDir) -> Config {
        let mut config = Config::new().unwrap();
        config.db_path = temp_dir.path().join("test.db");
        config
    }

    fn init_test_db(db_path: &std::path::Path) {
        let conn = rusqlite::Connection::open(db_path).unwrap();
        crate::core::schema::SchemaManager::initialize(&conn).unwrap();
    }

    #[test]
    fn test_package_info_creation() {
        let pkg = PackageInfo {
            name: "test-package".to_string(),
            version: "1.0.0".to_string(),
            filename: "test-package_1.0.0_amd64.deb".to_string(),
            sha256: Some("abc123".to_string()),
            url: "https://example.com/test-package.deb".to_string(),
            repo_name: "test-repo".to_string(),
            dependencies: vec!["dep1".to_string(), "dep2".to_string()],
            install_dir: Some("/opt/test".to_string()),
            launcher_path: Some("/usr/bin/test".to_string()),
            desktop_entry_path: Some("/usr/share/applications/test.desktop".to_string()),
        };

        assert_eq!(pkg.name, "test-package");
        assert_eq!(pkg.version, "1.0.0");
        assert_eq!(pkg.dependencies.len(), 2);
    }

    #[test]
    fn test_package_info_debug() {
        let pkg = PackageInfo {
            name: "test".to_string(),
            version: "1.0".to_string(),
            filename: "test.deb".to_string(),
            sha256: None,
            url: "https://example.com/test.deb".to_string(),
            repo_name: "repo".to_string(),
            dependencies: vec![],
            install_dir: None,
            launcher_path: None,
            desktop_entry_path: None,
        };

        let debug_str = format!("{:?}", pkg);
        assert!(debug_str.contains("test"));
    }

    #[test]
    fn test_package_info_clone() {
        let pkg = PackageInfo {
            name: "test".to_string(),
            version: "1.0".to_string(),
            filename: "test.deb".to_string(),
            sha256: Some("hash".to_string()),
            url: "https://example.com/test.deb".to_string(),
            repo_name: "repo".to_string(),
            dependencies: vec!["dep1".to_string()],
            install_dir: Some("/opt".to_string()),
            launcher_path: None,
            desktop_entry_path: None,
        };

        let cloned = pkg.clone();
        assert_eq!(cloned.name, pkg.name);
        assert_eq!(cloned.version, pkg.version);
    }

    #[test]
    fn test_repo_manager_new_with_temp_db() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);

        // Initialize the database schema
        init_test_db(&config.db_path);

        // This should not panic - it creates a manager with temp DB
        let manager = RepoManager::new(std::sync::Arc::new(config));

        // Manager should be created successfully
        assert!(std::mem::size_of_val(&manager) > 0);
    }

    #[test]
    fn test_repo_manager_list_empty() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);
        init_test_db(&config.db_path);

        let manager = RepoManager::new(std::sync::Arc::new(config));

        // List should return empty vector (no repos added yet)
        let result = manager.list();
        assert!(result.is_ok());
        assert!(result.unwrap().is_empty());
    }

    #[test]
    fn test_repo_manager_add_deb_repo() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);
        init_test_db(&config.db_path);

        let manager = RepoManager::new(std::sync::Arc::new(config));

        let repo = RepoConfig {
            name: "test-deb".to_string(),
            url: "https://example.com/debian".to_string(),
            repo_type: RepoType::Deb {
                dist: "jammy".to_string(),
                component: "main".to_string(),
                key_url: None,
            },
            enabled: true,
        };

        let result = manager.add(repo);
        assert!(result.is_ok());

        // Should now have one repo
        let repos = manager.list().unwrap();
        assert_eq!(repos.len(), 1);
        assert_eq!(repos[0].name, "test-deb");
    }

    #[test]
    fn test_repo_manager_add_rpm_repo() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);
        init_test_db(&config.db_path);

        let manager = RepoManager::new(std::sync::Arc::new(config));

        let repo = RepoConfig {
            name: "test-rpm".to_string(),
            url: "https://example.com/rpm".to_string(),
            repo_type: RepoType::Rpm { key_url: None },
            enabled: true,
        };

        let result = manager.add(repo);
        assert!(result.is_ok());
    }

    #[test]
    fn test_repo_manager_add_duplicate_fails() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);
        init_test_db(&config.db_path);

        let manager = RepoManager::new(std::sync::Arc::new(config));

        let repo = RepoConfig {
            name: "duplicate-test".to_string(),
            url: "https://example.com/repo".to_string(),
            repo_type: RepoType::Deb {
                dist: "jammy".to_string(),
                component: "main".to_string(),
                key_url: None,
            },
            enabled: true,
        };

        // First add should succeed
        assert!(manager.add(repo.clone()).is_ok());

        // Second add should fail with RepoAlreadyExists
        let result = manager.add(repo);
        assert!(result.is_err());
    }

    #[test]
    fn test_repo_manager_get_existing() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);
        init_test_db(&config.db_path);

        let manager = RepoManager::new(std::sync::Arc::new(config));

        let repo = RepoConfig {
            name: "get-test".to_string(),
            url: "https://example.com/repo".to_string(),
            repo_type: RepoType::Tarball {
                archive_type: "tar.gz".to_string(),
                install_path: "/opt".to_string(),
            },
            enabled: true,
        };

        manager.add(repo).unwrap();

        let result = manager.get("get-test");
        assert!(result.is_ok());
        assert_eq!(result.unwrap().name, "get-test");
    }

    #[test]
    fn test_repo_manager_get_nonexistent() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);
        init_test_db(&config.db_path);

        let manager = RepoManager::new(std::sync::Arc::new(config));

        let result = manager.get("nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn test_repo_manager_remove() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);
        init_test_db(&config.db_path);

        let manager = RepoManager::new(std::sync::Arc::new(config));

        let repo = RepoConfig {
            name: "remove-test".to_string(),
            url: "https://example.com/repo".to_string(),
            repo_type: RepoType::Deb {
                dist: "jammy".to_string(),
                component: "main".to_string(),
                key_url: None,
            },
            enabled: true,
        };

        manager.add(repo).unwrap();
        assert_eq!(manager.list().unwrap().len(), 1);

        manager.remove("remove-test").unwrap();
        assert_eq!(manager.list().unwrap().len(), 0);
    }
}
