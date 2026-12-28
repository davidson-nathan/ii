//! Refresh command handler

use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::Result;

/// Refresh package manager cache
pub async fn cmd_refresh(
    config: &Config,
    prompt_behavior: PromptBehavior,
    type_filter: Option<String>,
    additional: Vec<String>,
) -> Result<()> {
    if additional.is_empty() {
        return crate::app::workflow::refresh(config, prompt_behavior, type_filter).await;
    }
    let filters: Vec<_> = type_filter.into_iter().chain(additional).collect();
    for filter in &filters {
        if crate::app::workflow::refresh::RefreshSpec::parse(filter).is_none() {
            return Err(crate::core::errors::IiError::InvalidOperation(format!(
                "Unsupported refresh source '{filter}'. Supported sources are sys:, deb:, rpm:, zst:, and tar:."
            )));
        }
    }
    for filter in filters {
        crate::app::workflow::refresh(config, prompt_behavior, Some(filter)).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {}
