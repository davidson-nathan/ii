//! Git package installation logic.
//!
//! This module handles direct installation of git release packages.
//! It is a standalone install method, independent from tar/appimage/cross installs.
//! It shares common utilities (e.g. asset selection) but does NOT couple to other installers.

use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

use crate::cli::output::Output;
use crate::cli::prompts::PromptBehavior;
use crate::cli::render::non_native::{
    phase, print_install_operation, print_install_result, InstallOperation, OpPhase,
};
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::History;
use crate::security::Security;

use super::releases::parse_git_target;
use super::types::{AssetFormat, FormatSelector, GitInstallOptions, GitPlatform, GitReleaseClient};

/// Install a git release package directly from URL.
pub async fn install_git_release_package_direct(
    config: &Config,
    history: &mut History,
    package_spec: &str,
    git_options: &GitInstallOptions,
    slot: Option<&str>,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let out = Output::new();

    // Parse the git target
    phase(&out, OpPhase::Resolving, Some("git release target"));
    let target = parse_git_target(package_spec)?;

    // Fetch the release
    let client = GitReleaseClient::new()?;
    let release = if let Some(ref version) = git_options.version {
        client.fetch_version(&target, version).await?
    } else {
        client.fetch_latest(&target, git_options.prerelease).await?
    };

    // Derive package name from the repo
    let package_name = target
        .project_path
        .split('/')
        .next_back()
        .unwrap_or(&target.project_path)
        .to_string();
    let slot_name = slot.unwrap_or("default");
    let source_type = match target.platform {
        GitPlatform::GitHub => "git-github",
        GitPlatform::GitLab => "git-gitlab",
    };
    let source_label = match target.platform {
        GitPlatform::GitHub => format!("github:{}", target.project_path),
        GitPlatform::GitLab => format!("gitlab:{}", target.project_path),
    };
    let is_root = Security::is_root();
    let mode = if is_root { "system" } else { "user" };
    let install_root = if is_root {
        std::path::PathBuf::from("/opt/ii/apps")
    } else {
        dirs::data_local_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("~/.local/share"))
            .join("ii/apps")
    };
    let install_target = if slot_name == "default" {
        install_root.join(&package_name)
    } else {
        install_root.join(format!("{}-{}", package_name, slot_name))
    };

    // Choose the best asset for the current host/options.
    let selector = FormatSelector::from_options(git_options)?;
    let recommended = selector.select_best_format(&release.assets)?;
    let recommended_name = if recommended.format.is_supported_install_format() {
        &recommended.name
    } else {
        release
            .assets
            .iter()
            .find(|asset| asset.format.is_supported_install_format())
            .map(|asset| &asset.name)
            .ok_or_else(|| {
                IiError::PackageOperationFailed(format!(
                    "No supported installable release assets found. Supported formats: {}",
                    AssetFormat::supported_install_formats_display()
                ))
            })?
    };

    let selected_asset = crate::app::cross::choose_git_release_asset(
        &release.assets,
        recommended_name,
        git_options,
        prompt_behavior,
    )?;

    if !selected_asset.format.is_supported_install_format() {
        return Err(IiError::UnsupportedOperation(format!(
            "Unsupported asset format for '{}'. Supported formats: {}",
            selected_asset.name,
            AssetFormat::supported_install_formats_display()
        )));
    }

    let asset_label = if selected_asset.size > 0 {
        format!(
            "{} ({})",
            selected_asset.name,
            crate::infra::progress::formatter::format_size(selected_asset.size)
        )
    } else {
        selected_asset.name.clone()
    };

    print_install_operation(
        &out,
        &InstallOperation::new("git", &package_name)
            .version(release.version.clone())
            .source(source_label)
            .slot(slot_name)
            .target(install_target.display().to_string())
            .asset(asset_label)
            .mode(mode)
            .dry_run(config.dry_run()),
    );

    phase(&out, OpPhase::Downloading, Some(&selected_asset.name));

    // Download the asset
    let downloads_dir = config.cache_dir.join("downloads");
    std::fs::create_dir_all(&downloads_dir)?;

    let download_path = downloads_dir.join(&selected_asset.name);
    let mut downloader =
        crate::infra::download::Downloader::new().with_rate_limiter(config.rate_limiter.clone());
    downloader
        .download_with_progress(&selected_asset.download_url, &download_path)
        .await?;

    // Install based on asset format (each is its own independent path)
    match selected_asset.format {
        AssetFormat::TarGz
        | AssetFormat::TarXz
        | AssetFormat::TarBz2
        | AssetFormat::TarZst
        | AssetFormat::Zip => {
            install_git_tarball(
                config,
                history,
                &package_name,
                &release.version,
                &download_path,
                slot_name,
                git_options,
                &target.original_url,
                source_type,
                &selected_asset.name,
                &format!("{:?}", selected_asset.format),
                prompt_behavior,
            )
            .await?;
        }
        AssetFormat::Deb => {
            install_git_deb(
                config,
                history,
                &package_name,
                &release.version,
                &download_path,
                slot_name,
                &target.original_url,
                source_type,
                &selected_asset.name,
                git_options,
                prompt_behavior,
            )
            .await?;
        }
        AssetFormat::Rpm => {
            install_git_rpm(
                config,
                history,
                &package_name,
                &release.version,
                &download_path,
                slot_name,
                &target.original_url,
                source_type,
                &selected_asset.name,
                git_options,
                prompt_behavior,
            )
            .await?;
        }
        AssetFormat::AppImage => {
            install_git_appimage(
                config,
                history,
                &package_name,
                &release.version,
                &download_path,
                slot_name,
                &target.original_url,
                source_type,
                &selected_asset.name,
            )
            .await?;
        }
        AssetFormat::Unknown => {
            return Err(IiError::UnsupportedOperation(format!(
                "Unknown asset format for: {}",
                selected_asset.name
            )));
        }
    }

    print_install_result(&out, &package_name, Some(&release.version), Some("git"));

    // Scan extract tree for shipped systemd units (git: extract is not a PM install)
    if let Ok(install_root) = git_install_root(is_root) {
        let install_dir = if slot_name == "default" {
            install_root.join(&package_name)
        } else {
            install_root.join(format!("{}-{}", package_name, slot_name))
        };
        crate::app::common::service_detect::notify_if_service_required_from_tree(
            &package_name,
            &install_dir,
            prompt_behavior,
            &out,
        );
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Tarball-based git install (independent from tar: command)
// ---------------------------------------------------------------------------

/// Install a git package whose asset is a tarball archive.
async fn install_git_tarball(
    _config: &Config,
    history: &mut History,
    package_name: &str,
    version: &str,
    archive_path: &Path,
    slot: &str,
    git_options: &GitInstallOptions,
    repo_url: &str,
    source_type: &str,
    asset_name: &str,
    asset_format: &str,
    prompt_behavior: crate::cli::prompts::PromptBehavior,
) -> Result<()> {
    use crate::security::Security;

    let is_root = Security::is_root();

    // Resolve install directory
    let install_root = git_install_root(is_root)?;
    let install_dir = if slot == "default" {
        install_root.join(package_name)
    } else {
        install_root.join(format!("{}-{}", package_name, slot))
    };

    // Backup existing installation (safe reinstall / downgrade)
    let backup_dir = install_dir.with_extension("backup");
    let had_existing = install_dir.exists();
    if had_existing {
        if backup_dir.exists() {
            std::fs::remove_dir_all(&backup_dir)?;
        }
        std::fs::rename(&install_dir, &backup_dir)?;
    }

    // Extract archive into install dir
    std::fs::create_dir_all(&install_dir)?;
    if let Err(e) = extract_archive(archive_path, &install_dir) {
        // Restore backup on failure
        if had_existing {
            let _ = std::fs::remove_dir_all(&install_dir);
            let _ = std::fs::rename(&backup_dir, &install_dir);
        }
        return Err(e);
    }

    // Detect and prompt to fix chrome-sandbox permissions (Electron / Chromium apps)
    use crate::app::common::sandbox_fix;
    let _ = sandbox_fix::detect_and_prompt_sandbox_fix(&install_dir, prompt_behavior);

    // Find the best executable
    let executable = find_executable(&install_dir, package_name, git_options.component.as_deref())
        .ok_or_else(|| {
            // Restore backup on failure
            if had_existing {
                let _ = std::fs::remove_dir_all(&install_dir);
                let _ = std::fs::rename(&backup_dir, &install_dir);
            }
            IiError::PackageOperationFailed("No executable found in package".to_string())
        })?;

    // Create symlink in bin dir
    let bin_dir = git_bin_dir(is_root)?;
    std::fs::create_dir_all(&bin_dir)?;

    let launcher_path = if slot == "default" {
        bin_dir.join(package_name)
    } else {
        bin_dir.join(format!("{}-{}", package_name, slot))
    };
    create_symlink(&executable, &launcher_path)?;

    // Optionally create desktop entry
    let desktop_entry_path = match git_options.create_desktop {
        Some(true) => {
            // User explicitly requested desktop file creation
            let desktop_dir = git_desktop_dir(is_root)?;
            std::fs::create_dir_all(&desktop_dir)?;
            let desktop_path = desktop_dir.join(format!("{}.desktop", package_name));
            let _ = write_desktop_entry(package_name, &desktop_path, &launcher_path, None);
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
                let desktop_dir = git_desktop_dir(is_root)?;
                std::fs::create_dir_all(&desktop_dir)?;
                let desktop_path = desktop_dir.join(format!("{}.desktop", package_name));
                let _ = write_desktop_entry(package_name, &desktop_path, &launcher_path, None);
                Some(desktop_path)
            } else {
                None
            }
        }
    };

    // Clean up backup on success
    if had_existing && backup_dir.exists() {
        let _ = std::fs::remove_dir_all(&backup_dir);
    }

    // Record in history
    let details = crate::core::history::OperationDetails::git(
        repo_url,
        Some(asset_format.to_string()),
        None, // arch
        None, // libc
        Some(slot.to_string()),
        Some(executable.to_string_lossy().to_string()),
        Some(launcher_path.to_string_lossy().to_string()),
        desktop_entry_path
            .as_ref()
            .map(|path| path.to_string_lossy().to_string()),
        Some(asset_name.to_string()),
    );

    history.record_install_git(package_name, Some(slot), Some(version), Some(details))?;

    // Upsert git package metadata for future updates
    history.upsert_git_package_metadata(
        package_name,
        source_type,
        repo_url,
        version,
        None, // commit_hash
        &install_dir.to_string_lossy(),
        &executable.to_string_lossy(),
        desktop_entry_path
            .as_ref()
            .map(|path| path.to_string_lossy())
            .as_deref(),
        None,  // checksum
        false, // is_self
        Some(asset_name),
        Some(asset_format),
        slot,
    )?;

    Ok(())
}

