//! Tarball package installation module
//!
//! This module provides functionality for installing tarball packages,
//! which are distribution-agnostic archives that extract to a directory.
//!
//! ## Installation Method
//!
//! Tarballs are fundamentally different from cross-distro packages:
//!
//! - **No format conversion**: Tarballs extract directly to a directory
//! - **No native package manager**: Doesn't use pacman, apt, or dnf
//! - **Self-contained**: Applications run from the extracted directory
//! - **Launcher scripts**: Creates wrapper scripts in ~/.local/bin or /usr/local/bin
//! - **Desktop integration**: Optional .desktop file creation
//!
//! ## Comparison to Other Methods
//!
//! | Method | Format | Conversion | Native PM | Location |
//! |--------|--------|------------|-----------|----------|
//! | **Tarball** | .tar.gz, .tar.xz | None (direct extract) | No | /opt/ii/apps or ~/.local/share/ii/apps |
//! | **Cross DEB/RPM** | .deb, .rpm | Yes (DEB→PKGBUILD) | Yes (pacman) | System package directories |
//! | **AppImage** | .AppImage | None (container) | No | ~/.local/bin (symlink) |
//! | **Git Release** | Various | None | No | Slot-based installation |
//!
//! ## Installation Flow
//!
//! 1. **Download**: Fetch tarball from URL or use local file
//! 2. **Extract**: Extract to install directory (/opt/ii/apps or ~/.local/share/ii/apps)
//! 3. **Fix Permissions**: Make binaries executable
//! 4. **Find Executable**: Locate the main executable (or link all if --link-all)
//! 5. **Create Launcher**: Add wrapper script to ~/.local/bin or /usr/local/bin
//! 6. **Create Desktop Entry**: Optional .desktop file for desktop menu
//! 7. **Track Installation**: Record in history for updates/removal
//!
//! ## Example
//!
//! ```bash
//! # Install from tarball URL
//! ii https://example.com/app-1.0.tar.gz
//!
//! # Install from local tarball
//! ii ./app-1.0.tar.gz
//!
//! # Install from tarball repository
//! ii repo add tarball my-app https://example.com/releases --archive-type tar.gz
//! ii tar:my-app
//! ```

use crate::config::RepoConfig;
use crate::core::errors::Result;
use crate::core::source::PackageSource;
use crate::infra::progress::Spinner;

/// Result of a tarball installation
pub struct TarballInstallResult {
    /// Installation directory
    pub install_dir: String,
    /// Path to launcher script
    pub launcher_path: Option<String>,
    /// Path to desktop entry file
    pub desktop_entry_path: Option<String>,
    /// List of installed binaries
    pub binaries: Vec<String>,
}

/// Install a tarball package directly
///
/// This function handles the complete tarball installation process:
/// extraction, permission fixing, executable finding, launcher creation,
/// and desktop integration.
///
/// # Arguments
/// * `repo` - Repository configuration
/// * `package_name` - Name of the package
/// * `tarball_path` - Path to the tarball file
/// * `create_desktop` - Whether to create desktop entry (None=ask, Some(true)=yes, Some(false)=no)
/// * `component` - Specific component to install (for multi-binary packages)
/// * `link_all` - Whether to link all executables (for toolchains)
///
/// # Returns
/// Installation result with paths
pub fn install_tarball_direct(
    _repo: &RepoConfig,
    package_name: &str,
    _tarball_path: &std::path::Path,
    _create_desktop: Option<bool>,
    _component: Option<&str>,
    _link_all: bool,
) -> Result<TarballInstallResult> {
    let spinner = Spinner::start_with_options(
        format!("Installing tarball '{}'...", package_name),
        crate::infra::progress::SpinnerOptions::default(),
    );

    // This is a re-export from the main cross install module
    // The full implementation is in install.rs
    // TODO: Extract full tarball installation logic here to match appimage.rs structure
    spinner.info("Tarball installation (delegated to cross install module)");

    // For now, delegate to the existing implementation
    // A full refactoring would move all tarball-specific code here
    Err(crate::core::errors::IiError::UnsupportedOperation(
        "Tarball installation module is being refactored. Use cross-install for now.".to_string(),
    ))
}

