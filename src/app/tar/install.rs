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
use crate::cli::render::non_native::{
    phase, print_install_operation, print_install_result, InstallOperation, OpPhase,
};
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
    let mut repo_url = String::new();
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
                repo_url = repo_config.url.clone();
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

    // ── 3. Determine install paths ───────────────────────────────────────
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

    // Path policy: fail before backup/extract if destination is banned
    config.policy.check_path(&install_dir)?;

    let mode = if is_root { "system" } else { "user" };
    print_install_operation(
        &out,
        &InstallOperation::new("tar", package_name)
            .version(pkg_info.version.clone())
            .source(format!("tar:{}", found_repo_name))
            .slot(slot_name)
            .target(install_dir.display().to_string())
            .asset(pkg_info.filename.clone())
            .mode(mode)
            .dry_run(config.dry_run()),
    );

    // ── 4. Download tarball ──────────────────────────────────────────────
    let downloads_dir = crate::core::cache::CacheManager::new(config.cache_runtime_config())
        .map(|m| m.downloads_path())
        .unwrap_or_else(|_| config.cache_dir.join("downloads"));

    std::fs::create_dir_all(&downloads_dir)?;

    crate::infra::verification::validate_asset_name(&pkg_info.filename)?;
    let checksum = config
        .verification
        .expected(&pkg_info.url, pkg_info.sha256.clone())?;
    let download_path = downloads_dir.join(&pkg_info.filename);

    if !download_path.exists() {
        phase(&out, OpPhase::Downloading, Some(&pkg_info.filename));
        let mut downloader = crate::infra::download::Downloader::new()
            .with_rate_limiter(config.rate_limiter.clone());
        crate::infra::verification::download(
            &mut downloader,
            &pkg_info.url,
            &download_path,
            checksum.as_deref(),
        )
        .await?;
    }

    let pin = crate::infra::verification::verify_download_from(
        config,
        &repo_url,
        &pkg_info.url,
        &download_path,
        false,
    )
    .await?;
    let provenance = crate::infra::verification::Provenance::from_file(
        &download_path,
        checksum.as_deref(),
        pin,
    )?;

    // ── 5. Backup existing installation (if any) ─────────────────────────
    let backup_dir = install_dir.with_extension("backup");
    let had_existing = install_dir.exists();

    if had_existing {
        phase(&out, OpPhase::Cleaning, Some("backing up existing install"));
        if backup_dir.exists() {
            std::fs::remove_dir_all(&backup_dir)?;
        }
        std::fs::rename(&install_dir, &backup_dir)?;
    }

    // ── 6. Extract to install dir ────────────────────────────────────────
    phase(
        &out,
        OpPhase::Extracting,
        Some(&install_dir.display().to_string()),
    );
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
    // Only prompts when the binary exists and permissions are incorrect.
    let _ = crate::app::common::sandbox_fix::detect_and_prompt_sandbox_fix(
        &install_dir,
        prompt_behavior,
    );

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

    phase(
        &out,
        OpPhase::Linking,
        Some(&format!("launcher -> {}", launcher_path.display())),
    );
    git_install::create_symlink(&executable, &launcher_path)?;

    // ── 10. Create desktop entry (optional, for GUI apps) ──────────────────
    let is_likely_gui = crate::app::cross::helpers::is_likely_gui_app(package_name, None);
    phase(&out, OpPhase::Desktop, None);
    let desktop_entry_path = crate::app::common::desktop::maybe_create_desktop_entry(
        package_name,
        Some(slot_name),
        is_root,
        &launcher_path,
        create_desktop,
        is_likely_gui || create_desktop == Some(true),
        prompt_behavior,
    )?;

    // ── 11. Clean up backup (on success) ─────────────────────────────────
    if had_existing && backup_dir.exists() {
        let _ = std::fs::remove_dir_all(&backup_dir);
    }

    // ── 12. Record in history ────────────────────────────────────────────
    phase(&out, OpPhase::Recording, None);
    let details = OperationDetails::tar(
        &pkg_info.url,
        Some(install_dir.to_string_lossy().to_string()),
        Some(launcher_path.to_string_lossy().to_string()),
        desktop_entry_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string()),
        Vec::new(), // extracted_files - could be populated if needed
    );

    let operation = history.record_install_cross(
        crate::core::history::Action::Install,
        package_name,
        PackageSource::Tar,
        Some(slot_name),
        Some(&pkg_info.version),
        Some(details),
    )?;
    history.record_verification(operation, &provenance)?;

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

    print_install_result(&out, package_name, Some(&pkg_info.version), Some("tar"));

    // Scan extract tree for shipped systemd units (no PM inventory for tar:)
    crate::app::common::service_detect::notify_if_service_required_from_tree(
        package_name,
        &install_dir,
        prompt_behavior,
        &out,
    );

    tracing::info!("Tar package installation complete: {}", package_name);
    Ok(())
}
