//! Purge command handler

use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Purge packages (remove including configuration files)
pub async fn cmd_purge(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    all_slots: bool,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    crate::app::workflow::purge(config, history, packages, all_slots, prompt_behavior).await
}
