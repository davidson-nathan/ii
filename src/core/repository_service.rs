//! Repository Service for managing repository operations
//!
//! This service provides a high-level interface for repository operations,
//! bridging the gap between database models (Repository) and config models (RepoConfig).
//! It serves as the authoritative source for repository information.

use rusqlite::Connection;
use std::sync::{Arc, Mutex};

use crate::config::{Config, RepoConfig, RepoType};
use crate::core::dal::{Repository, RepositoryManager};
use crate::core::errors::{IiError, Result};

/// Service for managing repository operations
///
/// This service provides methods to list, get, and manage repositories
/// using the database as the source of truth.
#[derive(Debug, Clone)]
pub struct RepositoryService {
    db: Arc<Mutex<Connection>>,
}

impl RepositoryService {
    /// Create a new repository service
    pub fn new(db: Arc<Mutex<Connection>>) -> Self {
        Self { db }
    }

    /// Helper to execute a function with the database connection
    fn with_db<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&Connection) -> R,
    {
        let guard = self.db.lock().unwrap();
        f(&guard)
    }

    /// List all repositories from the database
    ///
    /// Returns a list of Repository models from the database.
    /// This is the preferred method for querying repositories
    /// as it uses the database as the source of truth.
    pub fn list(&self) -> Result<Vec<Repository>> {
        self.with_db(|db| {
            let manager = RepositoryManager::new(db);
            manager.list_repositories()
        })
    }

    /// List enabled repositories only
    pub fn list_enabled(&self) -> Result<Vec<Repository>> {
        self.with_db(|db| {
            let manager = RepositoryManager::new(db);
            manager.list_enabled_repositories()
        })
    }

    /// Get a repository by name
    pub fn get_by_name(&self, name: &str) -> Result<Option<Repository>> {
        self.with_db(|db| {
            let manager = RepositoryManager::new(db);
            manager.get_repository(name)
        })
    }

    /// Get a repository by ID
    pub fn get_by_id(&self, id: i64) -> Result<Option<Repository>> {
        self.with_db(|db| {
            let manager = RepositoryManager::new(db);
            manager.get_repository_by_id(id)
        })
    }

    /// Check if a repository exists by name
    pub fn exists(&self, name: &str) -> Result<bool> {
        Ok(self.get_by_name(name)?.is_some())
    }

    /// Convert a database Repository to a config RepoConfig.
    ///
    /// Prefer [`resolve_repo_config`] when a [`Config`] is available so type
    /// details from `repos.d` (including `key_url`) are preserved. This method
    /// only rebuilds a stub from the DB row and therefore drops GPG key URLs.
    pub fn to_repo_config(&self, repo: &Repository) -> Result<RepoConfig> {
        repo_config_from_db_row(repo)
    }

    /// Convert a database Repository to RepoConfig, loading `repos.d` when present.
    pub fn to_repo_config_with(
        &self,
        config: &Config,
        repo: &Repository,
    ) -> Result<RepoConfig> {
        resolve_repo_config(config, repo)
    }

    /// Convert multiple Repository models to RepoConfig models (DB stubs only).
    pub fn to_repo_configs(&self, repos: &[Repository]) -> Result<Vec<RepoConfig>> {
        repos.iter().map(|r| self.to_repo_config(r)).collect()
    }

    /// Convert multiple repositories using config files for type details.
    pub fn to_repo_configs_with(
        &self,
        config: &Config,
        repos: &[Repository],
    ) -> Result<Vec<RepoConfig>> {
        repos
            .iter()
            .map(|r| self.to_repo_config_with(config, r))
            .collect()
    }

    /// Get or create a repository in the database
    ///
    /// If the repository exists, returns its ID. If not, creates it and returns the new ID.
    pub fn get_or_create(
        &self,
        name: &str,
        url: &str,
        repo_type: &str,
        priority: i32,
    ) -> Result<i64> {
        self.with_db(|db| {
            let manager = RepositoryManager::new(db);

            // Check if repository exists
            if let Some(repo) = manager.get_repository(name)? {
                return Ok(repo.id);
            }

            // Create new repository
            manager.add_repository(name, url, repo_type, priority, None)
        })
    }

    /// Upsert a repository (update if exists, insert if not)
    ///
    /// Returns the repository ID
    pub fn upsert(
        &self,
        name: &str,
        url: &str,
        repo_type: &str,
        priority: i32,
        config_path: Option<&str>,
    ) -> Result<i64> {
        self.with_db(|db| {
            let manager = RepositoryManager::new(db);
            manager.upsert_repository(name, url, repo_type, priority, None, config_path)
        })
    }

    /// Remove a repository by name
    pub fn remove(&self, name: &str) -> Result<()> {
        self.with_db(|db| {
            let manager = RepositoryManager::new(db);
            manager.remove_repository(name)
        })
    }

    /// Enable a repository
    pub fn enable(&self, name: &str) -> Result<()> {
        self.with_db(|db| {
            let manager = RepositoryManager::new(db);
            manager.enable_repository(name)
        })
    }

    /// Disable a repository
    pub fn disable(&self, name: &str) -> Result<()> {
        self.with_db(|db| {
            let manager = RepositoryManager::new(db);
            manager.disable_repository(name)
        })
    }

    /// Update repository refresh status
    pub fn update_refresh_status(&self, name: &str, status: Option<&str>) -> Result<()> {
        self.with_db(|db| {
            let manager = RepositoryManager::new(db);
            manager.update_refresh_status(name, status)
        })
    }
}

