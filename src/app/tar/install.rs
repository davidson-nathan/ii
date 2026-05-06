//! Tar package installation public API
//!
//! This module provides the high-level public API for installing tar packages,
//! routing from CLI workflow to the appropriate tar installer components.

use std::path::PathBuf;

use super::common::{
    estimate_extracted_size, extract_with_progress, repo_to_config, tar_launcher_bin_dir,
    tar_spinner_options,
};
use crate::app::git::install as git_install;
use crate::backends::tarball::TarballHandler;
use crate::cli::output::Output;
use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::dal::repository::RepositoryManager;
use crate::core::errors::{IiError, Result};
use crate::core::history::History;
use crate::core::history::OperationDetails;
use crate::core::models::package_info::PackageInfo;
use crate::core::source::PackageSource;
use crate::infra::progress::Spinner;
use crate::security::Security;

/// Install a tar package from CLI specification (e.g., "tar:package-name")
///
/// # Arguments
/// * `config` - Application configuration
/// * `history` - History tracker for recording the installation
/// * `package_spec` - Package specification (e.g., "tar:my-app" or "tar:my-app@1.22")
/// * `slot` - Optional slot name for slot-based installation
/// * `prompt_behavior` - Prompt behavior for user interaction
/// * `create_desktop` - Desktop file creation preference: None=ask, Some(true)=always, Some(false)=never
///
/// # Returns
/// * `Result<()>` - Success or error
pub async fn install(
    config: &Config,
    history: &mut History,
    package_spec: &str,
    slot: Option<&str>,
    prompt_behavior: PromptBehavior,
    create_desktop: Option<bool>,
) -> Result<()> {
    let out = Output::new();

    // ── 1. Parse package spec ────────────────────────────────────────────
    // Strip both "tar:" and "tarball:" prefixes correctly
    let spec = package_spec
        .strip_prefix("tar:")
        .or_else(|| package_spec.strip_prefix("tarball:"))
        .unwrap_or(package_spec);

    // Parse slot from spec if provided (e.g., "go@1.22")
    let (package_name, spec_slot) = if let Some(at_pos) = spec.find('@') {
        (&spec[..at_pos], Some(&spec[at_pos + 1..]))
    } else {
        (spec, None)
    };

    // Use explicit slot parameter, or slot from spec, or default
    let slot_name = slot.or(spec_slot).unwrap_or("default");

    tracing::info!(
        "Installing tar package: {} in slot '{}'",
        package_name,
        slot_name
    );
    if slot_name != "default" {
        out.info(format!(
            "Installing '{}' into slot '{}'",
            package_name, slot_name
        ));
    }

    // ── 2. Find package in repositories ─────────────────────────────────
    let repo_mgr = RepositoryManager::new(&history.db);
    let repos = repo_mgr.list_enabled_repositories()?;

    if repos.is_empty() {
        return Err(IiError::PackageOperationFailed(
            "No tar repositories enabled.\n\nPossible solutions:\n\
             1. Add a repository: ii repo add tarball <name> <url> --archive-type tar.gz\n\
             2. Sync repositories: ii repo sync\n\
             3. Enable repository: ii repo enable <name>"
                .to_string(),
        ));
    }

    let search_spinner = Spinner::start_with_options("Searching...", tar_spinner_options());

    let tarball_handler = TarballHandler;
    let mut pkg_info: Option<PackageInfo> = None;
    let mut found_repo_name: String = String::new();

    for repo in repos {
        // Skip non-tarball repos silently
        if repo.repo_type != "tarball" {
            continue;
        }

        // Convert Repository to RepoConfig
        let repo_config = match repo_to_config(&repo) {
            Ok(config) => config,
            Err(_e) => {
                continue;
            }
        };

        match tarball_handler
            .find_package(&repo_config, &repo.name, package_name)
            .await
        {
            Ok(Some(info)) => {
                pkg_info = Some(info);
                found_repo_name = repo.name.clone();
                break;
            }
            Ok(None) => continue,
            Err(_e) => {
                continue;
            }
        }
    }

    let pkg_info = pkg_info.ok_or_else(|| {
        search_spinner.clear();
        IiError::PackageOperationFailed(format!(
            "Package '{}' not found in any enabled repository",
            package_name
        ))
    })?;

    search_spinner.clear();

    // ── 3. Download tarball ──────────────────────────────────────────────
    let downloads_dir = crate::core::cache::CacheManager::new(config.cache_runtime_config())
        .map(|m| m.downloads_path())
        .unwrap_or_else(|_| config.cache_dir.join("downloads"));

    std::fs::create_dir_all(&downloads_dir)?;

    let download_path = downloads_dir.join(&pkg_info.filename);

    if !download_path.exists() {
        out.info(format!("Downloading {}...", pkg_info.filename));
        let mut downloader = crate::infra::download::Downloader::new()
            .with_rate_limiter(config.rate_limiter.clone());
        downloader
            .download_with_progress(&pkg_info.url, &download_path)
            .await?;
    }

    // ── 4. Determine install paths ───────────────────────────────────────
    let is_root = Security::is_root();

    let install_root = if is_root {
        PathBuf::from("/opt/ii/apps")
    } else {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("~/.local/share"))
            .join("ii/apps")
    };

    let install_dir = if slot_name == "default" {
        install_root.join(package_name)
    } else {
        install_root.join(format!("{}-{}", package_name, slot_name))
    };

    // ── 5. Backup existing installation (if any) ─────────────────────────
    let backup_dir = install_dir.with_extension("backup");
    let had_existing = install_dir.exists();

    if had_existing {
        println!("==> Backing up existing installation...");
        if backup_dir.exists() {
            std::fs::remove_dir_all(&backup_dir)?;
        }
        std::fs::rename(&install_dir, &backup_dir)?;
    }

    // ── 6. Extract to install dir ────────────────────────────────────────
    println!("==> Extracting package to {}...", install_dir.display());
    std::fs::create_dir_all(&install_dir)?;

    let estimated_size = estimate_extracted_size(&download_path, &pkg_info.filename);

    if let Err(e) = extract_with_progress(&download_path, &install_dir, estimated_size) {
        // Restore backup on failure
        if had_existing {
            let _ = std::fs::remove_dir_all(&install_dir);
            let _ = std::fs::rename(&backup_dir, &install_dir);
        }
        return Err(e);
    }

    // ── 7. Fix sandbox permissions ───────────────────────────────────────
    // Detect chrome-sandbox in Electron/Chromium apps and prompt to fix.
    // Default is YES because without this fix, Electron apps crash.
    use crate::app::common::sandbox_fix;
    if let Some(sandbox_path) = sandbox_fix::find_sandbox_binary(&install_dir) {
        match sandbox_fix::check_sandbox_permissions(&sandbox_path) {
            Ok(true) => {
                // Permissions need fixing — show interactive prompt
                use crate::cli::prompts::Prompt;
                let is_root = Security::is_root();
                let prompt_msg = if is_root {
                    "Fix chrome-sandbox permissions? (chmod 4755)".to_string()
                } else {
                    "Fix chrome-sandbox permissions? (requires sudo)".to_string()
                };
                let prompt = Prompt::new(prompt_msg).default_yes();

                let should_fix =
                    prompt.ask(prompt_behavior.auto_yes, prompt_behavior.no_confirm)?;
                if should_fix {
                    match sandbox_fix::fix_sandbox_permissions(&sandbox_path) {
                        Ok(()) => {
                            // Silently fixed
                        }
                        Err(e) => {
                            out.warning(format!("Could not fix sandbox: {}", e));
                        }
                    }
                } else {
                    out.warning("Sandbox not fixed — app may crash on startup");
                }
            }
            Ok(false) => {
                // Permissions already correct
            }
            Err(e) => {
                out.warning(format!("Could not check sandbox: {}", e));
            }
        }
    }

    // ── 8. Find executable ────────────────────────────────────────────────
    let executable =
        git_install::find_executable(&install_dir, package_name, None).ok_or_else(|| {
            // Restore backup on failure
            if had_existing {
                let _ = std::fs::remove_dir_all(&install_dir);
                let _ = std::fs::rename(&backup_dir, &install_dir);
            }
            IiError::PackageOperationFailed(format!(
                "No executable found in package '{}'",
                package_name
            ))
        })?;

    // ── 9. Create launcher symlink ────────────────────────────────────────
    let bin_dir = tar_launcher_bin_dir(is_root)?;
    std::fs::create_dir_all(&bin_dir)?;

    let launcher_path = if slot_name == "default" {
        bin_dir.join(package_name)
    } else {
        bin_dir.join(format!("{}-{}", package_name, slot_name))
    };

    // Remove old symlink if it exists
    if launcher_path.exists() || launcher_path.symlink_metadata().is_ok() {
        let _ = std::fs::remove_file(&launcher_path);
    }

    git_install::create_symlink(&executable, &launcher_path)?;

    // ── 10. Create desktop entry (optional, for GUI apps) ──────────────────
    let desktop_entry_path = match create_desktop {
        Some(true) => {
            // User explicitly requested desktop file creation
            let desktop_dir = if is_root {
                PathBuf::from("/usr/share/applications")
            } else {
                dirs::data_dir()
                    .unwrap_or_else(|| PathBuf::from("~/.local/share"))
                    .join("applications")
            };
            std::fs::create_dir_all(&desktop_dir)?;
            let desktop_path = desktop_dir.join(format!("{}.desktop", package_name));
            let _ =
                git_install::write_desktop_entry(package_name, &desktop_path, &launcher_path, None);
            Some(desktop_path)
        }
        Some(false) => {
            // User explicitly requested no desktop file
            None
        }
        None => {
            // Ask user interactively
            let should_create =
                crate::app::cross::helpers::prompt_for_desktop_creation(package_name, true)?;
            if should_create {
                let desktop_dir = if is_root {
                    PathBuf::from("/usr/share/applications")
                } else {
                    dirs::data_dir()
                        .unwrap_or_else(|| PathBuf::from("~/.local/share"))
                        .join("applications")
                };
                std::fs::create_dir_all(&desktop_dir)?;
                let desktop_path = desktop_dir.join(format!("{}.desktop", package_name));
                let _ = git_install::write_desktop_entry(
                    package_name,
                    &desktop_path,
                    &launcher_path,
                    None,
                );
                Some(desktop_path)
            } else {
                None
            }
        }
    };

    // ── 11. Clean up backup (on success) ─────────────────────────────────
    if had_existing && backup_dir.exists() {
        let _ = std::fs::remove_dir_all(&backup_dir);
    }

    // ── 12. Record in history ────────────────────────────────────────────
    let details = OperationDetails::tar(
        &pkg_info.url,
        Some(install_dir.to_string_lossy().to_string()),
        Some(launcher_path.to_string_lossy().to_string()),
        desktop_entry_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string()),
        Vec::new(), // extracted_files - could be populated if needed
    );

    history.record_install_cross(
        crate::core::history::Action::Install,
        package_name,
        PackageSource::Tar,
        Some(slot_name),
        Some(&pkg_info.version),
        Some(details),
    )?;

    history.record_package(
        &found_repo_name,
        package_name,
        &pkg_info.version,
        "archive",
        Some(install_dir.to_string_lossy().as_ref()),
        Some(launcher_path.to_string_lossy().as_ref()),
        desktop_entry_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .as_deref(),
        "tar",
        slot_name,
    )?;

    out.success(format!("Installed {} {}", package_name, pkg_info.version));

    tracing::info!("Tar package installation complete: {}", package_name);
    Ok(())
}