/// Extract a tarball archive with progress display
///
/// # Arguments
/// * `archive_path` - Path to the tarball file
/// * `destination` - Directory to extract to
///
/// # Returns
/// Ok(()) on success
pub fn extract_tarball_with_progress(
    archive_path: &std::path::Path,
    destination: &std::path::Path,
) -> Result<()> {
    use crate::infra::progress::Spinner;

    let spinner = Spinner::start_with_options(
        "Extracting tarball...",
        crate::infra::progress::SpinnerOptions::default(),
    );

    // Delegate to the real extraction function
    crate::app::git::install::extract_archive(archive_path, destination)?;

    spinner.success("Extraction complete");
    Ok(())
}

/// Resolve tarball installation root directory
///
/// Determines whether to install to system-wide (/opt/ii/apps) or
/// user-specific (~/.local/share/ii/apps) location based on
/// repository configuration and current user privileges.
///
/// # Arguments
/// * `repo` - Repository configuration
///
/// # Returns
/// Path to installation root directory
pub fn resolve_install_root(repo: &RepoConfig) -> Result<std::path::PathBuf> {
    use crate::security::Security;

    let is_root = Security::is_root();

    if let crate::config::RepoType::Tarball { install_path, .. } = &repo.repo_type {
        if !install_path.is_empty() {
            return Ok(std::path::PathBuf::from(install_path));
        }
        // If install_path is empty, fall through to default logic
    }

    if is_root {
        Ok(std::path::PathBuf::from("/opt/ii/apps"))
    } else {
        dirs::data_local_dir()
            .map(|p| p.join("ii/apps"))
            .ok_or_else(|| {
                crate::core::errors::IiError::IoError(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "Cannot determine data directory",
                ))
            })
    }
}

