//! Remove command handler

use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Remove packages
pub async fn cmd_remove(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    all_slots: bool,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    crate::app::workflow::remove(config, history, packages, all_slots, prompt_behavior).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cmd_remove_function_exists() {
        let _ = cmd_remove;
    }
}