// ---------------------------------------------------------------------------
// DEB-based git install (extract only: no package manager, preserves slots)
// ---------------------------------------------------------------------------

async fn install_git_deb(
    _config: &Config,
    history: &mut History,
    package_name: &str,
    version: &str,
    deb_path: &Path,
    slot: &str,
    repo_url: &str,
    source_type: &str,
    asset_name: &str,
    git_options: &GitInstallOptions,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    use crate::security::Security;

    let is_root = Security::is_root();

    // Resolve install directory
    let install_root = git_install_root(is_root)?;
    let install_dir = if slot == "default" {
        install_root.join(package_name)
    } else {
        install_root.join(format!("{}-{}", package_name, slot))
    };

    // Backup existing installation (safe reinstall / downgrade)
    let backup_dir = install_dir.with_extension("backup");
    let had_existing = install_dir.exists();
    if had_existing {
        if backup_dir.exists() {
            std::fs::remove_dir_all(&backup_dir)?;
        }
        std::fs::rename(&install_dir, &backup_dir)?;
    }

    // Extract DEB contents into install dir
    std::fs::create_dir_all(&install_dir)?;
    if let Err(e) = extract_deb_to_dir(deb_path, &install_dir) {
        if had_existing {
            let _ = std::fs::remove_dir_all(&install_dir);
            let _ = std::fs::rename(&backup_dir, &install_dir);
        }
        return Err(e);
    }

    // Detect and prompt to fix chrome-sandbox permissions (Electron / Chromium apps)
    use crate::app::common::sandbox_fix;
    let _ = sandbox_fix::detect_and_prompt_sandbox_fix(&install_dir, prompt_behavior);

    // Find the best executable
    let executable = find_executable(&install_dir, package_name, git_options.component.as_deref())
        .ok_or_else(|| {
            if had_existing {
                let _ = std::fs::remove_dir_all(&install_dir);
                let _ = std::fs::rename(&backup_dir, &install_dir);
            }
            IiError::PackageOperationFailed("No executable found in package".to_string())
        })?;

    // Create symlink in bin dir
    let bin_dir = git_bin_dir(is_root)?;
    std::fs::create_dir_all(&bin_dir)?;
    let launcher_path = if slot == "default" {
        bin_dir.join(package_name)
    } else {
        bin_dir.join(format!("{}-{}", package_name, slot))
    };
    create_symlink(&executable, &launcher_path)?;

    // Optionally create desktop entry
    let desktop_entry_path = create_desktop_entry_if_needed(
        package_name,
        slot,
        is_root,
        &launcher_path,
        git_options.create_desktop,
    )?;

    // Clean up backup on success
    if had_existing && backup_dir.exists() {
        let _ = std::fs::remove_dir_all(&backup_dir);
    }

    // Record in history
    let details = crate::core::history::OperationDetails::git(
        repo_url,
        Some("deb".to_string()),
        None,
        None,
        Some(slot.to_string()),
        Some(executable.to_string_lossy().to_string()),
        Some(launcher_path.to_string_lossy().to_string()),
        desktop_entry_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string()),
        Some(asset_name.to_string()),
    );

    history.record_install_git(package_name, Some(slot), Some(version), Some(details))?;

    history.upsert_git_package_metadata(
        package_name,
        source_type,
        repo_url,
        version,
        None,
        &install_dir.to_string_lossy(),
        &executable.to_string_lossy(),
        desktop_entry_path
            .as_ref()
            .map(|p| p.to_string_lossy())
            .as_deref(),
        None,
        false,
        Some(asset_name),
        Some("deb"),
        slot,
    )?;

    Ok(())
}

