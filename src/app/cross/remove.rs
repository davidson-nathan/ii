//! Cross-distro package removal functions
//!
//! This module provides functions for removing cross-distro packages,
//! including support for DEB, RPM, tarball, and Git release packages.

use crate::cli::output::Output;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::History;
use crate::core::IoResultExt;
use std::path::PathBuf;

/// Remove a cross package directly (bypassing the install system)
///
/// This function is called when a package is specified with a prefix (tar:, deb:, rpm:)
/// and should bypass the normal install system, going directly to the cross package removal.
///
/// # Arguments
/// * `config` - The configuration
/// * `history` - The history tracker
/// * `package_spec` - The full package specification (e.g., "tar:package-name")
/// * `pkg_type` - The package type ("tar", "deb", or "rpm")
pub async fn remove_cross_package_direct(
    config: &Config,
    history: &mut History,
    package_spec: &str,
    pkg_type: &str,
) -> Result<()> {
    tracing::info!(
        "Removing cross package directly: {} (type: {})",
        package_spec,
        pkg_type
    );

    if pkg_type == "git" {
        let target = crate::app::git::parse_git_target(package_spec)?;
        crate::app::git::remove_git_package(history, &target.repo, None)?;
        let out = Output::new();
        out.section_header(&format!(
            "Successfully removed git package '{}'",
            target.repo
        ));
        return Ok(());
    }

    // Parse package spec to get the package name (without prefix)
    let (_, package_name) = crate::app::cross::install::parse_package_spec(package_spec)?;

    // Check if package is installed as a cross-distro package
    // Try exact match first, then case-insensitive search
    let installed = history.get_package(&package_name)?;

    // If not found, try case-insensitive search through all packages
    let pkg_info = if installed.is_none() {
        let all_pkgs = history.list_packages()?;
        all_pkgs
            .into_iter()
            .find(|p| p.name.to_lowercase() == package_name.to_lowercase())
    } else {
        installed
    };

    match pkg_info {
        Some(pkg_info) => {
            // Use the actual installed name for cleanup
            let actual_name = &pkg_info.name;

            match pkg_type {
                "tar" => {
                    let out = Output::new();
                    // Tarball removal - can be done by both sudo and normal user

                    // Use stored paths if available, otherwise construct them
                    let install_dir = pkg_info
                        .install_dir
                        .as_ref()
                        .map(PathBuf::from)
                        .unwrap_or_else(|| {
                            let user_dir = format!(
                                "{}/.local/share/ii/apps",
                                std::env::var("HOME").unwrap_or_else(|_| ".".to_string())
                            );
                            PathBuf::from(user_dir).join(actual_name)
                        });

                    let launcher_path = pkg_info
                        .launcher_path
                        .as_ref()
                        .map(PathBuf::from)
                        .unwrap_or_else(|| {
                            let user_bin = format!(
                                "{}/.local/bin",
                                std::env::var("HOME").unwrap_or_else(|_| ".".to_string())
                            );
                            PathBuf::from(user_bin).join(actual_name)
                        });

                    let desktop_entry_path = pkg_info
                        .desktop_entry_path
                        .as_ref()
                        .map(PathBuf::from)
                        .unwrap_or_else(|| {
                            let user_desktop = format!(
                                "{}/.local/share/applications",
                                std::env::var("HOME").unwrap_or_else(|_| ".".to_string())
                            );
                            PathBuf::from(user_desktop).join(format!("{}.desktop", actual_name))
                        });

                    // Check if we need sudo for system directories
                    let needs_sudo = !install_dir.to_string_lossy().starts_with("/home")
                        && !install_dir.to_string_lossy().starts_with("~/");

                    // If needs sudo and not running as root, show error
                    if needs_sudo {
                        let is_root = crate::security::Security::is_root();
                        if !is_root {
                            return Err(IiError::PrivilegeError(
                                format!("Removing tarball package '{}' from system directory requires root privileges. The package was installed to {}. Please run with sudo.",
                                    actual_name, install_dir.display())
                            ));
                        }
                    }

                    // Remove the launcher
                    if launcher_path.exists() {
                        std::fs::remove_file(&launcher_path).to_io_result()?;
                        tracing::info!("Removed launcher: {}", launcher_path.display());
                    }

                    // Remove the desktop entry
                    if desktop_entry_path.exists() {
                        std::fs::remove_file(&desktop_entry_path).to_io_result()?;
                        tracing::info!("Removed desktop entry: {}", desktop_entry_path.display());
                    }

                    // Remove the installation directory
                    if install_dir.exists() {
                        std::fs::remove_dir_all(&install_dir).to_io_result()?;
                        tracing::info!("Removed installation directory: {}", install_dir.display());
                    }

                    history.record_remove_for_installed(actual_name, Some(&pkg_info.slot))?;
                    // Remove the record from the database
                    history.remove_package(actual_name)?;
                    tracing::info!("Successfully removed cross-distro package: {}", actual_name);

                    out.section_header(&format!(
                        "Successfully removed tarball package '{}'",
                        actual_name
                    ));
                    Ok(())
                }
                "deb" | "rpm" => {
                    let out = Output::new();
                    // DEB/RPM removal - requires sudo
                    let is_root = crate::security::Security::is_root();
                    if !is_root {
                        return Err(IiError::PrivilegeError(
                            format!("Removing {} package '{}' requires root privileges. Please run with sudo.",
                                pkg_type.to_uppercase(), package_name)
                        ));
                    }

                    // For DEB/RPM, we use the native package manager to remove
                    let pm = crate::backends::native::PackageManagerExecutor::new(config)?
                        .with_sudo()
                        .with_animation(config.loading_animation());

                    match pm.remove(&[package_name.to_string()]).await {
                        Ok(_) => {
                            history
                                .record_remove_for_installed(&package_name, Some(&pkg_info.slot))?;
                            // Remove the record from the database
                            history.remove_package(&package_name)?;
                            tracing::info!(
                                "Successfully removed {} package: {}",
                                pkg_type.to_uppercase(),
                                package_name
                            );
                            out.section_header(&format!(
                                "Successfully removed {} package '{}'",
                                pkg_type.to_uppercase(),
                                package_name
                            ));
                            Ok(())
                        }
                        Err(e) => {
                            tracing::error!(
                                "Failed to remove {} package {}: {}",
                                pkg_type.to_uppercase(),
                                package_name,
                                e
                            );
                            Err(e)
                        }
                    }
                }
                _ => Err(IiError::PackageOperationFailed(format!(
                    "Unknown package type: {}",
                    pkg_type
                ))),
            }
        }
        None => {
            tracing::warn!("Cross-distro package '{}' not found", package_name);
            Err(IiError::PackageNotFoundInRepo(
                package_name.to_string(),
                "Package not found in cross-distro package history".to_string(),
            ))
        }
    }
}
