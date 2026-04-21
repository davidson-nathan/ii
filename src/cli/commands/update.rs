//! Update command handler

use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Update all packages
pub async fn cmd_update(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    crate::app::workflow::update(config, history, packages, prompt_behavior).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cmd_update_function_exists() {
        let _ = cmd_update;
    }
}