// ---------------------------------------------------------------------------
// RPM-based git install (extract only: no package manager, preserves slots)
// ---------------------------------------------------------------------------

async fn install_git_rpm(
    _config: &Config,
    history: &mut History,
    package_name: &str,
    version: &str,
    rpm_path: &Path,
    slot: &str,
    repo_url: &str,
    source_type: &str,
    asset_name: &str,
    git_options: &GitInstallOptions,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    use crate::security::Security;

    let is_root = Security::is_root();

    // Resolve install directory
    let install_root = git_install_root(is_root)?;
    let install_dir = if slot == "default" {
        install_root.join(package_name)
    } else {
        install_root.join(format!("{}-{}", package_name, slot))
    };

    // Backup existing installation (safe reinstall / downgrade)
    let backup_dir = install_dir.with_extension("backup");
    let had_existing = install_dir.exists();
    if had_existing {
        if backup_dir.exists() {
            std::fs::remove_dir_all(&backup_dir)?;
        }
        std::fs::rename(&install_dir, &backup_dir)?;
    }

    // Extract RPM contents into install dir
    std::fs::create_dir_all(&install_dir)?;
    if let Err(e) = extract_rpm_to_dir(rpm_path, &install_dir) {
        if had_existing {
            let _ = std::fs::remove_dir_all(&install_dir);
            let _ = std::fs::rename(&backup_dir, &install_dir);
        }
        return Err(e);
    }

    // Detect and prompt to fix chrome-sandbox permissions (Electron / Chromium apps)
    use crate::app::common::sandbox_fix;
    let _ = sandbox_fix::detect_and_prompt_sandbox_fix(&install_dir, prompt_behavior);

    // Find the best executable
    let executable = find_executable(&install_dir, package_name, git_options.component.as_deref())
        .ok_or_else(|| {
            if had_existing {
                let _ = std::fs::remove_dir_all(&install_dir);
                let _ = std::fs::rename(&backup_dir, &install_dir);
            }
            IiError::PackageOperationFailed("No executable found in package".to_string())
        })?;

    // Create symlink in bin dir
    let bin_dir = git_bin_dir(is_root)?;
    std::fs::create_dir_all(&bin_dir)?;
    let launcher_path = if slot == "default" {
        bin_dir.join(package_name)
    } else {
        bin_dir.join(format!("{}-{}", package_name, slot))
    };
    create_symlink(&executable, &launcher_path)?;

    // Optionally create desktop entry
    let desktop_entry_path = create_desktop_entry_if_needed(
        package_name,
        slot,
        is_root,
        &launcher_path,
        git_options.create_desktop,
    )?;

    // Clean up backup on success
    if had_existing && backup_dir.exists() {
        let _ = std::fs::remove_dir_all(&backup_dir);
    }

    // Record in history
    let details = crate::core::history::OperationDetails::git(
        repo_url,
        Some("rpm".to_string()),
        None,
        None,
        Some(slot.to_string()),
        Some(executable.to_string_lossy().to_string()),
        Some(launcher_path.to_string_lossy().to_string()),
        desktop_entry_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string()),
        Some(asset_name.to_string()),
    );

    history.record_install_git(package_name, Some(slot), Some(version), Some(details))?;

    history.upsert_git_package_metadata(
        package_name,
        source_type,
        repo_url,
        version,
        None,
        &install_dir.to_string_lossy(),
        &executable.to_string_lossy(),
        desktop_entry_path
            .as_ref()
            .map(|p| p.to_string_lossy())
            .as_deref(),
        None,
        false,
        Some(asset_name),
        Some("rpm"),
        slot,
    )?;

    Ok(())
}

