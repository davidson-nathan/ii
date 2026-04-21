//! Distribution-specific backends for cross-format package installation
//!
//! This module provides backends for different Linux distributions to handle
//! cross-format package installation. Each backend knows how to convert foreign
//! package formats into the native format for its distribution.
//!
//! ## Supported Distributions
//!
//! - **Arch Linux**: Full support for DEB → PKGBUILD, RPM → PKGBUILD, ZST (native)
//! - **Debian/Ubuntu**: Stub only (not supported yet)
//! - **Fedora/RHEL**: Stub only (not supported yet)
//!
//! ## Architecture
//!
//! Each backend implements the `CrossDistroBackend` trait, which provides:
//! - `install_native()`: Install a package in the distro's native format
//! - `install_cross_deb()`: Convert and install DEB packages
//! - `install_cross_rpm()`: Convert and install RPM packages
//! - `install_cross_zst()`: Install ZST packages (Arch native format)

use crate::backends::native::detect::Distro;
use crate::config::{Config, RepoConfig};
use crate::core::errors::{IiError, Result};
use std::path::Path;

pub mod arch;

/// Trait for distribution-specific cross-format installation backends
///
/// This trait defines the interface that all distribution backends must implement.
/// Each backend knows how to handle both native packages and foreign formats.
pub trait CrossDistroBackend: Send + Sync {
    /// Get the human-readable label for this distribution
    fn distro_label(&self) -> &'static str;

    /// Check if this backend supports the current distribution
    fn supports_current_distro(&self) -> bool;

    /// Install a package in the distribution's native format
    ///
    /// This is called when the package format matches the distribution's native format.
    /// For example, installing a `.zst` package on Arch Linux.
    ///
    /// # Arguments
    /// * `config` - Application configuration
    /// * `package_path` - Path to the package file
    fn install_native(&self, config: &Config, package_path: &Path) -> Result<()>;

    /// Install a cross-format package from a repository
    ///
    /// This is called when installing from a configured repository where the
    /// package format differs from the distribution's native format.
    ///
    /// # Arguments
    /// * `config` - Application configuration
    /// * `repo` - Repository configuration
    /// * `package_url` - URL to download the package from
    /// * `package_name` - Name of the package
    /// * `package_version` - Version of the package
    fn install_cross_repo(
        &self,
        config: &Config,
        repo: &RepoConfig,
        package_url: &str,
        package_name: &str,
        package_version: &str,
    ) -> Result<()>;

    /// Install a local DEB package (cross-format)
    ///
    /// # Arguments
    /// * `config` - Application configuration
    /// * `package_path` - Path to the local .deb file
    fn install_cross_deb(&self, config: &Config, package_path: &Path) -> Result<()>;

    /// Install a local RPM package (cross-format)
    ///
    /// # Arguments
    /// * `config` - Application configuration
    /// * `package_path` - Path to the local .rpm file
    fn install_cross_rpm(&self, config: &Config, package_path: &Path) -> Result<()>;

    /// Install a local ZST package (native Arch format)
    ///
    /// # Arguments
    /// * `config` - Application configuration
    /// * `package_path` - Path to the local .pkg.tar.zst file
    fn install_cross_zst(&self, config: &Config, package_path: &Path) -> Result<()>;
}

/// Get the appropriate backend for the current distribution
///
/// This function detects the current Linux distribution and returns the
/// corresponding backend implementation.
///
/// # Returns
/// A boxed trait object implementing `CrossDistroBackend`
///
/// # Errors
/// Returns an error if the distribution cannot be detected or is not supported
pub fn backend_for_current_distro() -> Result<Box<dyn CrossDistroBackend>> {
    let distro = Distro::detect()?;

    let backend: Box<dyn CrossDistroBackend> = match distro {
        Distro::Arch | Distro::Manjaro | Distro::EndeavourOS => {
            tracing::info!("Using Arch Linux backend for cross-format installation");
            Box::new(arch::ArchBackend)
        }
        Distro::Debian | Distro::Ubuntu | Distro::LinuxMint | Distro::Pop => {
            tracing::info!("Debian/Ubuntu backend: Cross-format installation not supported yet");
            Box::new(arch::DebianStub)
        }
        Distro::Fedora | Distro::RHEL | Distro::CentOS | Distro::Rocky | Distro::Alma => {
            tracing::info!("Fedora/RHEL backend: Cross-format installation not supported yet");
            Box::new(arch::FedoraStub)
        }
        Distro::OpenSUSE => {
            tracing::info!("openSUSE backend: Cross-format installation not supported yet");
            Box::new(arch::OpenSUSEStub)
        }
        _ => {
            return Err(IiError::UnsupportedOperation(format!(
                "Cross-distro installation is not supported for this distribution. \
                 Currently supported: Arch Linux (DEB/RPM/ZST). \
                 Debian/Ubuntu/Fedora: Not supported yet."
            )))
        }
    };

    Ok(backend)
}

/// Install a package using the appropriate backend for the current distribution
///
/// This is a convenience function that detects the current distribution and
/// routes the installation to the appropriate backend.
///
/// # Arguments
/// * `config` - Application configuration
/// * `repo` - Repository configuration (for repo installs)
/// * `package_url` - URL to the package (for repo installs)
/// * `package_path` - Local path to the package (for local installs)
/// * `package_name` - Name of the package
/// * `package_version` - Version of the package
/// * `format` - Package format ("deb", "rpm", "zst")
/// * `is_native_format` - Whether the format is native to this distribution
///
/// # Returns
/// Ok(()) on success, Err on failure
pub fn install_with_distro_backend(
    config: &Config,
    repo: Option<&RepoConfig>,
    package_url: Option<&str>,
    package_path: Option<&Path>,
    package_name: &str,
    package_version: &str,
    format: &str,
    is_native_format: bool,
) -> Result<()> {
    let backend = backend_for_current_distro()?;

    // If the format is native to this distribution, use the native installer
    if is_native_format {
        if let Some(path) = package_path {
            tracing::info!(
                "Installing native {} package on {}",
                format,
                backend.distro_label()
            );
            return backend.install_native(config, path);
        }
    }

    // For cross-format installation
    match (repo, package_url, package_path, format) {
        // Repository installation (cross-format)
        (Some(repo_config), Some(url), _, _) => {
            tracing::info!(
                "Installing {} package from repository on {} (cross-format)",
                format,
                backend.distro_label()
            );
            backend.install_cross_repo(config, repo_config, url, package_name, package_version)
        }
        // Local file installation (cross-format)
        (_, _, Some(path), "deb") => {
            tracing::info!(
                "Installing local DEB package on {} (cross-format)",
                backend.distro_label()
            );
            backend.install_cross_deb(config, path)
        }
        (_, _, Some(path), "rpm") => {
            tracing::info!(
                "Installing local RPM package on {} (cross-format)",
                backend.distro_label()
            );
            backend.install_cross_rpm(config, path)
        }
        (_, _, Some(path), "zst") => {
            tracing::info!("Installing local ZST package on {}", backend.distro_label());
            backend.install_cross_zst(config, path)
        }
        _ => Err(IiError::InvalidOperation(format!(
            "Invalid installation parameters for {} format",
            format
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backend_detection() {
        // This test will pass on any supported distribution
        match backend_for_current_distro() {
            Ok(backend) => {
                println!("Detected backend: {}", backend.distro_label());
                assert!(backend.supports_current_distro());
            }
            Err(e) => {
                println!(
                    "Backend detection failed (expected on unsupported distros): {}",
                    e
                );
            }
        }
    }
}
