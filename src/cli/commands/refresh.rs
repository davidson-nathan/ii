//! Refresh command handler

use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::Result;

/// Refresh package manager cache
pub async fn cmd_refresh(config: &Config, prompt_behavior: PromptBehavior) -> Result<()> {
    crate::app::workflow::refresh(config, prompt_behavior).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cmd_refresh_function_exists() {
        let _ = cmd_refresh;
    }
}
