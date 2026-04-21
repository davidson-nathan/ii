use crate::cli::output::Output;
use crate::cli::prompts::{Prompt, PromptBehavior};
use crate::config::Config;
use crate::core::cache::CacheManager;
use crate::core::errors::Result;

/// Check cache size against auto-cleanup threshold and run cleanup when needed.
pub fn check_auto_cleanup(config: &Config, prompt_behavior: PromptBehavior) -> Result<()> {
    let manager = CacheManager::new(config.cache_runtime_config())?;
    let stats = manager.get_stats()?;

    if stats.total_bytes <= config.cache.auto_cleanup_threshold {
        return Ok(());
    }

    let out = Output::new();
    if config.cache.auto_cleanup {
        let cleaned = manager.clean_expired()?;
        tracing::info!(
            "Cache exceeded threshold ({} > {}), auto-cleaned {} files ({})",
            stats.total_bytes,
            config.cache.auto_cleanup_threshold,
            cleaned.files_removed,
            human_size(cleaned.bytes_freed)
        );
        if cleaned.files_removed > 0 {
            out.info(format!(
                "Auto-cleaned cache: removed {} files ({} freed)",
                cleaned.files_removed,
                human_size(cleaned.bytes_freed)
            ));
        }
        return Ok(());
    }

    out.section_header("Cache cleanup recommended");
    out.print(format!(
        "Cache size: {} (threshold: {})",
        human_size(stats.total_bytes),
        human_size(config.cache.auto_cleanup_threshold)
    ));

    let proceed = Prompt::new("Run expired cache cleanup now?")
        .default_yes()
        .ask(prompt_behavior.auto_yes, prompt_behavior.no_confirm)?;

    if proceed {
        let cleaned = manager.clean_expired()?;
        out.success(format!(
            "Cleanup complete: removed {} files ({} freed)",
            cleaned.files_removed,
            human_size(cleaned.bytes_freed)
        ));
    }

    Ok(())
}

pub fn human_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;

    let value = bytes as f64;
    if value >= TB {
        format!("{:.1} TiB", value / TB)
    } else if value >= GB {
        format!("{:.1} GiB", value / GB)
    } else if value >= MB {
        format!("{:.1} MiB", value / MB)
    } else if value >= KB {
        format!("{:.1} KiB", value / KB)
    } else {
        format!("{} B", bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::human_size;

    #[test]
    fn human_size_formats_expected_units() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(1024), "1.0 KiB");
        assert_eq!(human_size(1024 * 1024), "1.0 MiB");
    }
}
