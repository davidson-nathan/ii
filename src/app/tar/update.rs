//! Tar package update module
//!
//! Handles updating tarball-installed packages independently from the cross-distro
//! updater. Tar packages are their own package type (like git or cross) and deserve
//! a dedicated update flow with proper messaging and chrome-sandbox handling.

use std::path::Path;

use crate::backends::tarball::TarballHandler;
use crate::cli::output::Output;
use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::dal::repository::RepositoryManager;
use crate::core::errors::{IiError, Result};
use crate::core::history::{compare_versions, History, VersionCompare};
use crate::core::models::package_info::PackageInfo;
use crate::infra::progress::Spinner;

use super::common::{
    estimate_extracted_size, extract_with_progress, repo_to_config, tar_launcher_bin_dir,
    tar_spinner_options,
};

/// List all installed tar packages from the database
pub fn list_installed_tar_packages(
    history: &History,
) -> Result<Vec<crate::core::history::PackageInfo>> {
    use crate::core::dal::PackageRepository;

    let pkg_repo = PackageRepository::new(&history.db);
    let packages = pkg_repo.list_packages(Some("installed"), Some("tar"), None, None)?;

    let mut result = Vec::new();
    for pkg in packages {
        let install_date_ts = pkg.installed_at.timestamp().to_string();
        result.push(crate::core::history::PackageInfo {
            id: pkg.id,
            name: pkg.name,
            version: pkg.version,
            repo_name: pkg.source_name.clone(),
            install_mode: "binary".to_string(),
            install_date: install_date_ts,
            last_checked: None,
            latest_available: None,
            install_dir: Some(pkg.install_path.clone()),
            launcher_path: None,
            desktop_entry_path: None,
            source: "tar".to_string(),
            slot: pkg.slot.clone(),
        });
    }

    Ok(result)
}

/// Update a single tar-installed package.
///
/// This is the primary entry point called from the workflow update handler.
/// It mirrors the structure of `git::update_git_package`: a self-contained
/// function that handles the full lifecycle:
///
/// 1. Read installed package metadata from history
/// 2. Look up the source repository
/// 3. Check for a newer version
/// 4. Download → extract to temp → backup old → install new → cleanup
/// 5. Fix chrome-sandbox permissions (with user-visible message)
/// 6. Refresh launcher symlink and desktop entry
/// 7. Update history database
pub async fn update_tar_package(
    config: &Config,
    history: &mut History,
    installed_pkg: &crate::core::history::PackageInfo,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let out = Output::new();
    let package_name = &installed_pkg.name;

    // ── 1. Resolve the repository the package came from ──────────────
    let repo_mgr = RepositoryManager::new(&history.db);
    let repo_info = repo_mgr
        .get_by_name(&installed_pkg.repo_name)
        .ok()
        .flatten();

    let repo = match repo_info {
        Some(r) if r.enabled => r,
        _ => {
            return Err(IiError::InvalidOperation(format!(
                "Repository '{}' for package '{}' is not available or disabled",
                installed_pkg.repo_name, package_name
            )));
        }
    };

    // Convert Repository to RepoConfig
    let repo_config = repo_to_config(&repo)?;

    // ── 2. Search the repository for the latest version ──────────────
    let check_spinner = Spinner::start_with_options("Checking...", tar_spinner_options());

    let tarball_handler = TarballHandler;
    let latest = tarball_handler
        .find_package(&repo_config, &repo.name, package_name)
        .await?
        .ok_or_else(|| {
            check_spinner.clear();
            IiError::PackageOperationFailed(format!(
                "Package '{}' not found in repository '{}'",
                package_name, repo.name
            ))
        })?;

    check_spinner.clear();

    // ── 3. Compare versions ──────────────────────────────────────────
    let comparison = compare_versions(&installed_pkg.version, &latest.version);
    if comparison != VersionCompare::Greater {
        out.info(format!(
            "{} is up to date ({})",
            package_name, installed_pkg.version
        ));
        return Ok(());
    }

    out.info(format!(
        "Updating {} from {} to {}",
        package_name, installed_pkg.version, latest.version
    ));

    // ── 4. Perform the tarball update ────────────────────────────────
    perform_tarball_update(config, &latest, prompt_behavior).await?;

    // ── 5. Update history database ───────────────────────────────────
    history.update_package_version(package_name, &installed_pkg.slot, &latest.version)?;
    history.record_update(
        package_name,
        Some(&format!("{} -> {}", installed_pkg.version, latest.version)),
    )?;

    out.success(format!("Updated {} to {}", package_name, latest.version));

    Ok(())
}

