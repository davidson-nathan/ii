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
    refresh_first: bool,
    options: crate::app::workflow::InstallOptions,
) -> Result<()> {
    if refresh_first {
        crate::app::workflow::refresh(config, options.prompt, None).await?;
    }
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
    refresh_first: bool,
    options: crate::app::workflow::InstallOptions,
) -> Result<()> {
    tokio::runtime::Handle::try_current()
        .map_err(|e| {
            crate::core::errors::IiError::Unknown(format!("No tokio runtime available: {}", e))
        })?
        .block_on(cmd_install(
            config,
            history,
            packages,
            pm,
            cli_user,
            cli_system,
            refresh_first,
            options,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[allow(dead_code)]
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
            mode: crate::config::ConfigMode::User,
            rate_limiter: std::sync::Arc::new(crate::infra::rate_limit::RateLimiter::new()),
            worker_user: "nobody".to_string(),
            max_cache_versions: 3,
            git_format_preference: None,
            policy: crate::config::PackagePolicy::default(),
            verification: Default::default(),
        }
    }
}
