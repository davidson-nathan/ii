//! Update command handler

use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Update packages, optionally refreshing metadata first.
pub async fn cmd_update(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    refresh_first: bool,
    all: bool,
    check_only: bool,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    if refresh_first {
        let type_filter = if packages.len() == 1 {
            Some(packages[0].clone())
        } else {
            None
        };
        crate::app::workflow::refresh(config, prompt_behavior, type_filter).await?;
    }

    if check_only {
        // Check path is read-only discovery via check_source_group (no dry_run
        // toggle). Native results reflect the last refresh unless --refresh ran.
        tracing::info!("Update check requested for {:?}", packages);
    }

    crate::app::workflow::update(
        config,
        history,
        packages,
        all,
        check_only,
        refresh_first,
        prompt_behavior,
    )
    .await
}
