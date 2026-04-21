//! Refresh workflow orchestration and output formatting.

use crate::app::common::refresher::CrossRefresher;
use crate::backends::native::PackageManagerExecutor;
use crate::cli::output::Output;
use crate::cli::prompts::{Prompt, PromptBehavior};
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::History;
use std::sync::Arc;

use super::is_running_as_root;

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
pub async fn refresh(config: &Config, prompt_behavior: PromptBehavior) -> Result<()> {
    let is_root = is_running_as_root();
    let out = Output::new();

    // Check if running as root and warn user
    if is_root {
        tracing::warn!("The 'refresh' command should NOT be run as root/sudo.");
        out.warning("The 'refresh' command should NOT be run as root/sudo.");
        out.warning("Running refresh as root is unnecessary and may cause issues.");
        let proceed = Prompt::new("Do you want to continue anyway?")
            .default_no()
            .ask(prompt_behavior.auto_yes, prompt_behavior.no_confirm)?;
        if !proceed {
            tracing::warn!("Refresh cancelled by user.");
            out.warning("Refresh cancelled by user.");
            return Err(IiError::PrivilegeError(
                "Refresh cancelled: Running as root is not recommended for refresh command"
                    .to_string(),
            ));
        }
    }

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
            tracing::error!("Failed to refresh: {}", e);
            out.error(format!("Failed to refresh: {}", e));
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
