//! Tar package update module
//!
//! Handles updating tarball-installed packages independently from the cross-distro
//! updater. Tar packages are their own package type (like git or cross) and deserve
//! a dedicated update flow with proper messaging and chrome-sandbox handling.

use std::path::Path;
use std::sync::Arc;

use crate::backends::cross::manager::{PackageInfo as RepoPackageInfo, RepoManager};
use crate::config::Config;
use crate::core::dal::repository::RepositoryManager;
use crate::core::errors::{IiError, Result};
use crate::core::history::{compare_versions, History, PackageInfo, VersionCompare};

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
    installed_pkg: &PackageInfo,
) -> Result<()> {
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

    // ── 2. Search the repository for the latest version ──────────────
    println!("==> Checking for updates...");

    let cross_repo_mgr = RepoManager::new(Arc::new(config.clone()));
    let latest = cross_repo_mgr
        .search_repo(&repo, package_name)
        .await?
        .ok_or_else(|| {
            IiError::PackageOperationFailed(format!(
                "Package '{}' not found in repository '{}'",
                package_name, repo.name
            ))
        })?;

    // ── 3. Compare versions ──────────────────────────────────────────
    let comparison = compare_versions(&installed_pkg.version, &latest.version);
    if comparison != VersionCompare::Greater {
        println!(
            "==> '{}' is already up to date ({})",
            package_name, installed_pkg.version
        );
        return Ok(());
    }

    println!(
        "==> Update available: {} {} → {}",
        package_name, installed_pkg.version, latest.version
    );

    // ── 4. Perform the tarball update ────────────────────────────────
    perform_tarball_update(config, &latest).await?;

    // ── 5. Update history database ───────────────────────────────────
    history.update_package_version(package_name, &latest.version)?;
    history.record_update(
        package_name,
        Some(&format!("{} -> {}", installed_pkg.version, latest.version)),
    )?;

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
    pkg_info: &RepoPackageInfo,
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
async fn perform_tarball_update(config: &Config, pkg_info: &RepoPackageInfo) -> Result<()> {
    use crate::app::git::install as git_install;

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
        println!("==> Downloading source...");
        let mut downloader = crate::infra::download::Downloader::new()
            .with_rate_limiter(config.rate_limiter.clone());
        downloader
            .download_with_progress(&pkg_info.url, &download_path)
            .await?;
    }

    // ================================================================
    // STEP 2 — Extract to temporary location
    // ================================================================
    println!("==> Extracting package to temporary location...");

    if temp_extract_dir.exists() {
        std::fs::remove_dir_all(&temp_extract_dir)?;
    }
    std::fs::create_dir_all(&temp_extract_dir)?;

    git_install::extract_archive(&download_path, &temp_extract_dir).map_err(|e| {
        let _ = std::fs::remove_dir_all(&temp_extract_dir);
        e
    })?;

    // ================================================================
    // STEP 3 — Backup current version
    // ================================================================
    println!("==> Backing up current version...");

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
    println!("==> Installing new version...");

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
                println!("==> Cleaning up backup...");
                let _ = std::fs::remove_dir_all(backup);
            }

            // Clean up temp dir if it somehow still exists
            if temp_extract_dir.exists() {
                let _ = std::fs::remove_dir_all(&temp_extract_dir);
            }

            println!("==> Successfully updated {}", pkg_info.name);
            Ok(())
        }
        Err(e) => {
            eprintln!("error: Installation failed: {}", e);
            println!("==> Restoring previous version...");

            if let Some(backup) = backup_dir {
                if install_dir.exists() {
                    let _ = std::fs::remove_dir_all(&install_dir);
                }
                if let Err(restore_err) = std::fs::rename(&backup, &install_dir) {
                    eprintln!("error: Failed to restore backup: {}", restore_err);
                    return Err(e);
                }
                println!("==> Backup restored successfully");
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

    // ── Fix chrome-sandbox (Electron / Chromium apps) ────────────────
    let sandbox_names = [
        "chrome-sandbox",
        "chrome-sandbox-bin",
        "chromium-sandbox",
        "google-chrome-sandbox",
    ];

    if let Some(sandbox_path) = find_sandbox_recursive(install_dir, &sandbox_names, 3) {
        println!(
            "==> Fixing chrome-sandbox permissions: {}",
            sandbox_path.display()
        );
        if let Ok(metadata) = std::fs::metadata(&sandbox_path) {
            let mut perms = metadata.permissions();
            use std::os::unix::fs::PermissionsExt;
            perms.set_mode(0o4755);
            std::fs::set_permissions(&sandbox_path, perms).map_err(IiError::IoError)?;
            println!("    Set mode 4755 (setuid + rwxr-xr-x)");
        }
    }

    // ── Find executable ──────────────────────────────────────────────
    let executable =
        git_install::find_executable(install_dir, package_name, None).ok_or_else(|| {
            // Restore backup
            if let Some(backup) = backup_dir {
                let _ = std::fs::remove_dir_all(install_dir);
                let _ = std::fs::rename(backup, install_dir);
            }
            IiError::PackageOperationFailed("No executable found".to_string())
        })?;

    println!("    Found executable: {}", executable.display());

    // ── Create launcher symlink ──────────────────────────────────────
    let bin_dir = if is_root {
        std::path::PathBuf::from("/usr/local/bin")
    } else {
        dirs::executable_dir().unwrap_or_else(|| std::path::PathBuf::from("~/.local/bin"))
    };
    std::fs::create_dir_all(&bin_dir)?;

    let launcher_path = bin_dir.join(package_name);

    // Remove old symlink if it exists
    if launcher_path.exists() || launcher_path.symlink_metadata().is_ok() {
        let _ = std::fs::remove_file(&launcher_path);
    }

    git_install::create_symlink(&executable, &launcher_path)?;

    println!(
        "    Created launcher: {} -> {}",
        launcher_path.display(),
        executable.display()
    );

    // ── Create desktop entry ─────────────────────────────────────────
    let desktop_dir = if is_root {
        std::path::PathBuf::from("/usr/share/applications")
    } else {
        dirs::data_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("~/.local/share"))
            .join("applications")
    };
    std::fs::create_dir_all(&desktop_dir)?;

    let desktop_path = desktop_dir.join(format!("{}.desktop", package_name));
    match git_install::write_desktop_entry(package_name, &desktop_path, &launcher_path) {
        Ok(()) => println!("    Created desktop entry: {}", desktop_path.display()),
        Err(e) => println!("    Warning: could not create desktop entry: {}", e),
    }

    Ok(())
}

/// Recursively search for a sandbox binary inside a directory.
fn find_sandbox_recursive(dir: &Path, names: &[&str], depth: usize) -> Option<std::path::PathBuf> {
    if depth == 0 {
        return None;
    }

    // Check directly in this directory first
    for name in names {
        let path = dir.join(name);
        if path.exists() {
            return Some(path);
        }
    }

    // Recurse into subdirectories
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_sandbox_recursive(&path, names, depth - 1) {
                return Some(found);
            }
        }
    }

    None
}
