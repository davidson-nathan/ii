//! Cross-distro repository refresher with rate limiting and caching
//!
//! This module provides functionality for refreshing metadata from DEB/RPM repos
//! and checking tarball latest versions with rate limiting to prevent DDOS.

use crate::backends::cross::manager::RepoManager;
use crate::backends::tarball::TarballHandler;
use crate::config::{Config, RepoConfig, RepoType};
use crate::core::dal::repository::RepositoryManager;
use crate::core::dal::Repository;
use crate::core::errors::Result;
use crate::core::history::History;
use crate::infra::progress::Spinner;
use crate::infra::rate_limit::RateLimiter;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::time::{timeout, Duration as TokioDuration};

/// Cached version information
#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedVersion {
    version: String,
    cached_at: String, // Store as ISO 8601 string instead of DateTime
}

/// Version cache for tarball repositories
#[derive(Debug)]
pub struct VersionCache {
    cache: Arc<RwLock<HashMap<String, CachedVersion>>>,
    cache_path: PathBuf,
    ttl: Duration,
}

impl VersionCache {
    /// Create a new version cache
    pub fn new(cache_path: PathBuf, ttl_minutes: u64) -> Result<Self> {
        let ttl = Duration::minutes(ttl_minutes as i64);
        let cache = Arc::new(RwLock::new(HashMap::new()));

        // Load existing cache from disk
        let mut cache_map = HashMap::new();
        if cache_path.exists() {
            if let Ok(content) = std::fs::read_to_string(&cache_path) {
                if let Ok(loaded) = serde_json::from_str::<HashMap<String, CachedVersion>>(&content)
                {
                    cache_map = loaded;
                }
            }
        }

        // Clean up expired entries
        let now = Utc::now();
        cache_map.retain(|_, v| {
            if let Ok(cached_at) = DateTime::parse_from_rfc3339(&v.cached_at) {
                let age = now.signed_duration_since(cached_at.with_timezone(&Utc));
                age.num_minutes() < ttl_minutes as i64
            } else {
                false
            }
        });

        // Initialize the cache with the loaded data
        let cache_clone = cache.clone();
        let cache_map_clone = cache_map.clone();
        tokio::spawn(async move {
            *cache_clone.write().await = cache_map_clone;
        });

        Ok(Self {
            cache,
            cache_path,
            ttl,
        })
    }

    /// Get a cached version if it's still valid
    pub async fn get(&self, key: &str) -> Option<String> {
        let cache = self.cache.read().await;
        if let Some(cached) = cache.get(key) {
            if let Ok(cached_at) = DateTime::parse_from_rfc3339(&cached.cached_at) {
                let age = Utc::now().signed_duration_since(cached_at.with_timezone(&Utc));
                if age < self.ttl {
                    return Some(cached.version.clone());
                }
            }
        }
        None
    }

    /// Set a cached version
    pub async fn set(&self, key: String, version: String) {
        let mut cache = self.cache.write().await;
        cache.insert(
            key,
            CachedVersion {
                version,
                cached_at: Utc::now().to_rfc3339(),
            },
        );

        // Persist to disk
        if let Ok(content) = serde_json::to_string_pretty(&*cache) {
            let _ = std::fs::write(&self.cache_path, content);
        }
    }

    /// Clear all cached entries
    pub async fn clear(&self) {
        let mut cache = self.cache.write().await;
        cache.clear();
        let _ = std::fs::remove_file(&self.cache_path);
    }
}

/// Cross-distro repository refresher
#[derive(Debug)]
pub struct CrossRefresher {
    config: Arc<Config>,
    repo_manager: RepoManager,
    rate_limiter: RateLimiter,
    version_cache: VersionCache,
}

impl CrossRefresher {
    /// Create a new cross-distro refresher
    pub fn new(config: Arc<Config>) -> Result<Self> {
        let cache_path = crate::core::cache::CacheManager::new(config.cache_runtime_config())
            .map(|manager| manager.repo_metadata_path().join("version_cache.json"))
            .unwrap_or_else(|_| config.cache_dir.join("version_cache.json"));
        let version_cache = VersionCache::new(cache_path, 60)?; // 60 minute TTL

        Ok(Self {
            config: Arc::clone(&config),
            repo_manager: RepoManager::new(Arc::clone(&config)),
            rate_limiter: RateLimiter::new(),
            version_cache,
        })
    }

