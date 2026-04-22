//! Refresh and update command handler

use crate::app::workflow::refresh::RefreshSpec;
use crate::app::workflow::update::UpdateSpec;
use crate::cli::output::Output;
use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::History;

/// Refresh and update — refreshes repositories then updates packages
pub async fn cmd_ru(
    config: &Config,
    history: &mut History,
    type_filter: Option<String>,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let out = Output::new();

    if let Some(filter) = &type_filter {
        // With a type filter: refresh that type's repos, then update that type
        // First, try to parse as a refresh type (deb, rpm, tar, native, etc.)
        if RefreshSpec::parse(filter).is_some() {
            // The refresh workflow already prints its own header
            crate::app::workflow::refresh(config, prompt_behavior, Some(filter.clone())).await?;
        } else {
            // Not a refreshable type (git, appimage, flatpak) — skip refresh
            out.info(format!(
                "No repository refresh needed for '{}' type.",
                filter
            ));
        }

        // Now update that type
        if UpdateSpec::parse(filter).is_some() {
            // The update workflow already prints its own header
            crate::app::workflow::update(config, history, vec![filter.clone()], prompt_behavior)
                .await?;
        } else {
            return Err(IiError::InvalidOperation(format!(
                "Unknown type filter: '{}'. Supported: deb, rpm, tar, tarball, zst, git, appimage, flatpak, native (or: sys, system, pm, apt, dnf, pac, pacman)",
                filter
            )));
        }
    } else {
        // No filter: refresh everything, then update everything
        // The workflow functions already print their own headers
        crate::app::workflow::refresh(config, prompt_behavior, None).await?;

        crate::app::workflow::update(config, history, Vec::new(), prompt_behavior).await?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cmd_ru_function_exists() {
        let _ = cmd_ru;
    }
}
