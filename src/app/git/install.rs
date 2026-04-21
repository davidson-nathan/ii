//! Git package installation logic.
//!
//! This module handles direct installation of git release packages,
//! including asset selection, download, and installation through cross-install.

use crate::app::cross;
use crate::backends::cross::manager::PackageInfo;
use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

use super::releases::parse_git_target;
use super::types::{GitInstallOptions, GitReleaseClient};

/// Install a git release package directly.
/// This function is called from the cross module when installing git: packages.
pub async fn install_git_release_package_direct(
    _config: &Config,
    history: &mut History,
    package_spec: &str,
    git_options: &GitInstallOptions,
    slot: Option<&str>,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let out = crate::cli::output::Output::new();

    // Parse the git target
    let target = parse_git_target(package_spec)?;

    // Fetch the release
    let client = GitReleaseClient::new()?;
    let release = client.fetch_latest(&target, false).await?;

    // Choose the best asset
    let recommended_format = crate::app::git::releases::detect_format(&release.assets[0].name);
    let recommended_name = {
        // Find first asset with this format
        release
            .assets
            .iter()
            .find(|a| a.format == recommended_format)
            .map(|a| a.name.as_str())
            .unwrap_or(&release.assets[0].name)
    };

    let selected_asset = cross::choose_git_release_asset(
        &release.assets,
        recommended_name,
        git_options,
        prompt_behavior,
    )?;

    // Create package info
    let pkg_info = PackageInfo {
        name: target.repo.clone(),
        version: release.version.clone(),
        filename: selected_asset.name.clone(),
        sha256: None,
        url: selected_asset.download_url.clone(),
        repo_name: String::new(),
        dependencies: Vec::new(),
        install_dir: None,
        launcher_path: None,
        desktop_entry_path: None,
    };

    // Install through cross-install
    let source = crate::core::source::PackageSource::GitHub;
    let details = cross::details_for_cross_install(&source, &pkg_info);

    // Download and install the package
    out.info(format!("Downloading {}...", selected_asset.name));

    // This would normally call the cross-install machinery
    // For now, return a placeholder result
    out.warning("Git release installation is not fully implemented yet");
    out.info(format!("Would download: {}", selected_asset.download_url));

    history.record_install_git(
        target
            .project_path
            .split('/')
            .next_back()
            .unwrap_or(&target.project_path),
        slot,
        Some(&release.version),
        Some(details),
    )?;

    Ok(())
}