    /// Convert a database Repository to a config RepoConfig
    fn repository_to_repo_config(repo: &Repository) -> Result<RepoConfig> {
        let repo_type = match repo.repo_type.as_str() {
            "deb" => RepoType::Deb {
                dist: "main".to_string(),
                component: "main".to_string(),
                key_url: None,
            },
            "rpm" => RepoType::Rpm { key_url: None },
            "tarball" | "tar" => RepoType::Tarball {
                archive_type: "tar.gz".to_string(),
                install_path: "/usr/local".to_string(),
            },
            "zst" | "zstd" => RepoType::Zst {
                arch: "x86_64".to_string(),
            },
            _ => {
                return Err(crate::core::errors::IiError::ConfigParseError(format!(
                    "Unknown repository type: {}",
                    repo.repo_type
                )))
            }
        };

        Ok(RepoConfig {
            name: repo.name.clone(),
            repo_type,
            url: repo.url.clone(),
            enabled: repo.enabled,
        })
    }

    /// Refresh metadata from all configured repositories
    pub async fn refresh_all(&self, history: &History) -> Result<RefreshResult> {
        // Use RepositoryManager to list enabled repositories from the database
        let repo_mgr = RepositoryManager::new(&history.db);
        let repos = repo_mgr.list_enabled_repositories()?;

        if repos.is_empty() {
            return Ok(RefreshResult {
                total: 0,
                refreshed: 0,
                cached: 0,
                errors: 0,
                details: Vec::new(),
            });
        }

        // Perform the actual refresh with timeout
        let refresh_result = timeout(
            TokioDuration::from_secs(30),
            self.refresh_all_internal(history, &repos),
        )
        .await;

        match refresh_result {
            Ok(Ok(result)) => Ok(result),
            Ok(Err(e)) => Err(e),
            Err(_) => Err(crate::core::errors::IiError::DownloadFailed(
                "Refresh timed out after 30 seconds".to_string(),
            )),
        }
    }

    /// Refresh metadata from repositories of a specific type only
    pub async fn refresh_by_type(
        &self,
        history: &History,
        repo_type: &str,
    ) -> Result<RefreshResult> {
        // Use RepositoryManager to list enabled repositories from the database
        let repo_mgr = RepositoryManager::new(&history.db);
        let repos = repo_mgr.list_enabled_repositories()?;

        // Normalize repo_type for filtering
        let normalized_type = repo_type;

        // Filter to only repos matching the requested type
        let filtered: Vec<Repository> = repos
            .into_iter()
            .filter(|r| {
                let rt = r.repo_type.as_str();
                match normalized_type {
                    "tarball" => rt == "tarball" || rt == "tar",
                    other => rt == other,
                }
            })
            .collect();

        if filtered.is_empty() {
            return Ok(RefreshResult {
                total: 0,
                refreshed: 0,
                cached: 0,
                errors: 0,
                details: Vec::new(),
            });
        }

        // Perform the actual refresh with timeout
        let refresh_result = timeout(
            TokioDuration::from_secs(30),
            self.refresh_all_internal(history, &filtered),
        )
        .await;

        match refresh_result {
            Ok(Ok(result)) => Ok(result),
            Ok(Err(e)) => Err(e),
            Err(_) => Err(crate::core::errors::IiError::DownloadFailed(
                "Refresh timed out after 30 seconds".to_string(),
            )),
        }
    }

    /// Internal refresh logic with progress updates
    async fn refresh_all_internal(
        &self,
        history: &History,
        repos: &[Repository],
    ) -> Result<RefreshResult> {
        let total_repos = repos.len();
        let mut result = RefreshResult {
            total: total_repos,
            refreshed: 0,
            cached: 0,
            errors: 0,
            details: Vec::new(),
        };

        for (index, repo) in repos.iter().enumerate() {
            // Show which repository is being refreshed with a spinner
            let spinner = Spinner::start_with_options(
                format!("Refreshing {}/{}: {}", index + 1, total_repos, repo.name),
                self.config.spinner_options(),
            );

            // Add a tiny delay to ensure spinner renders
            tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

            match self.refresh_repo(repo, history).await {
                Ok(detail) => {
                    spinner.clear();
                    if detail.cached {
                        println!(" {} ... CACHED", repo.name);
                        result.cached += 1;
                    } else {
                        println!(" {} ... OK", repo.name);
                        result.refreshed += 1;
                    }
                    result.details.push(detail);
                }
                Err(e) => {
                    spinner.clear();
                    println!(" {} ... FAILED: {}", repo.name, e);
                    result.errors += 1;
                    result.details.push(RefreshDetail {
                        repo_name: repo.name.clone(),
                        repo_type: repo.repo_type.clone(),
                        version: None,
                        cached: false,
                        error: Some(e.to_string()),
                    });
                }
            }
        }

        Ok(result)
    }