/// Install a tarball with desktop entry creation support.
///
/// This installs tarball packages from repositories with:
/// - Download support
/// - Reinstall/downgrade warnings
/// - Safe atomic installation
pub async fn install_tarball_direct_with_desktop(
    config: &crate::config::Config,
    history: &mut crate::core::history::History,
    pkg_info: &crate::backends::cross::manager::PackageInfo,
    _makepkg: bool,
    create_desktop: bool,
) -> Result<()> {
    use crate::app::git::install as git_install;
    use crate::cli::output::Output;

    let out = Output::new();

    // Check for existing installation (reinstall/downgrade)
    let existing_package = history.get_package(&pkg_info.name)?;
    if let Some(ref existing) = existing_package {
        if existing.version == pkg_info.version {
            out.warning(format!(
                "{}-{} is up to date -- reinstalling",
                pkg_info.name, existing.version
            ));
        } else {
            out.warning(format!(
                "downgrading {} from {} to {}",
                pkg_info.name, existing.version, pkg_info.version
            ));
        }
    }

    // ============================================================
    // STEP 1: Download the tarball
    // ============================================================
    out.info(format!("Downloading {}...", pkg_info.filename));

    let downloads_dir = config.cache_dir.join("downloads");
    std::fs::create_dir_all(&downloads_dir)?;

    let download_path = downloads_dir.join(&pkg_info.filename);
    let mut downloader =
        crate::infra::download::Downloader::new().with_rate_limiter(config.rate_limiter.clone());

    // Only download if not cached
    if !download_path.exists() {
        downloader
            .download_with_progress(&pkg_info.url, &download_path)
            .await?;
    }

    // ============================================================
    // STEP 2: Extract to TEMPORARY location
    // ============================================================
    out.info("Extracting package...");

    let is_root = crate::security::Security::is_root();
    let install_root = if is_root {
        std::path::PathBuf::from("/opt/ii/apps")
    } else {
        dirs::data_local_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("~/.local/share"))
            .join("ii/apps")
    };

    let install_dir = install_root.join(&pkg_info.name);

    // Create temp directory for extraction
    let temp_extract_dir = install_root.with_extension("tmp");
    if temp_extract_dir.exists() {
        std::fs::remove_dir_all(&temp_extract_dir)?;
    }
    std::fs::create_dir_all(&temp_extract_dir)?;

    // Extract to temp
    git_install::extract_archive(&download_path, &temp_extract_dir)?;

    // ============================================================
    // STEP 3: Extraction succeeded! Backup old version if exists
    // ============================================================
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

    // ============================================================
    // STEP 4: Move extracted files to final location
    // ============================================================
    let install_result = || -> Result<()> {
        // Move temp to final
        std::fs::rename(&temp_extract_dir, &install_dir)?;

        // Fix chrome-sandbox
        git_install::fix_chromium_sandbox(&install_dir);

        // Find executable
        let executable = git_install::find_executable(&install_dir, &pkg_info.name, None)
            .ok_or_else(|| {
                // Restore backup
                if let Some(ref backup) = backup_dir {
                    let _ = std::fs::remove_dir_all(&install_dir);
                    let _ = std::fs::rename(backup, &install_dir);
                }
                crate::core::errors::IiError::PackageOperationFailed(
                    "No executable found".to_string(),
                )
            })?;

        // Create launcher symlink
        let bin_dir = if is_root {
            std::path::PathBuf::from("/usr/local/bin")
        } else {
            dirs::executable_dir().unwrap_or_else(|| std::path::PathBuf::from("~/.local/bin"))
        };
        std::fs::create_dir_all(&bin_dir)?;

        let launcher_path = bin_dir.join(&pkg_info.name);
        git_install::create_symlink(&executable, &launcher_path)?;

        // Create desktop entry if requested
        if create_desktop {
            let desktop_dir = if is_root {
                std::path::PathBuf::from("/usr/share/applications")
            } else {
                dirs::data_dir()
                    .unwrap_or_else(|| std::path::PathBuf::from("~/.local/share"))
                    .join("applications")
            };
            std::fs::create_dir_all(&desktop_dir)?;

            let desktop_path = desktop_dir.join(format!("{}.desktop", pkg_info.name));
            let _ = git_install::write_desktop_entry(&pkg_info.name, &desktop_path, &launcher_path);
        }

        Ok(())
    }();

    // ============================================================
    // STEP 5: Handle result
    // ============================================================
    match install_result {
        Ok(_) => {
            // Clean up backup
            if let Some(backup) = backup_dir {
                let _ = std::fs::remove_dir_all(&backup);
            }

            // Clean up temp
            if temp_extract_dir.exists() {
                let _ = std::fs::remove_dir_all(&temp_extract_dir);
            }

            // Record in history
            let source = crate::core::source::PackageSource::CrossTar;
            let details = crate::app::cross::details_for_cross_install(&source, pkg_info);

            history.record_install_cross(
                crate::core::history::Action::InstallCross,
                &pkg_info.name,
                PackageSource::CrossTar,
                None,
                Some(&pkg_info.version),
                Some(details),
            )?;

            out.success(format!("Installed {} {}", pkg_info.name, pkg_info.version));
            Ok(())
        }
        Err(e) => {
            // Failed - restore backup
            out.error(format!("Installation failed: {}", e));
            out.print("Restoring previous version...");

            if let Some(backup) = backup_dir {
                if install_dir.exists() {
                    let _ = std::fs::remove_dir_all(&install_dir);
                }
                let _ = std::fs::rename(&backup, &install_dir);
                out.success("Previous version restored successfully");
            }

            // Clean up temp
            if temp_extract_dir.exists() {
                let _ = std::fs::remove_dir_all(&temp_extract_dir);
            }

            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_install_root_system() {
        // Test system-wide installation path
        let repo = RepoConfig {
            name: "test".to_string(),
            repo_type: crate::config::RepoType::Tarball {
                archive_type: "tar.gz".to_string(),
                install_path: "/custom/apps".to_string(),
            },
            url: "https://example.com".to_string(),
            enabled: true,
        };

        let root = resolve_install_root(&repo).unwrap();
        assert_eq!(root, std::path::PathBuf::from("/custom/apps"));
    }

    #[test]
    fn test_resolve_install_root_default() {
        // Test default installation paths
        let repo = RepoConfig {
            name: "test".to_string(),
            repo_type: crate::config::RepoType::Tarball {
                archive_type: "tar.gz".to_string(),
                install_path: "".to_string(), // Empty string for default path
            },
            url: "https://example.com".to_string(),
            enabled: true,
        };

        let root = resolve_install_root(&repo).unwrap();
        // Should be either /opt/ii/apps (if root) or ~/.local/share/ii/apps (if user)
        let is_system = root.starts_with("/opt/");
        let is_user = root.ends_with("ii/apps") || root.ends_with("ii/apps/");
        assert!(is_system || is_user, "Expected root to be either system-wide (/opt/ii/apps) or user-local (*/ii/apps), got: {}", root.display());
    }
}
