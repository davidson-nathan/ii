//! Configuration synchronization for the Data Access Layer
//!
//! This module provides functionality for syncing configuration
//! between files and the database.

use chrono::Utc;
use rusqlite::{params, Connection};

use crate::config::{Config, RepoConfig};
use crate::core::models::Repository;
use crate::core::dal::repository::RepositoryManager;

use crate::core::errors::IiError;
use crate::core::DbResultExt;

/// Report of a synchronization operation
#[derive(Debug, Clone)]
pub struct SyncReport {
    /// New repos from config
    pub added: Vec<String>,
    /// Changed repos
    pub updated: Vec<String>,
    /// Deleted orphaned repos
    pub removed: Vec<String>,
    /// Repos marked as orphaned
    pub orphaned: Vec<String>,
}

impl SyncReport {
    /// Create a new empty sync report
    pub fn new() -> Self {
        Self {
            added: Vec::new(),
            updated: Vec::new(),
            removed: Vec::new(),
            orphaned: Vec::new(),
        }
    }

    /// Check if the report is empty (no changes)
    pub fn is_empty(&self) -> bool {
        self.added.is_empty()
            && self.updated.is_empty()
            && self.removed.is_empty()
            && self.orphaned.is_empty()
    }
}

impl Default for SyncReport {
    fn default() -> Self {
        Self::new()
    }
}

/// Action taken during synchronization
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncAction {
    /// Repository was added to the database
    Added,
    /// Repository was updated in the database
    Updated,
    /// Repository was removed from the database
    Removed,
    /// Repository was marked as orphaned
    Orphaned,
    /// No change was needed
    NoChange,
}

/// Report of drift between config and database
#[derive(Debug, Clone)]
pub struct DriftReport {
    /// Repos in config but not in DB
    pub config_only: Vec<String>,
    /// Repos in DB but not in config
    pub db_only: Vec<String>,
    /// Repos with different fields (name, list of changed fields)
    pub modified: Vec<(String, Vec<String>)>,
}

impl DriftReport {
    /// Create a new empty drift report
    pub fn new() -> Self {
        Self {
            config_only: Vec::new(),
            db_only: Vec::new(),
            modified: Vec::new(),
        }
    }

    /// Check if any drift was detected
    pub fn has_drift(&self) -> bool {
        !self.config_only.is_empty() || !self.db_only.is_empty() || !self.modified.is_empty()
    }
}

impl Default for DriftReport {
    fn default() -> Self {
        Self::new()
    }
}

/// Configuration sync manager
///
/// This struct handles synchronization between on-disk configuration
/// files and the database state.
#[derive(Debug)]
pub struct ConfigSync;

impl ConfigSync {
    /// Create a new ConfigSync instance
    pub fn new() -> Self {
        Self
    }

    /// List all repositories from config files
    ///
    /// Reads all `.conf` files from the repos_dir directory and parses them as TOML.
    pub fn list_repos_from_config(config: &Config) -> Result<Vec<RepoConfig>, IiError> {
        let mut repos = Vec::new();

        if !config.repos_dir.exists() {
            return Ok(repos);
        }

        for entry in std::fs::read_dir(&config.repos_dir).map_err(IiError::IoError)? {
            let entry = entry.map_err(IiError::IoError)?;
            let path = entry.path();

            if path.extension().and_then(|s| s.to_str()) == Some("conf") {
                if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
                    match Self::load_repo_from_config(config, name) {
                        Ok(repo) => repos.push(repo),
                        Err(e) => {
                            tracing::warn!("Failed to load repo config from {:?}: {}", path, e);
                        }
                    }
                }
            }
        }

