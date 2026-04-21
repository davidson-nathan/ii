//! Refresh workflow orchestration and output formatting.

use crate::app::common::refresher::CrossRefresher;
use crate::backends::native::PackageManagerExecutor;
use crate::cli::output::Output;
use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;
use std::sync::Arc;

// ---- Output formatting types ----

#[derive(Debug, Clone, Default)]
pub struct RefreshRepositoryStatus {
    pub name: String,
    pub refreshed: bool,
    pub cached: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct RefreshSummary {
    pub total: usize,
    pub refreshed: usize,
    pub cached: usize,
    pub errors: usize,
}

pub struct RefreshOutput {
    output: Output,
}

impl RefreshOutput {
    pub fn new() -> Self {
        Self {
            output: Output::new(),
        }
    }

    pub fn show_repository_refresh(&self, repo_name: &str) {
        self.output
            .section_header(&format!("Refreshing repository: {}", repo_name));
    }

    pub fn show_progress(
        &self,
        repo_name: &str,
        downloaded: u64,
        total: u64,
        speed: Option<&str>,
        eta: Option<&str>,
    ) {
        self.output
            .progress_line(repo_name, downloaded, total, speed, eta);
    }

    pub fn show_status(&self, status: &RefreshRepositoryStatus) {
        if let Some(error) = &status.error {
            self.output
                .error(format!("{} ... FAILED: {}", status.name, error));
            return;
        }

        if status.cached {
            self.output.print(format!("{} ... CACHED", status.name));
            return;
        }

        if status.refreshed {
            self.output.print(format!("{} ... OK", status.name));
            return;
        }

        self.output.warning(format!("{} ... SKIPPED", status.name));
    }

    pub fn show_summary(&self, summary: &RefreshSummary) {
        self.output.blank();
        self.output.section_header("Database refresh complete.");
        self.output
            .print(format!("Total repositories: {}", summary.total));
        self.output
            .print(format!("Updated:            {}", summary.refreshed));
        self.output
            .print(format!("Cached:             {}", summary.cached));
        self.output
            .print(format!("Errors:             {}", summary.errors));
    }
}

impl Default for RefreshOutput {
    fn default() -> Self {
        Self::new()
    }
}

// ---- Workflow ----

/// Refresh package manager cache workflow
///
/// Native package manager cache (pacman -Syy, apt update, etc.) requires root.
/// Cross-distro repository metadata refresh works without root.
/// Running `sudo ii refresh` is the recommended way to refresh everything.
pub async fn refresh(config: &Config, _prompt_behavior: PromptBehavior) -> Result<()> {
    let out = Output::new();

    let mut pm = PackageManagerExecutor::new(config)?.with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    tracing::info!("Refreshing package cache");
    out.section_header("Refreshing package cache...");

    match pm.refresh().await {
        Ok(_) => {
            tracing::info!("Successfully refreshed package cache");
            out.success("Successfully refreshed package cache");
        }
        Err(e) => {
            tracing::debug!("Failed to refresh: {}", e);
            // Don't show the error here - let it propagate so the raw pacman output is shown first
            return Err(e);
        }
    }

    let history = History::new(&config.db_path)?;
    history.init()?;
    let cross_refresher = CrossRefresher::new(Arc::new(config.clone()))?;
    let result = cross_refresher.refresh_all(&history).await?;
    if result.total > 0 {
        let output = RefreshOutput::new();
        for detail in &result.details {
            output.show_status(&RefreshRepositoryStatus {
                name: detail.repo_name.clone(),
                refreshed: detail.error.is_none() && !detail.cached,
                cached: detail.cached,
                error: detail.error.clone(),
            });
        }
        output.show_summary(&RefreshSummary {
            total: result.total,
            refreshed: result.refreshed,
            cached: result.cached,
            errors: result.errors,
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_summary_defaults_to_zero() {
        let summary = RefreshSummary::default();
        assert_eq!(summary.total, 0);
        assert_eq!(summary.refreshed, 0);
        assert_eq!(summary.cached, 0);
        assert_eq!(summary.errors, 0);
    }

    #[test]
    fn refresh_status_defaults_to_no_flags() {
        let status = RefreshRepositoryStatus::default();
        assert!(!status.refreshed);
        assert!(!status.cached);
        assert!(status.error.is_none());
    }
}
