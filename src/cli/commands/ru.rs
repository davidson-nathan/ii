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
        if let Some(refresh_spec) = RefreshSpec::parse(filter) {
            out.section_header(&format!(
                "Refreshing {} repositories...",
                refresh_type_label(&refresh_spec.kind)
            ));
            crate::app::workflow::refresh(config, prompt_behavior, Some(filter.clone())).await?;
        } else {
            // Not a refreshable type (git, appimage, flatpak) — skip refresh
            out.info(format!(
                "No repository refresh needed for '{}' type.",
                filter
            ));
        }

        // Now update that type
        if let Some(update_spec) = UpdateSpec::parse(filter) {
            out.section_header(&format!(
                "Updating {} packages...",
                update_type_label(&update_spec.kind)
            ));
            crate::app::workflow::update(
                config,
                history,
                vec![filter.clone()],
                prompt_behavior,
            )
            .await?;
        } else {
            return Err(IiError::InvalidOperation(format!(
                "Unknown type filter: '{}'. Supported: deb, rpm, tar, tarball, zst, git, appimage, flatpak, native (or: sys, system, pm, apt, dnf, pac, pacman)",
                filter
            )));
        }
    } else {
        // No filter: refresh everything, then update everything
        out.section_header("Refreshing all repositories...");
        crate::app::workflow::refresh(config, prompt_behavior, None).await?;

        out.section_header("Updating all packages...");
        crate::app::workflow::update(config, history, Vec::new(), prompt_behavior).await?;
    }

    Ok(())
}

fn refresh_type_label(kind: &crate::app::workflow::refresh::RefreshKind) -> &'static str {
    match kind {
        crate::app::workflow::refresh::RefreshKind::Native => "native",
        crate::app::workflow::refresh::RefreshKind::CrossDeb => "DEB",
        crate::app::workflow::refresh::RefreshKind::CrossRpm => "RPM",
        crate::app::workflow::refresh::RefreshKind::CrossTar => "tarball",
        crate::app::workflow::refresh::RefreshKind::CrossZst => "zst",
    }
}

fn update_type_label(kind: &crate::app::workflow::update::UpdateKind) -> &'static str {
    match kind {
        crate::app::workflow::update::UpdateKind::Native => "native",
        crate::app::workflow::update::UpdateKind::Git => "git",
        crate::app::workflow::update::UpdateKind::CrossDeb => "DEB",
        crate::app::workflow::update::UpdateKind::CrossRpm => "RPM",
        crate::app::workflow::update::UpdateKind::CrossTar => "tarball",
        crate::app::workflow::update::UpdateKind::CrossZst => "zst",
        crate::app::workflow::update::UpdateKind::AppImage => "AppImage",
        crate::app::workflow::update::UpdateKind::Flatpak => "Flatpak",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cmd_ru_function_exists() {
        let _ = cmd_ru;
    }
}