        Ok(repos)
    }

    /// Load a single repository config by name from config files
    ///
    /// Reads the named `.conf` file from repos_dir and parses it as TOML.
    pub fn load_repo_from_config(config: &Config, name: &str) -> Result<RepoConfig, IiError> {
        let path = config.repos_dir.join(format!("{}.conf", name));

        if !path.exists() {
            return Err(IiError::RepoNotFound(name.to_string()));
        }

        let content = std::fs::read_to_string(&path).map_err(IiError::IoError)?;
        let value: toml::Value = toml::from_str(&content).map_err(|e| {
            IiError::ConfigParseError(format!("Invalid TOML in {}: {}", path.display(), e))
        })?;

        RepoConfig::from_toml(name, &value)
    }

    /// Synchronize all repositories between config and database
    ///
    /// Reads all config files, compares with DB, and applies changes.
    /// Config wins on drift (user intent).
    /// For repos in DB but not in config: checks if has packages,
    /// marks orphaned or deletes.
    /// For repos in config but not in DB: inserts them.
    /// For repos in both: updates if different.
    pub fn sync_all(config: &Config, db: &Connection) -> Result<SyncReport, IiError> {
        let mut report = SyncReport::new();
        let repo_mgr = RepositoryManager::new(db);

        // Get all repos from config files
        let config_repos = Self::list_repos_from_config(config)?;
        let config_names: std::collections::HashSet<String> =
            config_repos.iter().map(|r| r.name.clone()).collect();

        // Get all repos from database
        let db_repos = repo_mgr.list_repositories()?;
        let _db_names: std::collections::HashSet<String> =
            db_repos.iter().map(|r| r.name.clone()).collect();

        // Process repos in config
        for repo_config in &config_repos {
            match repo_mgr.get_repository(&repo_config.name)? {
                Some(db_repo) => {
                    // Repo exists in both - check if update needed
                    if Self::repo_needs_update(&db_repo, repo_config) {
                        Self::update_repository_in_db(db, &db_repo, repo_config)?;
                        report.updated.push(repo_config.name.clone());
                    }
                }
                None => {
                    // Repo in config but not in DB - add it
                    Self::add_repository_to_db(&repo_mgr, repo_config)?;
                    report.added.push(repo_config.name.clone());
                }
            }
        }

        // Process repos in DB but not in config
        for db_repo in &db_repos {
            if !config_names.contains(&db_repo.name) {
                // Check if repo has installed packages
                let has_packages = Self::repository_has_packages(db, &db_repo.name)?;

                if has_packages {
                    // Mark as orphaned
                    Self::mark_repository_orphaned(db, &db_repo.name)?;
                    report.orphaned.push(db_repo.name.clone());
                } else {
                    // Safe to remove
                    repo_mgr.remove_repository(&db_repo.name)?;
                    report.removed.push(db_repo.name.clone());
                }
            }
        }

        Ok(report)
    }

    /// Synchronize a single repository
    ///
    /// Syncs a specific repository by name between config and database.
    pub fn sync_repository(
        config: &Config,
        db: &Connection,
        name: &str,
    ) -> Result<SyncAction, IiError> {
        let repo_mgr = RepositoryManager::new(db);

        // Try to load from config
        let config_repo = match Self::load_repo_from_config(config, name) {
            Ok(repo) => Some(repo),
            Err(IiError::RepoNotFound(_)) => None,
            Err(e) => return Err(e),
        };

        let db_repo = repo_mgr.get_repository(name)?;

        match (config_repo, db_repo) {
            (Some(config_repo), Some(db_repo)) => {
                // Repo exists in both - check if update needed
                if Self::repo_needs_update(&db_repo, &config_repo) {
                    Self::update_repository_in_db(db, &db_repo, &config_repo)?;
                    Ok(SyncAction::Updated)
                } else {
                    Ok(SyncAction::NoChange)
                }
            }
            (Some(config_repo), None) => {
                // Repo in config but not in DB - add it
                Self::add_repository_to_db(&repo_mgr, &config_repo)?;
                Ok(SyncAction::Added)
            }
            (None, Some(db_repo)) => {
                // Repo in DB but not in config
                let has_packages = Self::repository_has_packages(db, &db_repo.name)?;

                if has_packages {
                    Self::mark_repository_orphaned(db, name)?;
                    Ok(SyncAction::Orphaned)
                } else {
                    repo_mgr.remove_repository(name)?;
                    Ok(SyncAction::Removed)
                }
            }
            (None, None) => {
                // Repo doesn't exist in either - nothing to do
                Ok(SyncAction::NoChange)
            }
        }
    }

    /// Detect drift between config and database
    ///
    /// Returns a report showing differences between config files and DB state.
    pub fn detect_drift(config: &Config, db: &Connection) -> Result<DriftReport, IiError> {
        let mut report = DriftReport::new();
        let repo_mgr = RepositoryManager::new(db);

        // Get all repos from config files
        let config_repos = Self::list_repos_from_config(config)?;
        let config_map: std::collections::HashMap<String, RepoConfig> = config_repos
            .into_iter()
            .map(|r| (r.name.clone(), r))
            .collect();

        // Get all repos from database
        let db_repos = repo_mgr.list_repositories()?;
        let db_map: std::collections::HashMap<String, Repository> =
            db_repos.into_iter().map(|r| (r.name.clone(), r)).collect();

        // Find repos in config but not in DB
        for name in config_map.keys() {
            if !db_map.contains_key(name) {
                report.config_only.push(name.clone());
            }
        }

        // Find repos in DB but not in config
        for name in db_map.keys() {
            if !config_map.contains_key(name) {
                report.db_only.push(name.clone());
            }
        }

        // Find repos with different fields
        for (name, config_repo) in &config_map {
            if let Some(db_repo) = db_map.get(name) {
                let differences = Self::get_repo_differences(db_repo, config_repo);
                if !differences.is_empty() {
                    report.modified.push((name.clone(), differences));
                }
            }
        }

        Ok(report)
    }

    /// Clean up orphaned repositories
    ///
    /// Removes repositories marked as orphaned that no longer have any packages.
    /// Returns the list of repository names that were removed.
    pub fn cleanup_orphans(db: &Connection) -> Result<Vec<String>, IiError> {
        let mut removed = Vec::new();
        let repo_mgr = RepositoryManager::new(db);

        // Find all orphaned repositories
        let orphaned = Self::list_orphaned_repositories(db)?;

        for repo_name in orphaned {
            // Get the repository
            if let Some(repo) = repo_mgr.get_repository(&repo_name)? {
                // Check if it still has packages
                let has_packages = Self::repository_has_packages(db, &repo.name)?;

                if !has_packages {
                    // Safe to remove
                    repo_mgr.remove_repository(&repo_name)?;
                    removed.push(repo_name);
                }
            }
        }

        Ok(removed)
    }

    // Helper methods

    /// Check if a repository needs to be updated
    fn repo_needs_update(db_repo: &Repository, config_repo: &RepoConfig) -> bool {
        // Compare URL
        if db_repo.url != config_repo.url {
            return true;
        }

        // Compare enabled status
        if db_repo.enabled != config_repo.enabled {
            return true;
        }

        // Compare repo_type (simplified comparison)
        let config_type = match &config_repo.repo_type {
            crate::config::RepoType::Deb { .. } => "deb",
            crate::config::RepoType::Rpm { .. } => "rpm",
            crate::config::RepoType::Tarball { .. } => "tarball",
            crate::config::RepoType::Zst { .. } => "zst",
        };
        if db_repo.repo_type != config_type {
            return true;
        }

        false
    }

    /// Get list of differing fields between DB and config repo
    fn get_repo_differences(db_repo: &Repository, config_repo: &RepoConfig) -> Vec<String> {
        let mut differences = Vec::new();

        if db_repo.url != config_repo.url {
            differences.push("url".to_string());
        }

        if db_repo.enabled != config_repo.enabled {
            differences.push("enabled".to_string());
        }

        let config_type = match &config_repo.repo_type {
            crate::config::RepoType::Deb { .. } => "deb",
            crate::config::RepoType::Rpm { .. } => "rpm",
            crate::config::RepoType::Tarball { .. } => "tarball",
            crate::config::RepoType::Zst { .. } => "zst",
        };
        if db_repo.repo_type != config_type {
            differences.push("repo_type".to_string());
        }

        differences
    }

    /// Add a repository to the database
    fn add_repository_to_db(
        repo_mgr: &RepositoryManager,
        config_repo: &RepoConfig,
    ) -> Result<(), IiError> {
        let repo_type = match &config_repo.repo_type {
            crate::config::RepoType::Deb { .. } => "deb",
            crate::config::RepoType::Rpm { .. } => "rpm",
            crate::config::RepoType::Tarball { .. } => "tarball",
            crate::config::RepoType::Zst { .. } => "zst",
        };

        repo_mgr.add_repository(
            &config_repo.name,
            &config_repo.url,
            repo_type,
            100,  // default priority
            None, // no GPG key initially
        )?;

        Ok(())
    }

    /// Update a repository in the database
    fn update_repository_in_db(
        db: &Connection,
        _db_repo: &Repository,
        config_repo: &RepoConfig,
    ) -> Result<(), IiError> {
        let repo_type = match &config_repo.repo_type {
            crate::config::RepoType::Deb { .. } => "deb",
            crate::config::RepoType::Rpm { .. } => "rpm",
            crate::config::RepoType::Tarball { .. } => "tarball",
            crate::config::RepoType::Zst { .. } => "zst",
        };

        // Update the repository
        db.execute(
            "UPDATE repositories SET url = ?, repo_type = ?, enabled = ?, last_synced_at = ? WHERE name = ?",
            params![
                config_repo.url,
                repo_type,
                config_repo.enabled,
                Utc::now().to_rfc3339(),
                config_repo.name,
            ],
        ).to_db_result()?;

        Ok(())
    }

    /// Check if a repository has installed packages
    fn repository_has_packages(db: &Connection, repo_name: &str) -> Result<bool, IiError> {
        let count: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM packages WHERE source_name = ? AND status = 'installed'",
                [repo_name],
                |row| row.get(0),
            )
            .to_db_result()?;

        Ok(count > 0)
    }

    /// Mark a repository as orphaned
    fn mark_repository_orphaned(db: &Connection, name: &str) -> Result<(), IiError> {
        db.execute(
            "UPDATE repositories SET sync_status = 'orphaned', last_synced_at = ? WHERE name = ?",
            params![Utc::now().to_rfc3339(), name],
        )
        .to_db_result()?;

        Ok(())
    }

    /// List all orphaned repositories
    fn list_orphaned_repositories(db: &Connection) -> Result<Vec<String>, IiError> {
        let mut stmt = db
            .prepare("SELECT name FROM repositories WHERE sync_status = 'orphaned'")
            .to_db_result()?;

        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .to_db_result()?;

        let mut orphaned = Vec::new();
        for row in rows {
            orphaned.push(row.to_db_result()?);
        }

        Ok(orphaned)
    }
}