// ---------------------------------------------------------------------------
// AppImage-based git install
// ---------------------------------------------------------------------------

async fn install_git_appimage(
    _config: &Config,
    history: &mut History,
    package_name: &str,
    version: &str,
    appimage_path: &Path,
    slot: &str,
    repo_url: &str,
    source_type: &str,
    asset_name: &str,
) -> Result<()> {
    use crate::security::Security;

    let is_root = Security::is_root();

    // Resolve install directory
    let install_root = git_install_root(is_root)?;
    let install_dir = if slot == "default" {
        install_root.join(package_name)
    } else {
        install_root.join(format!("{}-{}", package_name, slot))
    };

    // Backup existing
    let backup_dir = install_dir.with_extension("backup");
    let had_existing = install_dir.exists();
    if had_existing {
        if backup_dir.exists() {
            std::fs::remove_dir_all(&backup_dir)?;
        }
        std::fs::rename(&install_dir, &backup_dir)?;
    }

    // Copy AppImage to install dir
    std::fs::create_dir_all(&install_dir)?;
    let dest_appimage = install_dir.join(asset_name);
    if let Err(e) = std::fs::copy(appimage_path, &dest_appimage) {
        if had_existing {
            let _ = std::fs::remove_dir_all(&install_dir);
            let _ = std::fs::rename(&backup_dir, &install_dir);
        }
        return Err(IiError::IoError(e));
    }

    // Make executable
    let mut perms = std::fs::metadata(&dest_appimage)?.permissions();
    perms.set_mode(perms.mode() | 0o755);
    std::fs::set_permissions(&dest_appimage, perms)?;

    // Create symlink
    let bin_dir = git_bin_dir(is_root)?;
    std::fs::create_dir_all(&bin_dir)?;
    let launcher_path = if slot == "default" {
        bin_dir.join(package_name)
    } else {
        bin_dir.join(format!("{}-{}", package_name, slot))
    };
    create_symlink(&dest_appimage, &launcher_path)?;

    // Clean up backup
    if had_existing && backup_dir.exists() {
        let _ = std::fs::remove_dir_all(&backup_dir);
    }

    let details = crate::core::history::OperationDetails::git(
        repo_url,
        Some("appimage".to_string()),
        None,
        None,
        Some(slot.to_string()),
        Some(dest_appimage.to_string_lossy().to_string()),
        Some(launcher_path.to_string_lossy().to_string()),
        None,
        Some(asset_name.to_string()),
    );

    history.record_install_git(package_name, Some(slot), Some(version), Some(details))?;

    history.upsert_git_package_metadata(
        package_name,
        source_type,
        repo_url,
        version,
        None,
        &install_dir.to_string_lossy(),
        &dest_appimage.to_string_lossy(),
        None,
        None,
        false,
        Some(asset_name),
        Some("appimage"),
        slot,
    )?;

    Ok(())
}

