//! Tar package update module
//!
//! Handles updating tarball-installed packages independently from the cross-distro
//! updater. Tar packages are their own package type (like git or cross) and deserve
//! a dedicated update flow with proper messaging and chrome-sandbox handling.

use std::path::Path;

use crate::backends::tarball::TarballHandler;
use crate::cli::output::Output;
use crate::config::Config;
use crate::core::dal::repository::RepositoryManager;
use crate::core::error_ext::DbResultExt;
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
    let mut stmt = history.db.prepare(
        "SELECT id, name, version, repo_name, install_mode, install_date, last_checked, latest_available, install_dir, launcher_path, desktop_entry_path, source, slot
         FROM installed_packages
         WHERE source = 'tar' OR source = 'tarball'
         ORDER BY name"
    ).to_db_result()?;

    let rows = stmt
        .query_map([], |row| {
            Ok(crate::core::history::PackageInfo {
                id: row.get(0)?,
                name: row.get(1)?,
                version: row.get(2)?,
                repo_name: row.get(3)?,
                install_mode: row.get(4)?,
                install_date: row.get(5)?,
                last_checked: row.get(6)?,
                latest_available: row.get(7)?,
                install_dir: row.get(8)?,
                launcher_path: row.get(9)?,
                desktop_entry_path: row.get(10)?,
                source: row.get(11)?,
                slot: row.get(12)?,
            })
        })
        .to_db_result()?;

    let mut packages = Vec::new();
    for row in rows {
        packages.push(row?);
    }

    Ok(packages)
}

/// Update a single tar-installed package.
///
/// This is the primary entry point called from the workflow update handler.
/// It mirrors the structure of `git::update_git_package` — a self-contained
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
    perform_tarball_update(config, &latest).await?;

    // ── 5. Update history database ───────────────────────────────────
    history.update_package_version(package_name, &latest.version)?;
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
/// without requiring a version change.
pub async fn reinstall_tar_package(
    config: &Config,
    history: &mut History,
    package_name: &str,
    pkg_info: &PackageInfo,
) -> Result<()> {
    perform_tarball_update(config, pkg_info).await?;
    history.update_package_version(package_name, &pkg_info.version)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Internal implementation
// ---------------------------------------------------------------------------

/// Download, extract, and atomically swap the tarball package.
///
/// This is the "engine" that does the heavy lifting. It is intentionally
/// kept as a private function so the public API surface stays small.
async fn perform_tarball_update(config: &Config, pkg_info: &PackageInfo) -> Result<()> {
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
    // STEP 1 — Download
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
    // STEP 2 — Extract to temporary location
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
    // STEP 3 — Backup current version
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
    // STEP 4 — Install new version (atomic rename)
    // ================================================================
    let install_result = install_new_version(
        &temp_extract_dir,
        &install_dir,
        &pkg_info.name,
        is_root,
        backup_dir.as_ref(),
    );

    // ================================================================
    // STEP 5 — Handle result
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
            eprintln!("error: {}", e);
            if let Some(backup) = backup_dir {
                if install_dir.exists() {
                    let _ = std::fs::remove_dir_all(&install_dir);
                }
                if let Err(restore_err) = std::fs::rename(&backup, &install_dir) {
                    eprintln!("error: failed to restore backup: {}", restore_err);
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
) -> Result<()> {
    use crate::app::git::install as git_install;

    // Atomic rename
    std::fs::rename(temp_extract_dir, install_dir).map_err(IiError::IoError)?;

    // ── Detect and prompt to fix chrome-sandbox (Electron / Chromium apps) ──
    // Default is YES because without this fix, Electron apps crash.
    use crate::app::common::sandbox_fix;
    if let Some(sandbox_path) = sandbox_fix::find_sandbox_binary(install_dir) {
        match sandbox_fix::check_sandbox_permissions(&sandbox_path) {
            Ok(true) => {
                // Permissions need fixing — show interactive prompt
                use crate::cli::prompts::Prompt;
                let prompt_msg = if crate::security::Security::is_root() {
                    "Fix chrome-sandbox permissions? (chmod 4755)".to_string()
                } else {
                    "Fix chrome-sandbox permissions? (requires sudo)".to_string()
                };
                let prompt = Prompt::new(prompt_msg).default_yes();

                let prompt_behavior = crate::cli::prompts::PromptBehavior::default();
                let should_fix =
                    prompt.ask(prompt_behavior.auto_yes, prompt_behavior.no_confirm)?;
                if should_fix {
                    match sandbox_fix::fix_sandbox_permissions(&sandbox_path) {
                        Ok(()) => {
                            // Silently fixed
                        }
                        Err(e) => {
                            eprintln!("warning: could not fix sandbox: {}", e);
                        }
                    }
                } else {
                    eprintln!("warning: Sandbox not fixed — app may crash");
                }
            }
            Ok(false) => {
                // Permissions already correct
            }
            Err(e) => {
                eprintln!("warning: could not check sandbox: {}", e);
            }
        }
    }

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

    // ── Create desktop entry ─────────────────────────────────
    // Only refresh if one already existed (user opted in during install).
    // Never create one silently for the first time during an update.
    let desktop_dir = if is_root {
        std::path::PathBuf::from("/usr/share/applications")
    } else {
        dirs::data_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("~/.local/share"))
            .join("applications")
    };
    std::fs::create_dir_all(&desktop_dir)?;

    let desktop_path = desktop_dir.join(format!("{}.desktop", package_name));

    if desktop_path.exists() {
        // Desktop entry already existed — refresh it in-place (user opted in)
        let _ = git_install::write_desktop_entry(package_name, &desktop_path, &launcher_path, None);
    } else {
        // No previous desktop entry — ask the user
        let should_create = crate::app::cross::helpers::prompt_for_desktop_creation(
            package_name,
            true,
        )?;
        if should_create {
            let _ = git_install::write_desktop_entry(package_name, &desktop_path, &launcher_path, None);
        }
    }

    Ok(())
}