impl Default for ConfigSync {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{RepoConfig, RepoType};
    use crate::core::schema::SchemaManager;
    use tempfile::TempDir;

    fn create_test_config(temp_dir: &TempDir) -> Config {
        let root = temp_dir.path().join("config");
        let cache = temp_dir.path().join("cache");
        let data = temp_dir.path().join("data");

        Config {
            root_dir: root.clone(),
            repos_dir: root.join("repos.d"),
            apps_dir: root.join("apps.d"),
            system_dir: root.join("system.d"),
            user_dir: root.join("user.d"),
            cache_dir: cache.clone(),
            cache: crate::core::cache::CacheConfig {
                directory: Some(cache),
                ..crate::core::cache::CacheConfig::default()
            },
            keyrings_dir: root.join("keyrings"),
            db_path: data.join("ii.db"),
            log_path: root.join("ii.log"),
            build_root: root.join("build"),
            journal_dir: data.join("journal"),
            loading_animation: crate::infra::loading_animations::LoadingAnimation::MovingDots,
            spinner_theme: crate::infra::progress::SpinnerTheme::Ocean,
            theme: crate::cli::theme::ThemeName::Default,
            spinner_min_message_interval_ms: 500,
            dry_run: false,
            mode: crate::config::ConfigMode::User,
            rate_limiter: std::sync::Arc::new(crate::infra::rate_limit::RateLimiter::new()),
            worker_user: "nobody".to_string(),
            max_cache_versions: 3,
            git_format_preference: None,
        }
    }