// ---------------------------------------------------------------------------
// Shared git install utilities (NOT coupled to tar/appimage/cross modules)
// ---------------------------------------------------------------------------

/// Get the install root directory for git packages.
fn git_install_root(is_root: bool) -> Result<PathBuf> {
    if is_root {
        Ok(PathBuf::from("/opt/ii/apps"))
    } else {
        dirs::data_local_dir()
            .map(|p| p.join("ii/apps"))
            .ok_or_else(|| {
                IiError::IoError(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "Cannot determine data directory",
                ))
            })
    }
}

/// Get the bin directory for git package symlinks.
fn git_bin_dir(is_root: bool) -> Result<PathBuf> {
    if is_root {
        Ok(PathBuf::from("/usr/local/bin"))
    } else {
        dirs::executable_dir().ok_or_else(|| {
            IiError::IoError(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Cannot determine executable directory",
            ))
        })
    }
}

/// Get the desktop entries directory.
fn git_desktop_dir(is_root: bool) -> Result<PathBuf> {
    if is_root {
        Ok(PathBuf::from("/usr/share/applications"))
    } else {
        dirs::data_dir()
            .map(|p| p.join("applications"))
            .ok_or_else(|| {
                IiError::IoError(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "Cannot determine applications directory",
                ))
            })
    }
}

/// Extract a supported archive format to a destination directory.
pub fn extract_archive(archive_path: &Path, destination: &Path) -> Result<()> {
    if archive_path
        .to_string_lossy()
        .to_ascii_lowercase()
        .ends_with(".zip")
    {
        return extract_zip_archive(archive_path, destination);
    }

    let file = std::fs::File::open(archive_path)?;
    let file_name = archive_path.to_string_lossy().to_ascii_lowercase();

    let reader: Box<dyn Read> = if file_name.ends_with(".tar.gz") || file_name.ends_with(".tgz") {
        Box::new(flate2::read::GzDecoder::new(file))
    } else if file_name.ends_with(".tar.xz") {
        Box::new(xz2::read::XzDecoder::new(file))
    } else if file_name.ends_with(".tar.bz2") {
        Box::new(bzip2::read::BzDecoder::new(file))
    } else if file_name.ends_with(".tar.zst") || file_name.ends_with(".tar.zstd") {
        Box::new(zstd::Decoder::new(file)?)
    } else if file_name.ends_with(".tar") {
        Box::new(file)
    } else {
        return Err(IiError::UnsupportedOperation(format!(
            "Unsupported archive format: {}",
            archive_path.display()
        )));
    };

    let mut archive = tar::Archive::new(reader);
    archive.set_preserve_permissions(true);

    for entry in archive.entries()? {
        let mut entry = entry?;
        let entry_path = entry.path()?;
        let relative = sanitize_archive_path(&entry_path)?;

        if relative.as_os_str().is_empty() {
            continue;
        }

        let target = destination.join(&relative);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }

        entry.unpack(&target)?;

        // Ensure executable bit is preserved
        if target.is_file() {
            let mut perms = std::fs::metadata(&target)?.permissions();
            let mode = perms.mode();
            // If any execute bit was set in the archive, keep it
            if mode & 0o111 != 0 {
                perms.set_mode(mode);
                std::fs::set_permissions(&target, perms)?;
            }
        }
    }

    Ok(())
}

/// Extract a DEB package's data payload into a destination directory.
///
/// A DEB is an `ar` archive containing `control.tar.*` and `data.tar.*`.
/// This function extracts only the data payload (the actual files) into
/// `destination`, stripping the leading `./` prefix that DEB archives use.
pub fn extract_deb_to_dir(deb_path: &Path, destination: &Path) -> Result<()> {
    use std::process::Command;

    // List ar members to find the data archive
    let output = Command::new("ar")
        .arg("t")
        .arg(deb_path)
        .output()
        .map_err(|e| IiError::CommandFailed(format!("ar command failed: {}", e)))?;

    if !output.status.success() {
        return Err(IiError::CommandFailed(
            "Failed to list .deb contents".to_string(),
        ));
    }

    let contents = String::from_utf8_lossy(&output.stdout);
    let data_member = contents
        .lines()
        .find(|line| line.starts_with("data.tar."))
        .ok_or_else(|| IiError::InvalidDebFile("No data.tar.* found in .deb".to_string()))?;

    // Extract the data archive to a temp location
    let temp_dir = tempfile::Builder::new()
        .prefix("ii-deb-data-")
        .tempdir()
        .map_err(IiError::IoError)?;

    let ar_output = Command::new("ar")
        .arg("x")
        .arg(deb_path)
        .arg(data_member)
        .current_dir(temp_dir.path())
        .output()
        .map_err(|e| IiError::CommandFailed(format!("ar extract failed: {}", e)))?;

    if !ar_output.status.success() {
        let stderr = String::from_utf8_lossy(&ar_output.stderr);
        return Err(IiError::CommandFailed(format!(
            "Failed to extract data archive: {}",
            stderr.trim()
        )));
    }

    // The extracted file keeps its original name (e.g. data.tar.gz)
    let data_archive = temp_dir.path().join(data_member);

    // Extract data archive into destination using tar (handles gz/xz/bz2/zst)
    let tar_output = Command::new("tar")
        .arg("xf")
        .arg(&data_archive)
        .arg("--strip-components=1")
        .arg("--no-same-owner")
        .arg("-C")
        .arg(destination)
        .output()
        .map_err(|e| IiError::CommandFailed(format!("tar command failed: {}", e)))?;

    if !tar_output.status.success() {
        let stderr = String::from_utf8_lossy(&tar_output.stderr);
        return Err(IiError::CommandFailed(format!(
            "Failed to extract data archive: {}",
            stderr.trim()
        )));
    }

    Ok(())
}

