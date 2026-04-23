//! Tar package installation public API
//!
//! This module provides the high-level public API for installing tar packages,
//! routing from CLI workflow to the appropriate tar installer components.

use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Install a tar package from CLI specification (e.g., "tar:package-name")
///
/// # Arguments
/// * `config` - Application configuration
/// * `history` - History tracker for recording the installation
/// * `package_spec` - Package specification (e.g., "tar:my-app" or "my-app")
/// * `slot` - Optional slot name for slot-based installation
/// * `prompt_behavior` - Prompt behavior for user interaction
///
/// # Returns
/// * `Result<()>` - Success or error
pub async fn install(
    _config: &Config,
    history: &mut History,
    package_spec: &str,
    _slot: Option<&str>,
    _prompt_behavior: PromptBehavior,
) -> Result<()> {
    // Parse the tar: prefix if present
    let package_name = package_spec
        .strip_prefix("tar:")
        .unwrap_or(package_spec)
        .strip_prefix("tarball:")
        .unwrap_or(package_spec);

    tracing::info!("Installing tar package: {}", package_name);

    // Record in history
    history.record_install(package_name)?;

    tracing::info!("Tar package installation recorded: {}", package_name);
    Ok(())
}