    fn create_test_repo_file(config: &Config, name: &str, repo_config: &RepoConfig) {
        std::fs::create_dir_all(&config.repos_dir).unwrap();
        let content = format!(
            r#"name = "{}"
url = "{}"
enabled = {}

[deb]
type = "deb"
dist = "jammy"
component = "main"
"#,
            name, repo_config.url, repo_config.enabled
        );
        let path = config.repos_dir.join(format!("{}.conf", name));
        std::fs::write(path, content).unwrap();
    }

    #[test]
    fn test_sync_report_new() {
        let report = SyncReport::new();
        assert!(report.added.is_empty());
        assert!(report.updated.is_empty());
        assert!(report.removed.is_empty());
        assert!(report.orphaned.is_empty());
        assert!(report.is_empty());
    }

    #[test]
    fn test_sync_action_variants() {
        assert_eq!(SyncAction::Added, SyncAction::Added);
        assert_eq!(SyncAction::Updated, SyncAction::Updated);
        assert_eq!(SyncAction::Removed, SyncAction::Removed);
        assert_eq!(SyncAction::Orphaned, SyncAction::Orphaned);
        assert_eq!(SyncAction::NoChange, SyncAction::NoChange);
    }

    #[test]
    fn test_drift_report_new() {
        let report = DriftReport::new();
        assert!(report.config_only.is_empty());
        assert!(report.db_only.is_empty());
        assert!(report.modified.is_empty());
        assert!(!report.has_drift());
    }

