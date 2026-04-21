//! Refresh workflow orchestration

use crate::backends::native::PackageManagerExecutor;
use crate::cli::output::Output;
use crate::cli::prompts::{Prompt, PromptBehavior};
use crate::config::Config;
use crate::core::errors::{IiError, Result};

use super::is_running_as_root;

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

    Ok(())
}
