//! Test utilities for the ii crate.
//!
//! Shared helpers for unit, contract, and workflow tests. Prefer these over
//! ad-hoc temporary database setup in multi-module tests.

use std::path::{Path, PathBuf};

/// Execute a closure. Historical helper retained for call-site compatibility.
///
/// Prefer structuring tests so they do not print progress output, or redirect
/// at the call site. This function does not suppress stdout.
pub fn suppress_stdout<F>(f: F)
where
    F: FnOnce(),
{
    f();
}

/// Execute a closure and return its value. See [`suppress_stdout`].
pub fn suppress_stdout_return<T, F>(f: F) -> T
where
    F: FnOnce() -> T,
{
    f()
}

/// Create an isolated temporary directory for tests.
pub fn temp_test_dir() -> tempfile::TempDir {
    tempfile::TempDir::new().expect("create temp dir for test")
}

/// Open a temporary SQLite database initialized with the ii schema.
pub fn temp_initialized_db() -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = temp_test_dir();
    let path = dir.path().join("test.db");
    let conn = crate::core::db::open(&path).expect("open test db");
    (dir, conn)
}

/// Build a user-mode Config rooted under a temporary directory for isolation.
pub fn temp_config(base: &Path) -> crate::config::Config {
    use crate::cli::theme::ThemeName;
    use crate::config::{Config, ConfigMode};
    use crate::core::cache::CacheConfig as RuntimeCacheConfig;
    use crate::infra::loading_animations::LoadingAnimation;
    use crate::infra::progress::SpinnerTheme;

    let root = base.join("config");
    let cache = base.join("cache");
    let data = base.join("data");
    std::fs::create_dir_all(&root).ok();
    std::fs::create_dir_all(&cache).ok();
    std::fs::create_dir_all(&data).ok();
    std::fs::create_dir_all(root.join("repos.d")).ok();

    Config {
        root_dir: root.clone(),
        repos_dir: root.join("repos.d"),
        apps_dir: root.join("apps.d"),
        system_dir: root.join("system.d"),
        user_dir: root.join("user.d"),
        cache_dir: cache.clone(),
        cache: RuntimeCacheConfig {
            directory: Some(cache),
            ..RuntimeCacheConfig::default()
        },
        keyrings_dir: root.join("keyrings"),
        db_path: data.join("ii.db"),
        log_path: root.join("ii.log"),
        build_root: root.join("build"),
        journal_dir: data.join("journal"),
        loading_animation: LoadingAnimation::MovingDots,
        spinner_theme: SpinnerTheme::Ocean,
        theme: ThemeName::Default,
        output_style: crate::cli::output::OutputStyle::Polished,
        spinner_min_message_interval_ms: 500,
        dry_run: true,
        mode: ConfigMode::User,
        rate_limiter: std::sync::Arc::new(crate::infra::rate_limit::RateLimiter::new()),
        worker_user: "nobody".to_string(),
        max_cache_versions: 3,
        git_format_preference: None,
        policy: crate::config::PackagePolicy::default(),
        verification: Default::default(),
    }
}

/// Paths returned for documentation/debugging of isolated test environments.
#[derive(Debug, Clone)]
pub struct IsolatedPaths {
    pub config_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
}

pub fn isolated_paths(base: &Path) -> IsolatedPaths {
    IsolatedPaths {
        config_dir: base.join("config"),
        cache_dir: base.join("cache"),
        data_dir: base.join("data"),
        db_path: base.join("data").join("ii.db"),
    }
}