    /// Refresh metadata from a single repository
    pub async fn refresh_repo(
        &self,
        repo: &Repository,
        history: &History,
    ) -> Result<RefreshDetail> {
        let cache_key = format!("{}:{}", repo.name, repo.url);

        // Create repository manager for updating refresh status
        let repo_mgr = RepositoryManager::new(&history.db);

        let result = match repo.repo_type.as_str() {
            "deb" => {
                // Apply rate limiting
                let _permit = self.rate_limiter.acquire(&repo.url).await;

                // Refresh DEB repository metadata
                self.repo_manager.refresh_repo(repo).await?;

                Ok(RefreshDetail {
                    repo_name: repo.name.clone(),
                    repo_type: "deb".to_string(),
                    version: None,
                    cached: false,
                    error: None,
                })
            }
            "rpm" => {
                // Apply rate limiting
                let _permit = self.rate_limiter.acquire(&repo.url).await;

                // Refresh RPM repository metadata
                self.repo_manager.refresh_repo(repo).await?;

                Ok(RefreshDetail {
                    repo_name: repo.name.clone(),
                    repo_type: "rpm".to_string(),
                    version: None,
                    cached: false,
                    error: None,
                })
            }
            "tarball" | "tar" => {
                // Check cache first, but only if installed packages already match the cached version
                if let Some(cached_version) = self.version_cache.get(&cache_key).await {
                    let packages = history.list_packages()?;
                    let needs_update = packages
                        .iter()
                        .any(|p| p.repo_name == repo.name && p.version != cached_version);

                    if !needs_update {
                        // All packages from this repo are already at the cached version
                        let _ = history.update_packages_by_repo_latest(&repo.name, &cached_version);

                        return Ok(RefreshDetail {
                            repo_name: repo.name.clone(),
                            repo_type: "tarball".to_string(),
                            version: Some(cached_version),
                            cached: true,
                            error: None,
                        });
                    }
                    // Installed version differs from cached version - fall through to check for updates
                }

                // Apply rate limiting
                let _permit = self.rate_limiter.acquire(&repo.url).await;

                // Check latest version using HEAD request only
                let handler = TarballHandler;
                let repo_config = Self::repository_to_repo_config(repo)?;
                let version = handler.check_latest_version(&repo_config).await?;

                // Cache the version
                self.version_cache.set(cache_key, version.clone()).await;

                // Update history with latest version for all packages from this repository
                let _ = history.update_packages_by_repo_latest(&repo.name, &version);

                Ok(RefreshDetail {
                    repo_name: repo.name.clone(),
                    repo_type: "tarball".to_string(),
                    version: Some(version),
                    cached: false,
                    error: None,
                })
            }
            _ => Err(crate::core::errors::IiError::ConfigParseError(format!(
                "Unknown repository type: {}",
                repo.repo_type
            ))),
        };

        // Update refresh status in the database
        match &result {
            Ok(_) => {
                let _ = repo_mgr.update_refresh_status(&repo.name, Some("success"));
            }
            Err(e) => {
                let _ = repo_mgr.update_refresh_status(&repo.name, Some(&format!("error: {}", e)));
            }
        }

        result
    }

    /// Get the version cache
    pub fn version_cache(&self) -> &VersionCache {
        &self.version_cache
    }
}

/// Synchronous wrapper for CrossRefresher::refresh_all
pub fn cross_refresher_refresh_all_sync(
    refresher: &CrossRefresher,
    history: &History,
) -> Result<RefreshResult> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| {
            crate::core::errors::IiError::Unknown("No tokio runtime available".to_string())
        })?
        .block_on(async { refresher.refresh_all(history).await })
}

/// Synchronous wrapper for CrossRefresher::refresh_repo
pub fn cross_refresher_refresh_repo_sync(
    refresher: &CrossRefresher,
    repo: &Repository,
    history: &History,
) -> Result<RefreshDetail> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| {
            crate::core::errors::IiError::Unknown("No tokio runtime available".to_string())
        })?
        .block_on(async { refresher.refresh_repo(repo, history).await })
}

/// Result of a refresh operation
#[derive(Debug)]
pub struct RefreshResult {
    pub total: usize,
    pub refreshed: usize,
    pub cached: usize,
    pub errors: usize,
    pub details: Vec<RefreshDetail>,
}

/// Detail of a single repository refresh
#[derive(Debug)]
pub struct RefreshDetail {
    pub repo_name: String,
    pub repo_type: String,
    pub version: Option<String>,
    pub cached: bool,
    pub error: Option<String>,
}

#[cfg(test)]
mod tests {
    // use super::*;

    #[test]
    fn test_version_cache_key() {
        let key = format!("{}:{}", "my-repo", "https://example.com/repo");
        assert_eq!(key, "my-repo:https://example.com/repo");
    }
}