/// Extract an RPM package's contents into a destination directory.
///
/// Uses `bsdtar` which can natively read RPM format, or falls back to
/// `rpm2cpio` + `cpio`.
pub fn extract_rpm_to_dir(rpm_path: &Path, destination: &Path) -> Result<()> {
    use std::process::Command;

    // Try bsdtar first (can read RPM directly, available on most distros)
    let bsdtar_output = Command::new("bsdtar")
        .arg("xf")
        .arg(rpm_path)
        .arg("-C")
        .arg(destination)
        .output();

    match bsdtar_output {
        Ok(output) if output.status.success() => return Ok(()),
        _ => {
            // Fall back to rpm2cpio | cpio
            tracing::debug!("bsdtar failed for RPM, trying rpm2cpio fallback");

            let rpm2cpio = Command::new("rpm2cpio")
                .arg(rpm_path)
                .stdout(std::process::Stdio::piped())
                .spawn()
                .map_err(|e| {
                    IiError::CommandFailed(format!("Neither bsdtar nor rpm2cpio available: {}", e))
                })?;

            let stdout = rpm2cpio.stdout.ok_or_else(|| {
                IiError::CommandFailed("rpm2cpio did not produce output".to_string())
            })?;

            let cpio_output = Command::new("cpio")
                .arg("-idm")
                .arg("--no-absolute-filenames")
                .current_dir(destination)
                .stdin(stdout)
                .output()
                .map_err(|e| IiError::CommandFailed(format!("cpio command failed: {}", e)))?;

            if !cpio_output.status.success() {
                let stderr = String::from_utf8_lossy(&cpio_output.stderr);
                return Err(IiError::CommandFailed(format!(
                    "Failed to extract RPM via rpm2cpio: {}",
                    stderr.trim()
                )));
            }
        }
    }

    Ok(())
}

/// Shared helper: optionally create a desktop entry based on user preference.
fn create_desktop_entry_if_needed(
    package_name: &str,
    slot: &str,
    is_root: bool,
    launcher_path: &Path,
    create_desktop: Option<bool>,
) -> Result<Option<PathBuf>> {
    match create_desktop {
        Some(true) => {
            let desktop_dir = git_desktop_dir(is_root)?;
            std::fs::create_dir_all(&desktop_dir)?;
            let display_name = if slot == "default" {
                None
            } else {
                Some(format!("{} ({})", package_name, slot))
            };
            let desktop_path = desktop_dir.join(format!(
                "{}{}.desktop",
                package_name,
                if slot == "default" {
                    String::new()
                } else {
                    format!("-{}", slot)
                }
            ));
            let _ = write_desktop_entry(
                package_name,
                &desktop_path,
                launcher_path,
                display_name.as_deref(),
            );
            Ok(Some(desktop_path))
        }
        Some(false) => Ok(None),
        None => {
            let should_create =
                crate::app::cross::helpers::prompt_for_desktop_creation(package_name, true)?;
            if should_create {
                let desktop_dir = git_desktop_dir(is_root)?;
                std::fs::create_dir_all(&desktop_dir)?;
                let display_name = if slot == "default" {
                    None
                } else {
                    Some(format!("{} ({})", package_name, slot))
                };
                let desktop_path = desktop_dir.join(format!(
                    "{}{}.desktop",
                    package_name,
                    if slot == "default" {
                        String::new()
                    } else {
                        format!("-{}", slot)
                    }
                ));
                let _ = write_desktop_entry(
                    package_name,
                    &desktop_path,
                    launcher_path,
                    display_name.as_deref(),
                );
                Ok(Some(desktop_path))
            } else {
                Ok(None)
            }
        }
    }
}

fn extract_zip_archive(archive_path: &Path, destination: &Path) -> Result<()> {
    let file = std::fs::File::open(archive_path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| {
        IiError::PackageOperationFailed(format!(
            "Failed to open zip archive '{}': {}",
            archive_path.display(),
            e
        ))
    })?;

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|e| {
            IiError::PackageOperationFailed(format!(
                "Failed to read zip entry at index {}: {}",
                index, e
            ))
        })?;
        let name = entry.name().map_err(|e| {
            IiError::PackageOperationFailed(format!("Invalid zip entry name at index {index}: {e}"))
        })?;
        let relative = sanitize_archive_path(Path::new(name.as_ref()))?;
        if relative.as_os_str().is_empty() {
            continue;
        }

        let target = destination.join(&relative);
        if entry.is_dir() {
            std::fs::create_dir_all(&target)?;
            continue;
        }

        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let mut output = std::fs::File::create(&target)?;
        std::io::copy(&mut entry, &mut output)?;

        #[cfg(unix)]
        {
            if let Some(mode) = entry.unix_mode() {
                let mut perms = std::fs::metadata(&target)?.permissions();
                perms.set_mode(mode & 0o777);
                std::fs::set_permissions(&target, perms)?;
            }
        }
    }

    Ok(())
}