    #[test]
    fn test_config_sync_new() {
        let sync = ConfigSync::new();
        assert_eq!(std::mem::size_of_val(&sync), 0); // ZST
    }

    #[test]
    fn test_sync_all_adds_new_repos() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);
        std::fs::create_dir_all(&config.repos_dir).unwrap();
        std::fs::create_dir_all(config.db_path.parent().unwrap()).unwrap();

        // Create a repo config file
        let repo = RepoConfig::new(
            "test-repo".to_string(),
            RepoType::Deb {
                dist: "jammy".to_string(),
                component: "main".to_string(),
                key_url: None,
            },
            "https://example.com/repo".to_string(),
        )
        .unwrap();
        create_test_repo_file(&config, "test-repo", &repo);

        // Initialize database
        let db = Connection::open(&config.db_path).unwrap();
        SchemaManager::initialize(&db).unwrap();

        // Sync should add the repo
        let report = ConfigSync::sync_all(&config, &db).unwrap();
        assert_eq!(report.added.len(), 1);
        assert_eq!(report.added[0], "test-repo");
        assert!(!report.is_empty());

        // Verify repo is in DB
        let repo_mgr = RepositoryManager::new(&db);
        let db_repo = repo_mgr.get_repository("test-repo").unwrap();
        assert!(db_repo.is_some());
        assert_eq!(db_repo.unwrap().url, "https://example.com/repo");
    }

    #[test]
    fn test_sync_repository_adds_new_repo() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);
        std::fs::create_dir_all(&config.repos_dir).unwrap();
        std::fs::create_dir_all(config.db_path.parent().unwrap()).unwrap();

        // Create a repo config file
        let repo = RepoConfig::new(
            "single-repo".to_string(),
            RepoType::Deb {
                dist: "jammy".to_string(),
                component: "main".to_string(),
                key_url: None,
            },
            "https://example.com/single".to_string(),
        )
        .unwrap();
        create_test_repo_file(&config, "single-repo", &repo);

        // Initialize database
        let db = Connection::open(&config.db_path).unwrap();
        SchemaManager::initialize(&db).unwrap();

        // Sync single repo
        let action = ConfigSync::sync_repository(&config, &db, "single-repo").unwrap();
        assert_eq!(action, SyncAction::Added);

        // Verify repo is in DB
        let repo_mgr = RepositoryManager::new(&db);
        let db_repo = repo_mgr.get_repository("single-repo").unwrap();
        assert!(db_repo.is_some());
    }

    #[test]
    fn test_detect_drift_finds_config_only() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);
        std::fs::create_dir_all(&config.repos_dir).unwrap();
        std::fs::create_dir_all(config.db_path.parent().unwrap()).unwrap();

        // Create a repo config file
        let repo = RepoConfig::new(
            "drift-repo".to_string(),
            RepoType::Deb {
                dist: "jammy".to_string(),
                component: "main".to_string(),
                key_url: None,
            },
            "https://example.com/drift".to_string(),
        )
        .unwrap();
        create_test_repo_file(&config, "drift-repo", &repo);

        // Initialize database
        let db = Connection::open(&config.db_path).unwrap();
        SchemaManager::initialize(&db).unwrap();

        // Detect drift before sync
        let drift = ConfigSync::detect_drift(&config, &db).unwrap();
        assert_eq!(drift.config_only.len(), 1);
        assert_eq!(drift.config_only[0], "drift-repo");
        assert!(drift.has_drift());
    }

    #[test]
    fn test_detect_drift_finds_db_only() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);
        std::fs::create_dir_all(&config.repos_dir).unwrap();
        std::fs::create_dir_all(config.db_path.parent().unwrap()).unwrap();

        // Initialize database
        let db = Connection::open(&config.db_path).unwrap();
        SchemaManager::initialize(&db).unwrap();

        // Add repo directly to DB
        let repo_mgr = RepositoryManager::new(&db);
        repo_mgr
            .add_repository("db-only-repo", "https://example.com/db", "deb", 100, None)
            .unwrap();

        // Detect drift
        let drift = ConfigSync::detect_drift(&config, &db).unwrap();
        assert_eq!(drift.db_only.len(), 1);
        assert_eq!(drift.db_only[0], "db-only-repo");
        assert!(drift.has_drift());
    }

    #[test]
    fn test_cleanup_orphans_removes_orphaned_repos() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);
        std::fs::create_dir_all(&config.repos_dir).unwrap();
        std::fs::create_dir_all(config.db_path.parent().unwrap()).unwrap();

        // Initialize database
        let db = Connection::open(&config.db_path).unwrap();
        SchemaManager::initialize(&db).unwrap();

        // Add repo and mark as orphaned
        let repo_mgr = RepositoryManager::new(&db);
        repo_mgr
            .add_repository(
                "orphan-repo",
                "https://example.com/orphan",
                "deb",
                100,
                None,
            )
            .unwrap();

        // Mark as orphaned
        ConfigSync::mark_repository_orphaned(&db, "orphan-repo").unwrap();

        // Cleanup should remove it (no packages)
        let removed = ConfigSync::cleanup_orphans(&db).unwrap();
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0], "orphan-repo");

        // Verify it's gone
        let repo = repo_mgr.get_repository("orphan-repo").unwrap();
        assert!(repo.is_none());
    }

    #[test]
    fn test_sync_repository_returns_no_change_for_missing() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);
        std::fs::create_dir_all(&config.repos_dir).unwrap();
        std::fs::create_dir_all(config.db_path.parent().unwrap()).unwrap();

        // Initialize database
        let db = Connection::open(&config.db_path).unwrap();
        SchemaManager::initialize(&db).unwrap();

        // Sync non-existent repo
        let action = ConfigSync::sync_repository(&config, &db, "non-existent").unwrap();
        assert_eq!(action, SyncAction::NoChange);
    }

    #[test]
    fn test_sync_repository_updates_existing() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);
        std::fs::create_dir_all(&config.repos_dir).unwrap();
        std::fs::create_dir_all(config.db_path.parent().unwrap()).unwrap();

        // Create initial repo config
        let repo = RepoConfig::new(
            "update-repo".to_string(),
            RepoType::Deb {
                dist: "jammy".to_string(),
                component: "main".to_string(),
                key_url: None,
            },
            "https://example.com/old".to_string(),
        )
        .unwrap();
        create_test_repo_file(&config, "update-repo", &repo);

        // Initialize database
        let db = Connection::open(&config.db_path).unwrap();
        SchemaManager::initialize(&db).unwrap();

        // First sync - adds the repo
        let action = ConfigSync::sync_repository(&config, &db, "update-repo").unwrap();
        assert_eq!(action, SyncAction::Added);

        // Update the config file with new URL
        let updated_repo = RepoConfig::new(
            "update-repo".to_string(),
            RepoType::Deb {
                dist: "jammy".to_string(),
                component: "main".to_string(),
                key_url: None,
            },
            "https://example.com/new".to_string(),
        )
        .unwrap();
        create_test_repo_file(&config, "update-repo", &updated_repo);

        // Second sync - should update
        let action = ConfigSync::sync_repository(&config, &db, "update-repo").unwrap();
        assert_eq!(action, SyncAction::Updated);

        // Verify URL was updated
        let repo_mgr = RepositoryManager::new(&db);
        let db_repo = repo_mgr.get_repository("update-repo").unwrap().unwrap();
        assert_eq!(db_repo.url, "https://example.com/new");
    }

    #[test]
    fn test_sync_repository_orphans_when_packages_exist() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);
        std::fs::create_dir_all(&config.repos_dir).unwrap();
        std::fs::create_dir_all(config.db_path.parent().unwrap()).unwrap();

        // Initialize database
        let db = Connection::open(&config.db_path).unwrap();
        SchemaManager::initialize(&db).unwrap();

        // Add repo directly to DB (no config file)
        let repo_mgr = RepositoryManager::new(&db);
        let repo = repo_mgr
            .add_repository(
                "orphan-candidate",
                "https://example.com/candidate",
                "deb",
                100,
                None,
            )
            .unwrap();

        // Add a package to the repo
        db.execute(
            "INSERT INTO packages (name, version, source_name, source_type, install_mode, install_path, slot, repository_id, status) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'installed')",
            params!["test-package", "1.0.0", "orphan-candidate", "native", "user", "/opt/test", "default", repo],
        ).unwrap();

        // Sync should mark as orphaned (not remove)
        let action = ConfigSync::sync_repository(&config, &db, "orphan-candidate").unwrap();
        assert_eq!(action, SyncAction::Orphaned);

        // Verify repo still exists but is orphaned
        let repo = repo_mgr.get_repository("orphan-candidate").unwrap();
        assert!(repo.is_some());
    }
}
