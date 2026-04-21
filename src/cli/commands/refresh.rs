//! Refresh command handler

use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::Result;

/// Refresh package manager cache
pub async fn cmd_refresh(
    config: &Config,
    prompt_behavior: PromptBehavior,
    type_filter: Option<String>,
) -> Result<()> {
    crate::app::workflow::refresh(config, prompt_behavior, type_filter).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cmd_refresh_function_exists() {
        let _ = cmd_refresh;
    }
}