/// Reinstall a tar package (same version, forced re-extraction).
///
/// Used by the `--overwrite` flag. Downloads and re-extracts the package
/// without requiring a version change. The `slot` argument scopes the
/// version write to the specific installed slot so re-installing one
/// slot does not corrupt the version recorded for any other slot
/// sharing the same package name.
pub async fn reinstall_tar_package(
    config: &Config,
    history: &mut History,
    package_name: &str,
    slot: &str,
    pkg_info: &PackageInfo,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    perform_tarball_update(config, pkg_info, prompt_behavior).await?;
    history.update_package_version(package_name, slot, &pkg_info.version)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Internal implementation
// ---------------------------------------------------------------------------

/// Download, extract, and atomically swap the tarball package.
///
/// This is the "engine" that does the heavy lifting. It is intentionally
/// kept as a private function so the public API surface stays small.
async fn perform_tarball_update(
    config: &Config,
    pkg_info: &PackageInfo,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let is_root = crate::security::Security::is_root();

    // ── Resolve paths ────────────────────────────────────────────────
    let install_root = if is_root {
        std::path::PathBuf::from("/opt/ii/apps")
    } else {
        dirs::data_local_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("~/.local/share"))
            .join("ii/apps")
    };

    let install_dir = install_root.join(&pkg_info.name);
    let temp_extract_dir = install_dir.with_extension("tmp");

    // ================================================================
    // STEP 1: Download
    // ================================================================
    let downloads_dir = crate::core::cache::CacheManager::new(config.cache_runtime_config())
        .map(|m| m.downloads_path())
        .unwrap_or_else(|_| config.cache_dir.clone());

    let download_path = downloads_dir.join(&pkg_info.filename);

    if !download_path.exists() {
        std::fs::create_dir_all(&downloads_dir)?;
        let mut downloader = crate::infra::download::Downloader::new()
            .with_rate_limiter(config.rate_limiter.clone());
        downloader
            .download_with_progress(&pkg_info.url, &download_path)
            .await?;
    }

    // ================================================================
    // STEP 2: Extract to temporary location
    // ================================================================
    if temp_extract_dir.exists() {
        std::fs::remove_dir_all(&temp_extract_dir)?;
    }
    std::fs::create_dir_all(&temp_extract_dir)?;

    let estimated_size = estimate_extracted_size(&download_path, &pkg_info.filename);

    extract_with_progress(&download_path, &temp_extract_dir, estimated_size).map_err(|e| {
        let _ = std::fs::remove_dir_all(&temp_extract_dir);
        e
    })?;

    // ================================================================
    // STEP 3: Backup current version
    // ================================================================
    let backup_dir = if install_dir.exists() {
        let backup = install_dir.with_extension("old");
        if backup.exists() {
            std::fs::remove_dir_all(&backup)?;
        }
        std::fs::rename(&install_dir, &backup)?;
        Some(backup)
    } else {
        None
    };

    // ================================================================
    // STEP 4: Install new version (atomic rename)
    // ================================================================
    let install_result = install_new_version(
        &temp_extract_dir,
        &install_dir,
        &pkg_info.name,
        is_root,
        backup_dir.as_ref(),
        prompt_behavior,
    );

    // ================================================================
    // STEP 5: Handle result
    // ================================================================
    match install_result {
        Ok(()) => {
            // Clean up backup
            if let Some(ref backup) = backup_dir {
                let _ = std::fs::remove_dir_all(backup);
            }

            // Clean up temp dir if it somehow still exists
            if temp_extract_dir.exists() {
                let _ = std::fs::remove_dir_all(&temp_extract_dir);
            }

            Ok(())
        }
        Err(e) => {
            let out = crate::cli::output::Output::new();
            out.error(format!("{}", e));
            if let Some(backup) = backup_dir {
                if install_dir.exists() {
                    let _ = std::fs::remove_dir_all(&install_dir);
                }
                if let Err(restore_err) = std::fs::rename(&backup, &install_dir) {
                    out.error(format!("failed to restore backup: {}", restore_err));
                    return Err(e);
                }
            }

            if temp_extract_dir.exists() {
                let _ = std::fs::remove_dir_all(&temp_extract_dir);
            }

            Err(e)
        }
    }
}

