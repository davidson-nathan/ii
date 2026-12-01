//! Cross-distro package removal functions
//!
//! This module provides functions for removing cross-distro packages,
//! including support for DEB, RPM, tarball, and Git release packages.

use crate::cli::output::Output;
use crate::cli::render::non_native::print_remove_result;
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
        // The package may be installed in a named slot (e.g. --slot t3code)
        // rather than the default slot. Look up the installed git slots for
        // this repo and remove each one.
        let installed = history.list_packages().unwrap_or_default();
        let git_slots: Vec<String> = installed
            .iter()
            .filter(|p| {
                p.name.eq_ignore_ascii_case(&target.repo) && p.source.to_lowercase().contains("git")
            })
            .map(|p| p.slot.clone())
            .collect();

        if git_slots.is_empty() {
            crate::app::git::remove_git_package(history, &target.repo, None)?;
        } else {
            for slot in git_slots {
                crate::app::git::remove_git_package(history, &target.repo, Some(&slot))?;
            }
        }
        let out = Output::new();
        print_remove_result(&out, &target.repo, Some("git"));
        return Ok(());
    }

    if pkg_type == "url" {
        // URL package removal - user-local, no root needed
        tracing::debug!("URL remove handler for: {}", package_spec);
        let (_, inner) = crate::app::workflow::parse_cross_package_prefix(package_spec);
        let (package_name, slot_name) = if let Some((n, s)) = inner.split_once('@') {
            (n.to_string(), s.to_string())
        } else {
            (inner.to_string(), "default".to_string())
        };
        tracing::debug!("Parsed: name={}, slot={}", package_name, slot_name);

        let is_root = crate::security::Security::is_root();

        // Determine paths based on package name and slot
        let install_root = if is_root {
            PathBuf::from("/opt/ii/apps")
        } else {
            dirs::data_local_dir()
                .unwrap_or_else(|| PathBuf::from("~/.local/share"))
                .join("ii/apps")
        };
        let install_dir = if slot_name == "default" {
            install_root.join(&package_name)
        } else {
            install_root.join(format!("{}-{}", package_name, slot_name))
        };

        let bin_dir = if is_root {
            PathBuf::from("/usr/local/bin")
        } else {
            dirs::home_dir()
                .unwrap_or_else(|| PathBuf::from("/tmp"))
                .join(".local/bin")
        };
        let launcher_name = if slot_name == "default" {
            package_name.clone()
        } else {
            format!("{}-{}", package_name, slot_name)
        };
        let launcher_path = bin_dir.join(&launcher_name);

        // Try to find in database first - search for matching name AND source
        let all_packages = history.list_packages().unwrap_or_default();
        tracing::debug!("Looking for {} with source=url", package_name);
        for p in &all_packages {
            tracing::debug!("Found: {} source={} slot={}", p.name, p.source, p.slot);
        }
        let pkg_info = all_packages.into_iter().find(|p| {
            p.name.to_lowercase() == package_name.to_lowercase() && p.source.to_lowercase() == "url"
        });

        if let Some(info) = pkg_info {
            // Package is in database - use its data
            let actual_name = &info.name;
            let actual_slot = &info.slot;

            // Remove launcher
            if launcher_path.exists() || launcher_path.symlink_metadata().is_ok() {
                let _ = std::fs::remove_file(&launcher_path);
            }

            // Remove desktop entry (managed + legacy system paths)
            remove_managed_desktop_entry(actual_name, actual_slot, is_root);

            // Remove install directory
            if install_dir.exists() {
                std::fs::remove_dir_all(&install_dir)
                    .map_err(crate::core::errors::IiError::IoError)?;
            }

            // Record removal
            history.record_remove_for_installed(actual_name, Some(&info.slot))?;
            history.remove_package(actual_name)?;

            let out = Output::new();
            print_remove_result(&out, actual_name, Some("url"));
            return Ok(());
        } else {
            // Package not in database - try to remove anyway based on filesystem
            // This handles packages installed with older code that didn't record in DB
            tracing::debug!("Package not in DB, trying filesystem fallback");
            let mut removed_something = false;

            // Remove launcher if exists
            if launcher_path.exists() || launcher_path.symlink_metadata().is_ok() {
                std::fs::remove_file(&launcher_path)
                    .map_err(crate::core::errors::IiError::IoError)?;
                removed_something = true;
            }

            // Remove desktop entry if exists (managed + legacy system paths)
            if remove_managed_desktop_entry(&package_name, &slot_name, is_root) {
                removed_something = true;
            }

            // Remove install directory if exists
            if install_dir.exists() {
                std::fs::remove_dir_all(&install_dir)
                    .map_err(crate::core::errors::IiError::IoError)?;
                removed_something = true;
            }

            if removed_something {
                let out = Output::new();
                print_remove_result(&out, &package_name, Some("url"));
                return Ok(());
            }

            return Err(IiError::PackageNotInstalled(package_name));
        }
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

                    // Remove desktop entry: prefer recorded path, then managed + legacy dirs
                    if let Some(ref path) = pkg_info.desktop_entry_path {
                        let desktop_entry_path = PathBuf::from(path);
                        if desktop_entry_path.exists() {
                            std::fs::remove_file(&desktop_entry_path).to_io_result()?;
                            tracing::info!(
                                "Removed desktop entry: {}",
                                desktop_entry_path.display()
                            );
                        }
                    } else {
                        let is_root = crate::security::Security::is_root();
                        remove_managed_desktop_entry(actual_name, &pkg_info.slot, is_root);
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

                    print_remove_result(&out, actual_name, Some("tar"));
                    Ok(())
                }
                "deb" | "rpm" | "zst" => {
                    let out = Output::new();
                    if pkg_type == "zst"
                        || pkg_info.install_dir.as_deref().is_some_and(|path| {
                            path.starts_with("/opt/ii/apps/")
                                || path.contains("/.local/share/ii/apps/")
                        })
                    {
                        let install_dir = pkg_info
                            .install_dir
                            .as_deref()
                            .map(PathBuf::from)
                            .ok_or_else(|| {
                                IiError::PackageOperationFailed(
                                    "Managed package has no recorded install directory".to_string(),
                                )
                            })?;
                        crate::backends::cross::distro::managed::remove_managed(&install_dir)?;
                        history.record_remove_for_installed(actual_name, Some(&pkg_info.slot))?;
                        history.remove_package(actual_name)?;
                        print_remove_result(&out, actual_name, Some(pkg_type));
                        return Ok(());
                    }

                    // Native DEB/RPM removal uses the host package manager.
                    // Root runs the manager directly; sudo is only needed when
                    // the current user is not root.
                    let is_root = crate::security::Security::is_root();
                    if !is_root {
                        return Err(IiError::PrivilegeError(
                            format!("Removing {} package '{}' requires root privileges. Please run with sudo.",
                                pkg_type.to_uppercase(), package_name)
                        ));
                    }

                    // For DEB/RPM, we use the native package manager to remove
                    let pm = crate::backends::native::PackageManagerExecutor::new(config)?
                        .with_animation(config.loading_animation());
                    let pm = if is_root { pm } else { pm.with_sudo() };

                    match pm.remove(std::slice::from_ref(&package_name)).await {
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
                            print_remove_result(&out, &package_name, Some(pkg_type));
                            Ok(())
                        }
                        Err(e) => {
                            tracing::debug!(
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
        None => Err(IiError::PackageNotFoundInRepo(
            package_name.to_string(),
            "Package not found in installed packages".to_string(),
        )),
    }
}

/// Remove an ii-managed `.desktop` entry from managed and legacy application dirs.
///
/// Returns `true` if at least one file was removed.
fn remove_managed_desktop_entry(package_name: &str, slot: &str, is_root: bool) -> bool {
    use crate::app::common::desktop;

    let filename = desktop::entry_filename(
        package_name,
        if slot == "default" { None } else { Some(slot) },
    );

    let mut candidates = Vec::new();
    if let Ok(managed) = desktop::managed_applications_dir(is_root) {
        candidates.push(managed.join(&filename));
    }
    candidates.push(PathBuf::from(desktop::SYSTEM_APPLICATIONS_DIR).join(&filename));
    candidates.push(PathBuf::from(desktop::LOCAL_SYSTEM_APPLICATIONS_DIR).join(&filename));
    if let Some(user) = dirs::data_dir().map(|p| p.join("applications").join(&filename)) {
        candidates.push(user);
    }

    let mut removed = false;
    for path in candidates {
        if path.exists() && std::fs::remove_file(&path).is_ok() {
            tracing::info!("Removed desktop entry: {}", path.display());
            removed = true;
        }
    }
    removed
}
