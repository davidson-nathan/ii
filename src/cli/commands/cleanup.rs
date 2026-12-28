//! Cache cleanup command handler

use crate::app::common::cleanup::human_size;
use crate::cli::output::Output;
use crate::cli::prompts::{Prompt, PromptBehavior};
use crate::config::Config;
use crate::core::cache::{CacheManager, CleanupStats};
use crate::core::errors::{IiError, Result};

pub fn cmd_cleanup(
    config: &Config,
    all: bool,
    expired: bool,
    full: bool,
    downloads: bool,
    git: bool,
    repo: bool,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    if all && (expired || full || downloads || git || repo) {
        return Err(IiError::InvalidOperation(
            "--all cannot be combined with --expired, --full or cache-target flags".to_string(),
        ));
    }
    if full && (expired || !(downloads || git || repo)) {
        return Err(IiError::InvalidOperation(
            "--full requires a cache category and cannot be combined with --expired".into(),
        ));
    }

    if config.dry_run() {
        Output::new().info("Dry run: no cache entries removed.");
        return Ok(());
    }

    let manager = CacheManager::new(config.cache_runtime_config())?;
    let out = Output::new();

    out.section_header("Cleaning cache...");
    let stats = manager.get_stats()?;
    render_stats(&out, &stats);

    if !all && !full && !expired && !downloads && !git && !repo {
        return interactive_cleanup(&manager, &out, prompt_behavior);
    }

    let expired = expired || (!all && !full);
    let categories = if all {
        "downloads, Git metadata, and repository metadata".to_string()
    } else if !downloads && !git && !repo {
        "all cache categories".to_string()
    } else {
        [
            (downloads, "downloads"),
            (git, "Git metadata"),
            (repo, "repository metadata"),
        ]
        .into_iter()
        .filter_map(|(selected, name)| selected.then_some(name))
        .collect::<Vec<_>>()
        .join(", ")
    };
    out.info(format!(
        "Cleanup scope: {} entries in {}.",
        if expired { "expired" } else { "all" },
        categories
    ));
    if !expired
        && !Prompt::new("Remove all entries in the selected cache scope?")
            .default_no()
            .ask_behavior(prompt_behavior)?
    {
        out.info("Cleanup canceled.");
        return Ok(());
    }

    let cleaned = run_cleanup_mode(&manager, all, expired, downloads, git, repo, &out)?;
    render_cleanup_summary(&out, cleaned);

    Ok(())
}

fn interactive_cleanup(
    manager: &CacheManager,
    out: &Output,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let expired = manager.get_expired_stats()?;

    out.blank();
    out.section_header("Expired cache items");
    out.print(format!(
        "Downloads:     {} files ({})",
        expired.downloads.files,
        human_size(expired.downloads.bytes)
    ));
    out.print(format!(
        "Git metadata:  {} files ({})",
        expired.git_metadata.files,
        human_size(expired.git_metadata.bytes)
    ));
    out.print(format!(
        "Repo metadata: {} files ({})",
        expired.repo_metadata.files,
        human_size(expired.repo_metadata.bytes)
    ));
    out.print(format!(
        "Total expired: {} files ({})",
        expired.total_files,
        human_size(expired.total_bytes)
    ));

    if expired.total_files == 0 {
        out.info("No expired cache entries to clean.");
        return Ok(());
    }

    let proceed = Prompt::new("Proceed with cleanup?")
        .default_yes()
        .ask_behavior(prompt_behavior)?;

    if !proceed {
        out.info("Cleanup canceled.");
        return Ok(());
    }

    let cleaned = manager.clean_expired()?;
    render_cleanup_summary(out, cleaned);

    Ok(())
}