/// Resolve a full [`RepoConfig`] for a DB repository row.
///
/// Config files under `repos.d` are the source of truth for type-specific
/// fields (`key_url`, DEB dist/component, tarball options). The DB row supplies
/// enablement and is used as a fallback when no conf file exists (tests, orphans).
pub fn resolve_repo_config(config: &Config, repo: &Repository) -> Result<RepoConfig> {
    match config.load_repo(&repo.name) {
        Ok(mut file_cfg) => {
            // `ii repo enable/disable` updates the DB; keep that live.
            file_cfg.enabled = repo.enabled;
            // Either side may opt into unsigned metadata.
            if repo.allow_unsigned {
                file_cfg.allow_unsigned = true;
            }
            Ok(file_cfg)
        }
        Err(_) => repo_config_from_db_row(repo),
    }
}

/// Rebuild a minimal RepoConfig from the database row only.
///
/// Does not recover GPG key URLs or DEB dist/component from config files.
fn repo_config_from_db_row(repo: &Repository) -> Result<RepoConfig> {
    let repo_type = parse_repo_type(&repo.repo_type, repo.url.as_str())?;
    Ok(RepoConfig {
        name: repo.name.clone(),
        repo_type,
        url: repo.url.clone(),
        enabled: repo.enabled,
        allow_unsigned: repo.allow_unsigned,
    })
}

/// Parse a repository type string into a RepoType enum
///
/// This handles the conversion from database string representation
/// to the typed config representation.
fn parse_repo_type(repo_type: &str, _url: &str) -> Result<RepoType> {
    match repo_type {
        "deb" => Ok(RepoType::Deb {
            dist: "main".to_string(),
            component: "main".to_string(),
            key_url: None,
        }),
        "rpm" => Ok(RepoType::Rpm { key_url: None }),
        "tarball" | "tar" => Ok(RepoType::Tarball {
            archive_type: "tar.gz".to_string(),
            install_path: "/usr/local".to_string(),
        }),
        "zst" | "zstd" => Ok(RepoType::Zst {
            arch: "x86_64".to_string(),
        }),
        "git-github" | "git-gitlab" => Ok(RepoType::Tarball {
            archive_type: "tar.gz".to_string(),
            install_path: "/usr/local".to_string(),
        }),
        _ => Err(IiError::ConfigParseError(format!(
            "Unknown repository type: {}",
            repo_type
        ))),
    }
}