/// Sanitize archive paths to prevent path traversal attacks.
fn sanitize_archive_path(path: &Path) -> Result<PathBuf> {
    let mut output = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(part) => output.push(part),
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(IiError::ValidationError(format!(
                    "Archive contains unsafe path: {}",
                    path.display()
                )));
            }
        }
    }
    Ok(output)
}

/// Find the best executable in an install directory.
pub fn find_executable(
    install_dir: &Path,
    package_name: &str,
    component: Option<&str>,
) -> Option<PathBuf> {
    if !install_dir.exists() {
        return None;
    }

    // If a component is specified, look for it first
    if let Some(comp) = component {
        let comp_path = install_dir.join(comp);
        if comp_path.exists() && is_executable(&comp_path) {
            return Some(comp_path);
        }
    }

    // Collect all executable files
    let mut candidates: Vec<(PathBuf, i32)> = Vec::new();
    collect_executables_recursive(install_dir, package_name, &mut candidates);

    // Return the best scoring candidate
    candidates
        .into_iter()
        .max_by_key(|(_, score)| *score)
        .map(|(path, _)| path)
}

/// Recursively collect executable files and score them.
fn collect_executables_recursive(
    dir: &Path,
    package_name: &str,
    candidates: &mut Vec<(PathBuf, i32)>,
) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                // Skip common non-binary directories
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                if name.starts_with('.')
                    || name == "lib"
                    || name == "share"
                    || name == "locale"
                    || name == "doc"
                    || name == "man"
                    || name == "etc"
                    || name == "resources"
                    || name == "chrome-sandbox"
                {
                    continue;
                }
                collect_executables_recursive(&path, package_name, candidates);
            } else if path.is_file() && is_executable(&path) {
                let score = score_executable(&path, package_name);
                candidates.push((path, score));
            }
        }
    }
}

/// Check if a file is executable.
fn is_executable(path: &Path) -> bool {
    if let Ok(metadata) = std::fs::metadata(path) {
        metadata.permissions().mode() & 0o111 != 0
    } else {
        false
    }
}

/// Score an executable candidate based on name match.
fn score_executable(path: &Path, package_name: &str) -> i32 {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
        .to_lowercase();

    let pkg_lower = package_name.to_lowercase();

    let mut score = 0;

    // Exact name match
    if name == pkg_lower {
        score += 100;
    }
    // Name starts with package name
    else if name.starts_with(&pkg_lower) {
        score += 50;
    }
    // Package name contained in name
    else if name.contains(&pkg_lower) {
        score += 25;
    }

    // Prefer files in bin/ subdirectory
    if path.parent().and_then(|p| p.file_name()) == Some(std::ffi::OsStr::new("bin")) {
        score += 20;
    }

    // Penalize deeply nested files
    let depth = path.components().count();
    score -= (depth as i32) * 2;

    score
}

/// Create a symlink, replacing any existing one.
pub fn create_symlink(target: &Path, link_path: &Path) -> Result<()> {
    // Remove existing link/file if present
    if link_path.exists() || link_path.is_symlink() {
        if link_path.is_dir() && !link_path.is_symlink() {
            std::fs::remove_dir_all(link_path)?;
        } else {
            std::fs::remove_file(link_path)?;
        }
    }
    std::os::unix::fs::symlink(target, link_path).map_err(IiError::IoError)
}

// fix_chromium_sandbox() and find_sandbox_recursive() have been removed.
// Use crate::app::common::sandbox_fix::detect_and_prompt_sandbox_fix() instead.

/// Write a .desktop entry for a GUI application.
///
/// `display_name` overrides the `Name=` field inside the desktop file.
/// When `None`, `package_name` is used as-is. Pass `Some("name (slot)")`
/// when installing into a non-default slot so the desktop launcher shows
/// a human-readable label like "code (v1.110.0)".
pub fn write_desktop_entry(
    package_name: &str,
    desktop_path: &Path,
    executable_path: &Path,
    display_name: Option<&str>,
) -> Result<()> {
    let name = display_name.unwrap_or(package_name);
    let content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={}\n\
         Exec={} %F\n\
         Terminal=false\n\
         Categories=Utility;\n",
        name,
        executable_path.display()
    );
    std::fs::write(desktop_path, content).map_err(IiError::IoError)
}

// ---------------------------------------------------------------------------
// Update helpers (called by update flow after backup is created)
// ---------------------------------------------------------------------------

