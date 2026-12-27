//! Application layer for ii package manager
//!
//! This module provides high-level application orchestration, including
//! initialization, state management, and workflow coordination.

use std::sync::{Arc, Mutex};

use rusqlite::Connection;

use crate::config::Config;
use crate::core::dal::sync::ConfigSync;
use crate::core::errors::{IiError, Result};
use crate::core::repository_service::RepositoryService;

pub mod appimage;
pub mod common;
pub mod cross;
pub mod flatpak;
pub mod git;
pub mod language;
pub mod native;
pub mod tar;
pub mod url;
pub mod workflow;

/// Application state containing all initialized resources
///
/// This struct holds the configuration, database connection, and services.
/// It is the central state object passed to CLI commands.
pub struct AppState {
    /// Application configuration
    pub config: Config,
    /// Shared database connection (wrapped for thread safety)
    /// Note: This is an Arc<Mutex<Connection>> to allow sharing across async boundaries
    db: Arc<Mutex<Connection>>,
    /// Repository service for high-level repository operations
    pub repository_service: RepositoryService,
}

impl AppState {
    /// Create a new AppState from its components
    fn new(config: Config, db: Arc<Mutex<Connection>>) -> Self {
        let repository_service = RepositoryService::new(Arc::clone(&db));
        Self {
            config,
            db,
            repository_service,
        }
    }

    /// Get a reference to the database connection
    ///
    /// Returns a MutexGuard that must be dropped when done
    pub fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.db.lock().unwrap()
    }

    /// Get a clone of the database Arc for sharing
    pub fn db_arc(&self) -> Arc<Mutex<Connection>> {
        Arc::clone(&self.db)
    }

    /// Execute a function with a database connection
    ///
    /// This is a convenience method that locks the database and executes
    /// the provided closure with a reference to the connection.
    pub fn with_db<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&Connection) -> R,
    {
        let guard = self.db.lock().unwrap();
        f(&guard)
    }
}

impl std::fmt::Debug for AppState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState")
            .field("config", &self.config)
            .field("db", &"<Arc<Mutex<Connection>>>")
            .finish()
    }
}

/// Initialize the application with the given configuration
///
/// This function performs the full initialization sequence:
/// 1. Loads `ii.conf` runtime settings
/// 2. Ensures all config directories exist
/// 3. Opens/creates the database at `config.db_path` via the connection factory
/// 4. Applies the current schema (inside the factory)
/// 5. Runs `ConfigSync::sync_all(&config, &db)` to sync config files to DB
/// 6. Returns `AppState` containing all initialized resources
///
/// # Arguments
/// * `config` - The application configuration
///
/// # Returns
/// * `Ok(AppState)` - The initialized application state
/// * `Err(IiError)` - If initialization fails
///
/// # Example
/// ```
/// use ii::config::Config;
/// use ii::app::initialize_app;
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # let temp = tempfile::tempdir()?;
/// # let root = temp.path().join("config");
/// # let cache = temp.path().join("cache");
/// # let data = temp.path().join("data");
/// let mut config = Config::new()?;
/// # config.root_dir = root.clone();
/// # config.repos_dir = root.join("repos.d");
/// # config.apps_dir = root.join("apps.d");
/// # config.system_dir = root.join("system.d");
/// # config.user_dir = root.join("user.d");
/// # config.cache_dir = cache.clone();
/// # config.cache.directory = Some(cache);
/// # config.keyrings_dir = root.join("keyrings");
/// # config.db_path = data.join("ii.db");
/// # config.log_path = root.join("ii.log");
/// # config.build_root = root.join("build");
/// # config.journal_dir = data.join("journal");
/// let app_state = initialize_app(config)?;
/// // Use app_state for CLI operations
/// # Ok(())
/// # }
/// ```
pub fn initialize_app(mut config: Config) -> Result<AppState> {
    tracing::info!("Initializing ii application");

    config.load_main_config()?;

    // Step 1: Ensure directories exist
    config.ensure_directories()?;
    crate::core::cache::CacheManager::new(config.cache_runtime_config())?;
    tracing::debug!("Config directories ensured");

    // Step 2: Open/create database
    let db_path = &config.db_path;
    tracing::info!("Opening database at {}", db_path.display());

    // Ensure parent directory exists
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(IiError::IoError)?;
    }

    let conn = crate::core::db::open(db_path)?;
    tracing::debug!("Database connection established and schema applied");

    // Step 4: Sync config files to database
    let sync_report = ConfigSync::sync_all(&config, &conn)?;
    if !sync_report.is_empty() {
        tracing::info!(
            "Config sync complete: {} added, {} updated, {} removed, {} orphaned",
            sync_report.added.len(),
            sync_report.updated.len(),
            sync_report.removed.len(),
            sync_report.orphaned.len()
        );
    } else {
        tracing::debug!("Config sync complete: no changes detected");
    }

    // Wrap connection in Arc<Mutex<>> for thread-safe sharing
    let db = Arc::new(Mutex::new(conn));

    // Step 5: Create AppState
    let app_state = AppState::new(config, db);
    tracing::info!("Application initialization complete");

    Ok(app_state)
}