/// Get the repository type string for history/recording purposes
pub fn repo_type_to_string(repo_type: &RepoType) -> &'static str {
    match repo_type {
        RepoType::Deb { .. } => "deb",
        RepoType::Rpm { .. } => "rpm",
        RepoType::Tarball { .. } => "tarball",
        RepoType::Zst { .. } => "zst",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::schema::SchemaManager;
    use tempfile::NamedTempFile;

    fn create_test_service() -> (RepositoryService, NamedTempFile) {
        let temp = NamedTempFile::new().unwrap();
        let db = Connection::open(temp.path()).unwrap();
        SchemaManager::initialize(&db).unwrap();

        let db_arc = Arc::new(Mutex::new(db));
        let service = RepositoryService::new(db_arc);
        (service, temp)
    }

    #[test]
    fn test_repository_service_list() {
        let (service, _temp) = create_test_service();

        // Initially empty
        let repos = service.list().unwrap();
        assert!(repos.is_empty());

        // Add a repository
        service
            .upsert("test-repo", "https://example.com", "deb", 100, None)
            .unwrap();

        // Should have one repo
        let repos = service.list().unwrap();
        assert_eq!(repos.len(), 1);
        assert_eq!(repos[0].name, "test-repo");
    }

    #[test]
    fn test_repository_service_get_by_name() {
        let (service, _temp) = create_test_service();

        // Add a repository
        service
            .upsert("test-repo", "https://example.com", "deb", 100, None)
            .unwrap();

        // Get by name
        let repo = service.get_by_name("test-repo").unwrap();
        assert!(repo.is_some());
        assert_eq!(repo.unwrap().name, "test-repo");

        // Non-existent repo
        let repo = service.get_by_name("non-existent").unwrap();
        assert!(repo.is_none());
    }

    #[test]
    fn test_repository_service_to_repo_config() {
        let (service, _temp) = create_test_service();

        // Add repositories of different types
        service
            .upsert("deb-repo", "https://example.com/deb", "deb", 100, None)
            .unwrap();
        service
            .upsert("rpm-repo", "https://example.com/rpm", "rpm", 100, None)
            .unwrap();
        service
            .upsert(
                "tarball-repo",
                "https://example.com/tarballs",
                "tarball",
                100,
                None,
            )
            .unwrap();

        // Convert to RepoConfig
        let repos = service.list().unwrap();
        assert_eq!(repos.len(), 3);

        for repo in &repos {
            let config = service.to_repo_config(repo).unwrap();
            assert_eq!(config.name, repo.name);
            assert_eq!(config.url, repo.url);
            assert!(config.enabled);
        }
    }

    #[test]
    fn test_resolve_repo_config_preserves_rpm_key_url_from_repos_d() {
        use crate::config::RepoConfig;
        use tempfile::TempDir;

        let temp = TempDir::new().unwrap();
        let mut config = crate::test_utils::temp_config(temp.path());
        config.db_path = temp.path().join("data/ii.db");
        std::fs::create_dir_all(config.db_path.parent().unwrap()).unwrap();

        let key_url = "https://repository.mullvad.net/rpm/mullvad-keyring.asc";
        let file_repo = RepoConfig {
            name: "mullvad".to_string(),
            url: "https://repository.mullvad.net/rpm/stable/x86_64".to_string(),
            repo_type: RepoType::Rpm {
                key_url: Some(key_url.to_string()),
            },
            enabled: true,
            allow_unsigned: false,
        };
        config.save_repo(&file_repo).unwrap();

        let (service, _db_temp) = create_test_service();
        service
            .upsert(
                "mullvad",
                "https://repository.mullvad.net/rpm/stable/x86_64",
                "rpm",
                100,
                None,
            )
            .unwrap();
        let db_repo = service.get_by_name("mullvad").unwrap().unwrap();

        // DB stub alone drops the key (historical bug path for refresh).
        let stub = service.to_repo_config(&db_repo).unwrap();
        match stub.repo_type {
            RepoType::Rpm { key_url: None } => {}
            other => panic!("expected RPM stub without key, got {:?}", other),
        }

        // File-backed resolve must keep key_url so refresh/install pass GPG gate.
        let resolved = resolve_repo_config(&config, &db_repo).unwrap();
        match resolved.repo_type {
            RepoType::Rpm {
                key_url: Some(ref k),
            } => assert_eq!(k, key_url),
            other => panic!("expected RPM with key_url, got {:?}", other),
        }
        assert!(resolved.enabled);
    }

    #[test]
    fn test_resolve_repo_config_prefers_db_enabled_flag() {
        use crate::config::RepoConfig;
        use tempfile::TempDir;

        let temp = TempDir::new().unwrap();
        let config = crate::test_utils::temp_config(temp.path());

        let file_repo = RepoConfig {
            name: "keyed".to_string(),
            url: "https://example.com/rpm".to_string(),
            repo_type: RepoType::Rpm {
                key_url: Some("https://example.com/key.asc".to_string()),
            },
            enabled: true,
            allow_unsigned: false,
        };
        config.save_repo(&file_repo).unwrap();

        let (service, _db_temp) = create_test_service();
        service
            .upsert("keyed", "https://example.com/rpm", "rpm", 100, None)
            .unwrap();
        service.disable("keyed").unwrap();
        let db_repo = service.get_by_name("keyed").unwrap().unwrap();
        assert!(!db_repo.enabled);

        let resolved = resolve_repo_config(&config, &db_repo).unwrap();
        assert!(!resolved.enabled);
        match resolved.repo_type {
            RepoType::Rpm {
                key_url: Some(ref k),
            } => assert_eq!(k, "https://example.com/key.asc"),
            other => panic!("expected keyed RPM, got {:?}", other),
        }
    }

    #[test]
    fn test_get_or_create_existing() {
        let (service, _temp) = create_test_service();

        // Create repository
        let id1 = service
            .get_or_create("test-repo", "https://example.com", "deb", 100)
            .unwrap();

        // Get existing repository
        let id2 = service
            .get_or_create("test-repo", "https://different.com", "rpm", 200)
            .unwrap();

        // IDs should be the same (existing repo returned)
        assert_eq!(id1, id2);

        // Verify original values preserved
        let repo = service.get_by_id(id1).unwrap().unwrap();
        assert_eq!(repo.url, "https://example.com");
        assert_eq!(repo.repo_type, "deb");
    }

    #[test]
    fn test_list_enabled_only() {
        let (service, _temp) = create_test_service();

        // Add enabled repository
        service
            .upsert(
                "enabled-repo",
                "https://example.com/enabled",
                "deb",
                100,
                None,
            )
            .unwrap();

        // Add disabled repository
        let _id = service
            .upsert(
                "disabled-repo",
                "https://example.com/disabled",
                "deb",
                100,
                None,
            )
            .unwrap();

        // Disable the repository
        service.disable("disabled-repo").unwrap();

        // List enabled should only return enabled-repo
        let enabled = service.list_enabled().unwrap();
        assert_eq!(enabled.len(), 1);
        assert_eq!(enabled[0].name, "enabled-repo");
    }
}