/// Move extracted files into place, fix sandbox, create symlink + desktop entry.
fn install_new_version(
    temp_extract_dir: &Path,
    install_dir: &Path,
    package_name: &str,
    is_root: bool,
    backup_dir: Option<&std::path::PathBuf>,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    use crate::app::git::install as git_install;

    // Atomic rename
    std::fs::rename(temp_extract_dir, install_dir).map_err(IiError::IoError)?;

    // ── Detect and prompt to fix chrome-sandbox (Electron / Chromium apps) ──
    // Only prompts when the binary exists and permissions are incorrect.
    let _ = crate::app::common::sandbox_fix::detect_and_prompt_sandbox_fix(
        install_dir,
        prompt_behavior,
    );

    // ── Find executable ──────────────────────────────────────
    let executable =
        git_install::find_executable(install_dir, package_name, None).ok_or_else(|| {
            // Restore backup on failure
            if let Some(backup) = backup_dir {
                let _ = std::fs::remove_dir_all(install_dir);
                let _ = std::fs::rename(backup, install_dir);
            }
            IiError::PackageOperationFailed("No executable found".to_string())
        })?;

    // ── Create launcher symlink ──────────────────────────────────
    let bin_dir = tar_launcher_bin_dir(is_root)?;
    std::fs::create_dir_all(&bin_dir)?;

    let launcher_path = bin_dir.join(package_name);

    // Remove old symlink if it exists
    if launcher_path.exists() || launcher_path.symlink_metadata().is_ok() {
        let _ = std::fs::remove_file(&launcher_path);
    }

    git_install::create_symlink(&executable, &launcher_path)?;

    // ── Create / refresh desktop entry ───────────────────────
    // Refresh if one already exists (user opted in during install).
    // Otherwise offer creation for GUI packages (honors prompt_behavior).
    use crate::app::common::desktop;

    let desktop_dir = desktop::managed_applications_dir(is_root)?;
    std::fs::create_dir_all(&desktop_dir).map_err(IiError::IoError)?;
    let desktop_path = desktop_dir.join(desktop::entry_filename(package_name, None));

    // Also check legacy system path used by older installs
    let legacy_path = std::path::PathBuf::from(desktop::SYSTEM_APPLICATIONS_DIR)
        .join(desktop::entry_filename(package_name, None));

    if desktop_path.exists() {
        desktop::write_desktop_entry(package_name, &desktop_path, &launcher_path, None)?;
    } else if legacy_path.exists() {
        desktop::write_desktop_entry(package_name, &legacy_path, &launcher_path, None)?;
    } else {
        let is_likely_gui = crate::app::cross::helpers::is_likely_gui_app(package_name, None);
        let _ = desktop::maybe_create_desktop_entry(
            package_name,
            None,
            is_root,
            &launcher_path,
            None,
            is_likely_gui,
            prompt_behavior,
        )?;
    }

    // Scan extract tree for shipped systemd units after update
    let out = crate::cli::output::Output::new();
    crate::app::common::service_detect::notify_if_service_required_from_tree(
        package_name,
        install_dir,
        prompt_behavior,
        &out,
    );

    Ok(())
}