/// Initialize a preview against a temporary snapshot of the selected database.
/// Configuration and installed paths are still read from the selected scope.
pub fn initialize_preview(mut config: Config, directory: &std::path::Path) -> Result<AppState> {
    config.load_main_config()?;
    let snapshot = directory.join("ii.db");
    if config.db_path.is_file() {
        let source = rusqlite::Connection::open_with_flags(
            &config.db_path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .map_err(IiError::DatabaseError)?;
        source
            .execute("VACUUM INTO ?1", [snapshot.to_string_lossy().as_ref()])
            .map_err(IiError::DatabaseError)?;
    }
    config.db_path = snapshot;
    let conn = crate::core::db::open(&config.db_path)?;
    ConfigSync::sync_all(&config, &conn)?;
    Ok(AppState::new(config, Arc::new(Mutex::new(conn))))
}

/// Initialize the application with an in-memory database for testing
///
/// This is useful for integration tests that need a full AppState
/// without persisting to disk.
#[cfg(test)]
pub fn initialize_app_in_memory(config: Config) -> Result<AppState> {
    tracing::info!("Initializing ii application with in-memory database");
    crate::core::cache::CacheManager::new(config.cache_runtime_config())?;

    // Create in-memory database (factory applies pragmas + current schema)
    let conn = crate::core::db::open_in_memory()?;
    tracing::debug!("In-memory database connection established and schema applied");

    // Sync config (will be empty since we don't create files)
    let _sync_report = ConfigSync::sync_all(&config, &conn)?;

    // Wrap connection in Arc<Mutex<>>
    let db = Arc::new(Mutex::new(conn));

    // Create AppState
    let app_state = AppState::new(config, db);
    tracing::info!("Application initialization complete (in-memory)");

    Ok(app_state)
}

/// Helper function to get AppState for CLI commands
///
/// This is a convenience wrapper that creates a default config and initializes
/// the application. It's suitable for CLI entry points.
///
/// # Returns
/// * `Ok(AppState)` - The initialized application state
/// * `Err(IiError)` - If initialization fails
pub fn get_app_state() -> Result<AppState> {
    let config = Config::new()?;
    initialize_app(config)
}

/// Helper function to get AppState with a specific config mode
///
/// # Arguments
/// * `mode` - The configuration mode (User or System)
///
/// # Returns
/// * `Ok(AppState)` - The initialized application state
/// * `Err(IiError)` - If initialization fails
pub fn get_app_state_with_mode(mode: crate::config::ConfigMode) -> Result<AppState> {
    let config = Config::with_mode(mode)?;
    initialize_app(config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ConfigMode, RepoConfig, RepoType};
    use crate::core::dal::repository::RepositoryManager;
    use tempfile::TempDir;

    #[test]
    fn preview_uses_a_separate_database() {
        let temp = TempDir::new().unwrap();
        let mut config = create_test_config(&temp);
        config.db_path = temp.path().join("source.db");
        let source = crate::core::db::open(&config.db_path).unwrap();
        source.execute_batch("CREATE TABLE preview_test (value TEXT); INSERT INTO preview_test VALUES ('original');").unwrap();
        drop(source);
        let preview = temp.path().join("preview");
        std::fs::create_dir(&preview).unwrap();
        let state = initialize_preview(config.clone(), &preview).unwrap();
        state
            .db()
            .execute("UPDATE preview_test SET value = 'changed'", [])
            .unwrap();
        let source = rusqlite::Connection::open_with_flags(
            &config.db_path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        let value: String = source
            .query_row("SELECT value FROM preview_test", [], |row| row.get(0))
            .unwrap();
        assert_eq!(value, "original");
    }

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
            output_style: crate::cli::output::OutputStyle::Polished,
            spinner_min_message_interval_ms: 500,
            dry_run: false,
            mode: ConfigMode::User,
            rate_limiter: std::sync::Arc::new(crate::infra::rate_limit::RateLimiter::new()),
            worker_user: "nobody".to_string(),
            max_cache_versions: 3,
            git_format_preference: None,
            policy: crate::config::PackagePolicy::default(),
            verification: Default::default(),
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
    fn test_initialize_app_creates_database() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);

        // Initialize app
        let app_state = initialize_app(config.clone()).unwrap();

        // Verify database was created
        assert!(config.db_path.exists());

        // Verify we can access the database through AppState
        let db = app_state.db();
        // Just verify tables exist by querying packages
        let count: i64 = db
            .query_row("SELECT COUNT(*) FROM packages", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn test_initialize_app_syncs_repos() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);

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

        // Initialize app
        let app_state = initialize_app(config).unwrap();

        // Verify repo was synced to database using RepositoryManager
        let db = app_state.db();
        let repo_mgr = RepositoryManager::new(&db);
        let repos = repo_mgr.list_repositories().unwrap();
        assert_eq!(repos.len(), 1);
        assert_eq!(repos[0].name, "test-repo");
        assert_eq!(repos[0].url, "https://example.com/repo");
    }

    #[test]
    fn test_initialize_app_in_memory() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);

        // Initialize app with in-memory database
        let app_state = initialize_app_in_memory(config).unwrap();

        // Verify we can access the database
        let db = app_state.db();
        let repo_mgr = RepositoryManager::new(&db);
        let repos = repo_mgr.list_repositories().unwrap();
        assert!(repos.is_empty());

        // Verify database is in-memory (no file created)
        assert!(!app_state.config.db_path.exists());
    }

    #[test]
    fn test_app_state_with_db_method() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);

        let app_state = initialize_app(config).unwrap();

        // Test with_db method
        let count = app_state.with_db(|db| {
            db.query_row("SELECT COUNT(*) FROM packages", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap()
        });
        assert_eq!(count, 0);
    }

    #[test]
    fn test_app_state_config_access() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);
        let config_clone = config.clone();

        let app_state = initialize_app(config).unwrap();

        // Verify config is accessible
        assert_eq!(app_state.config.db_path, config_clone.db_path);
        assert_eq!(app_state.config.mode, config_clone.mode);
    }

    #[test]
    fn test_initialize_app_multiple_times() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);

        // First initialization
        let app_state1 = initialize_app(config.clone()).unwrap();
        let db1 = app_state1.db();
        let repo_mgr1 = RepositoryManager::new(&db1);
        let repos1 = repo_mgr1.list_repositories().unwrap();
        assert!(repos1.is_empty());
        drop(db1); // Release lock before next init

        // Add a repo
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

        // Second initialization should pick up the new repo
        let app_state2 = initialize_app(config).unwrap();
        let db2 = app_state2.db();
        let repo_mgr2 = RepositoryManager::new(&db2);
        let repos2 = repo_mgr2.list_repositories().unwrap();
        assert_eq!(repos2.len(), 1);
        assert_eq!(repos2[0].name, "test-repo");
    }

    #[test]
    fn test_initialize_app_preserves_existing_data() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);

        // Create initial repo
        let repo = RepoConfig::new(
            "existing-repo".to_string(),
            RepoType::Deb {
                dist: "jammy".to_string(),
                component: "main".to_string(),
                key_url: None,
            },
            "https://example.com/existing".to_string(),
        )
        .unwrap();
        create_test_repo_file(&config, "existing-repo", &repo);

        // First initialization
        let _app_state1 = initialize_app(config.clone()).unwrap();

        // Second initialization should preserve the repo
        let app_state2 = initialize_app(config).unwrap();
        let db = app_state2.db();
        let repo_mgr = RepositoryManager::new(&db);
        let repos = repo_mgr.list_repositories().unwrap();
        assert_eq!(repos.len(), 1);
        assert_eq!(repos[0].name, "existing-repo");
    }

    #[test]
    fn test_app_state_db_arc() {
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);

        let app_state = initialize_app(config).unwrap();

        // Get a clone of the Arc
        let db_arc = app_state.db_arc();

        // Verify we can use it
        let db = db_arc.lock().unwrap();
        let count: i64 = db
            .query_row("SELECT COUNT(*) FROM packages", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }
}