/// Update a git tarball package (already backed up by update flow).
pub async fn update_git_tarball(
    _config: &Config,
    history: &mut History,
    package_name: &str,
    version: &str,
    archive_path: &Path,
    slot: &str,
    repo_url: &str,
    asset_name: &str,
    asset_format: &str,
    prompt_behavior: crate::cli::prompts::PromptBehavior,
) -> Result<()> {
    use crate::security::Security;

    let is_root = Security::is_root();

    // Resolve install directory
    let install_root = git_install_root(is_root)?;
    let install_dir = if slot == "default" {
        install_root.join(package_name)
    } else {
        install_root.join(format!("{}-{}", package_name, slot))
    };

    // Extract archive into install dir (backup already created by update flow)
    std::fs::create_dir_all(&install_dir)?;
    extract_archive(archive_path, &install_dir)?;

    // Detect and prompt to fix chrome-sandbox permissions
    use crate::app::common::sandbox_fix;
    let _ = sandbox_fix::detect_and_prompt_sandbox_fix(&install_dir, prompt_behavior);

    // Find the best executable
    let executable = find_executable(&install_dir, package_name, None).ok_or_else(|| {
        IiError::PackageOperationFailed("No executable found in package".to_string())
    })?;

    // Create/update symlink in bin dir
    let bin_dir = git_bin_dir(is_root)?;
    std::fs::create_dir_all(&bin_dir)?;

    let launcher_path = if slot == "default" {
        bin_dir.join(package_name)
    } else {
        bin_dir.join(format!("{}-{}", package_name, slot))
    };
    create_symlink(&executable, &launcher_path)?;

    let _details = crate::core::history::OperationDetails::git(
        repo_url,
        Some(asset_format.to_string()),
        None,
        None,
        Some(slot.to_string()),
        Some(executable.to_string_lossy().to_string()),
        Some(launcher_path.to_string_lossy().to_string()),
        None,
        Some(asset_name.to_string()),
    );

    history.update_package_version(package_name, slot, version)?;

    history.upsert_git_package_metadata(
        package_name,
        "git-github",
        repo_url,
        version,
        None,
        &install_dir.to_string_lossy(),
        &executable.to_string_lossy(),
        Some(launcher_path.to_string_lossy().as_ref()),
        None,
        false,
        Some(asset_name),
        Some(asset_format),
        slot,
    )?;

    Ok(())
}

/// Update a git AppImage package (already backed up by update flow).
pub async fn update_git_appimage(
    _config: &Config,
    history: &mut History,
    package_name: &str,
    version: &str,
    appimage_path: &Path,
    slot: &str,
    repo_url: &str,
    asset_name: &str,
) -> Result<()> {
    use crate::security::Security;

    let is_root = Security::is_root();

    // Resolve install directory
    let install_root = git_install_root(is_root)?;
    let install_dir = if slot == "default" {
        install_root.join(package_name)
    } else {
        install_root.join(format!("{}-{}", package_name, slot))
    };

    // Copy AppImage to install dir (backup already created by update flow)
    std::fs::create_dir_all(&install_dir)?;
    let dest_appimage = install_dir.join(asset_name);
    std::fs::copy(appimage_path, &dest_appimage)?;

    // Make executable
    let mut perms = std::fs::metadata(&dest_appimage)?.permissions();
    perms.set_mode(perms.mode() | 0o755);
    std::fs::set_permissions(&dest_appimage, perms)?;

    // Create/update symlink
    let bin_dir = git_bin_dir(is_root)?;
    std::fs::create_dir_all(&bin_dir)?;
    let launcher_path = if slot == "default" {
        bin_dir.join(package_name)
    } else {
        bin_dir.join(format!("{}-{}", package_name, slot))
    };
    create_symlink(&dest_appimage, &launcher_path)?;

    let _details = crate::core::history::OperationDetails::git(
        repo_url,
        Some("appimage".to_string()),
        None,
        None,
        Some(slot.to_string()),
        Some(dest_appimage.to_string_lossy().to_string()),
        Some(launcher_path.to_string_lossy().to_string()),
        None,
        Some(asset_name.to_string()),
    );

    history.update_package_version(package_name, slot, version)?;

    history.upsert_git_package_metadata(
        package_name,
        "git-github",
        repo_url,
        version,
        None,
        &install_dir.to_string_lossy(),
        &dest_appimage.to_string_lossy(),
        Some(launcher_path.to_string_lossy().as_ref()),
        None,
        false,
        Some(asset_name),
        Some("appimage"),
        slot,
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::extract_archive;
    use std::io::Write;

    #[test]
    fn extract_archive_extracts_zip_archive() {
        let temp = tempfile::tempdir().expect("tempdir");
        let archive_path = temp.path().join("pkg.zip");
        let file = std::fs::File::create(&archive_path).expect("create zip");
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default().unix_permissions(0o755);
        zip.start_file("bin/tool", options).expect("start file");
        zip.write_all(b"#!/bin/sh\necho hello\n")
            .expect("write file");
        zip.finish().expect("finish zip");

        let dest = temp.path().join("out");
        std::fs::create_dir_all(&dest).expect("create output dir");

        extract_archive(&archive_path, &dest).expect("extract zip");
        assert!(dest.join("bin/tool").exists());
    }

    #[test]
    fn extract_archive_rejects_unsafe_zip_paths() {
        let temp = tempfile::tempdir().expect("tempdir");
        let archive_path = temp.path().join("pkg.zip");
        let file = std::fs::File::create(&archive_path).expect("create zip");
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("../escape", options).expect("start file");
        zip.write_all(b"nope").expect("write file");
        zip.finish().expect("finish zip");

        let dest = temp.path().join("out");
        std::fs::create_dir_all(&dest).expect("create output dir");

        let result = extract_archive(&archive_path, &dest);
        assert!(result.is_err());
        assert!(!temp.path().join("escape").exists());
    }
}
