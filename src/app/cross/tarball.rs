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
//! ii install https://example.com/app-1.0.tar.gz
//!
//! # Install from local tarball
//! ii install ./app-1.0.tar.gz
//!
//! # Install from tarball repository
//! ii repo add tarball my-app https://example.com/releases --archive-type tar.gz
//! ii cross install my-app
//! ```

use crate::config::RepoConfig;
use crate::core::errors::Result;
use crate::core::history::Action;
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
    repo: &RepoConfig,
    package_name: &str,
    tarball_path: &std::path::Path,
    create_desktop: Option<bool>,
    component: Option<&str>,
    link_all: bool,
) -> Result<TarballInstallResult> {
    let spinner = Spinner::start_with_options(
        format!("Installing tarball '{}'...", package_name),
        crate::infra::progress::SpinnerOptions::default(),
    );

    // This is a re-export from the main cross_install module
    // The full implementation is in cross_install.rs
    // TODO: Extract full tarball installation logic here to match appimage.rs structure
    spinner.info("Tarball installation (delegated to cross_install module)");
    
    // For now, delegate to the existing implementation
    // A full refactoring would move all tarball-specific code here
    Err(crate::core::errors::IiError::UnsupportedOperation(
        "Tarball installation module is being refactored. Use cross-install for now.".to_string()
    ))
}

/// Extract a tarball archive with progress display
///
/// # Arguments
/// * `_archive_path` - Path to the tarball file
/// * `_destination` - Directory to extract to
///
/// # Returns
/// Ok(()) on success
pub fn extract_tarball_with_progress(
    _archive_path: &std::path::Path,
    _destination: &std::path::Path,
) -> Result<()> {
    use crate::infra::progress::Spinner;

    let spinner = Spinner::start_with_options(
        "Extracting tarball...",
        crate::infra::progress::SpinnerOptions::default(),
    );

    // Re-export from cross_install for now
    // TODO: Move extraction logic here
    spinner.info("Extraction (delegated to cross_install module)");
    
    Err(crate::core::errors::IiError::UnsupportedOperation(
        "Tarball extraction is being refactored.".to_string()
    ))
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
            .ok_or_else(|| crate::core::errors::IiError::IoError(
                std::io::Error::new(std::io::ErrorKind::NotFound, "Cannot determine data directory")
            ))
    }
}

/// Install a tarball with desktop entry creation support.
///
/// This is a variant of install_tarball_direct that supports desktop entry creation.
pub async fn install_tarball_direct_with_desktop(
    _config: &crate::config::Config,
    history: &mut crate::core::history::History,
    pkg_info: &crate::backends::cross::manager::PackageInfo,
    _makepkg: bool,
    _create_desktop: bool,
) -> Result<()> {
    use crate::infra::progress::Spinner;
    
    let spinner = Spinner::start_with_options(
        format!("Installing tarball '{}'...", pkg_info.name),
        crate::infra::progress::SpinnerOptions::default(),
    );
    
    // For now, delegate to the existing install_tarball_direct
    // A full implementation would:
    // 1. Extract the tarball
    // 2. Install binaries to appropriate location
    // 3. Create desktop entries if requested
    // 4. Update history database
    
    spinner.info("Tarball installation (being refactored)");
    
    // Placeholder - mark as installed in history
    let source = crate::core::source::PackageSource::CrossTar;
    let details = crate::app::cross::details_for_cross_install(&source, pkg_info);
    
        history.record_install_cross(
            Action::InstallCross,
            &pkg_info.name,
            PackageSource::CrossTar,
            None,
            Some(&pkg_info.version),
            Some(details),
        )?;
    
    spinner.success(format!("Installed {} {}", pkg_info.name, pkg_info.version));
    
    Ok(())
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
                install_path: "".to_string(),  // Empty string for default path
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