fn run_cleanup_mode(
    manager: &CacheManager,
    all: bool,
    expired: bool,
    downloads: bool,
    git: bool,
    repo: bool,
    out: &Output,
) -> Result<CleanupStats> {
    if all {
        out.section_header("Cleaning all cache entries");
        return manager.clean_all();
    }

    if !downloads && !git && !repo {
        if expired {
            out.section_header("Cleaning expired cache entries");
            return manager.clean_expired();
        }
        return Ok(CleanupStats::default());
    }

    let mut cleaned = CleanupStats::default();

    if downloads {
        out.section_header("Cleaning download cache");
        let stats = if expired {
            manager.clean_expired_downloads()?
        } else {
            manager.clean_downloads()?
        };
        cleaned = cleaned + stats;
    }

    if git {
        out.section_header("Cleaning git metadata cache");
        let stats = if expired {
            manager.clean_expired_git_metadata()?
        } else {
            manager.clean_git_metadata()?
        };
        cleaned = cleaned + stats;
    }

    if repo {
        out.section_header("Cleaning repository metadata cache");
        let stats = if expired {
            manager.clean_expired_repo_metadata()?
        } else {
            manager.clean_repo_metadata()?
        };
        cleaned = cleaned + stats;
    }

    Ok(cleaned)
}

fn render_stats(out: &Output, stats: &crate::core::cache::CacheStats) {
    out.blank();
    out.section_header("Cache statistics");
    out.key_value("Location", stats.base_path.display().to_string());
    out.print(format!(
        "Downloads:     {} files ({})",
        stats.downloads.files,
        human_size(stats.downloads.bytes)
    ));
    out.print(format!(
        "Git metadata:  {} files ({})",
        stats.git_metadata.files,
        human_size(stats.git_metadata.bytes)
    ));
    out.print(format!(
        "Repo metadata: {} files ({})",
        stats.repo_metadata.files,
        human_size(stats.repo_metadata.bytes)
    ));
    out.print(format!(
        "Total:         {} files ({})",
        stats.total_files,
        human_size(stats.total_bytes)
    ));
}

fn render_cleanup_summary(out: &Output, cleaned: CleanupStats) {
    out.blank();
    out.section_header("Cleanup complete");
    out.key_value("Removed files", cleaned.files_removed.to_string());
    out.print(format!(
        "Freed space:   {}",
        human_size(cleaned.bytes_freed)
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_cleanup_requires_confirmation() {
        let temp = tempfile::tempdir().unwrap();
        let cache_dir = temp.path().join("cache");
        std::fs::create_dir_all(cache_dir.join("downloads")).unwrap();
        let file = cache_dir.join("downloads").join("artifact");
        std::fs::write(&file, b"test").unwrap();
        let mut config = Config {
            cache_dir: cache_dir.clone(),
            ..Default::default()
        };
        config.cache.directory = Some(cache_dir);
        assert!(cmd_cleanup(
            &config,
            false,
            false,
            true,
            true,
            false,
            false,
            PromptBehavior::from_cli(false, true)
        )
        .is_err());
        assert!(file.exists());
        cmd_cleanup(
            &config,
            false,
            false,
            true,
            true,
            false,
            false,
            PromptBehavior::from_cli(true, true),
        )
        .unwrap();
        assert!(!file.exists());
    }

    #[test]
    fn selecting_a_category_only_removes_expired_entries_by_default() {
        let temp = tempfile::tempdir().unwrap();
        let cache_dir = temp.path().join("cache");
        std::fs::create_dir_all(cache_dir.join("downloads")).unwrap();
        let file = cache_dir.join("downloads").join("recent");
        std::fs::write(&file, b"test").unwrap();
        let mut config = Config {
            cache_dir: cache_dir.clone(),
            ..Default::default()
        };
        config.cache.directory = Some(cache_dir);
        cmd_cleanup(
            &config,
            false,
            false,
            false,
            true,
            false,
            false,
            PromptBehavior::from_cli(false, true),
        )
        .unwrap();
        assert!(file.exists());
    }

    #[test]
    fn cleanup_rejects_conflicting_modes() {
        let temp = tempfile::tempdir().unwrap();
        let cache_dir = temp.path().join("cache");
        let config = Config {
            cache_dir: cache_dir.clone(),
            cache: crate::core::cache::CacheConfig {
                directory: Some(cache_dir),
                ..crate::core::cache::CacheConfig::default()
            },
            ..Config::default()
        };

        let result = cmd_cleanup(
            &config,
            true,
            false,
            false,
            true,
            false,
            false,
            PromptBehavior::new(false, true),
        );

        assert!(result.is_err());
    }
}
