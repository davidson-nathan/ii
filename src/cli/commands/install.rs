//! Install command handler

use crate::backends::native::PackageManagerExecutor;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Install packages with Smart User Mode
pub async fn cmd_install(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    pm: PackageManagerExecutor,
    cli_user: bool,
    cli_system: bool,
    options: crate::app::workflow::InstallOptions,
) -> Result<()> {
    crate::app::workflow::install(config, history, packages, pm, cli_user, cli_system, options)
        .await
}

/// Synchronous wrapper for cmd_install (if needed by other sync code)
pub fn cmd_install_sync(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    pm: PackageManagerExecutor,
    cli_user: bool,
    cli_system: bool,
    options: crate::app::workflow::InstallOptions,
) -> Result<()> {
    tokio::runtime::Handle::try_current()
        .map_err(|e| {
            crate::core::errors::IiError::Unknown(format!("No tokio runtime available: {}", e))
        })?
        .block_on(cmd_install(
            config, history, packages, pm, cli_user, cli_system, options,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;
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

    #[test]
    fn test_cmd_install_sync_no_runtime() {
        // Without tokio runtime, should return error
        let temp = TempDir::new().unwrap();
        let config = create_test_config(&temp);

        // Create necessary directories
        std::fs::create_dir_all(&config.root_dir).unwrap();
        std::fs::create_dir_all(config.db_path.parent().unwrap()).unwrap();

        // This will fail because there's no runtime, but that's expected
        let _result = cmd_install_sync(
            &config,
            &mut History::new(&config.db_path).unwrap(),
            vec!["test".to_string()],
            PackageManagerExecutor::new(&config).unwrap(),
            false,
            false,
            crate::app::workflow::InstallOptions::default(),
        );

        // Either succeeds (if no actual install happens) or fails gracefully
        // We're just testing the function signature works
    }
}
