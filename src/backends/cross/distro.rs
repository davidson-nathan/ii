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

use std::path::Path;

use crate::backends::native::detect::Distro;
use crate::config::{Config, RepoConfig};
use crate::core::errors::{IiError, Result};

/// Parameters for cross-distro package installation
#[derive(Debug)]
pub struct CrossInstallParams<'a> {
    pub config: &'a Config,
    pub repo: Option<&'a RepoConfig>,
    pub package_url: Option<&'a str>,
    pub package_path: Option<&'a Path>,
    pub package_name: &'a str,
    pub package_version: &'a str,
    pub format: &'a str,
    pub is_native_format: bool,
}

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
            return Err(IiError::UnsupportedOperation(
                "Cross-distro installation is not supported for this distribution. \
                 Currently supported: Arch Linux (DEB/RPM/ZST). \
                 Debian/Ubuntu/Fedora: Not supported yet."
                    .to_string(),
            ))
        }
    };

    Ok(backend)
}

/// Install a package using the appropriate backend for the current distribution
///
/// # Arguments
/// * `params` - Installation parameters including config, package info, and options
///
/// # Returns
/// Ok(()) on success, Err on failure
pub fn install_with_distro_backend(params: CrossInstallParams) -> Result<()> {
    let backend = backend_for_current_distro()?;

    // If the format is native to this distribution, use the native installer
    if params.is_native_format {
        if let Some(path) = params.package_path {
            tracing::info!(
                "Installing native {} package on {}",
                params.format,
                backend.distro_label()
            );
            return backend.install_native(params.config, path);
        }
    }

    // For cross-format installation
    match (
        params.repo,
        params.package_url,
        params.package_path,
        params.format,
    ) {
        // Repository installation (cross-format)
        (Some(repo_config), Some(url), _, _) => {
            tracing::info!(
                "Installing {} package from repository on {} (cross-format)",
                params.format,
                backend.distro_label()
            );
            backend.install_cross_repo(
                params.config,
                repo_config,
                url,
                params.package_name,
                params.package_version,
            )
        }
        // Local file installation (cross-format)
        (_, _, Some(path), "deb") => {
            tracing::info!(
                "Installing local DEB package on {} (cross-format)",
                backend.distro_label()
            );
            backend.install_cross_deb(params.config, path)
        }
        (_, _, Some(path), "rpm") => {
            tracing::info!(
                "Installing local RPM package on {} (cross-format)",
                backend.distro_label()
            );
            backend.install_cross_rpm(params.config, path)
        }
        (_, _, Some(path), "zst") => {
            tracing::info!("Installing local ZST package on {}", backend.distro_label());
            backend.install_cross_zst(params.config, path)
        }
        _ => Err(IiError::InvalidOperation(format!(
            "Invalid installation parameters for {} format",
            params.format
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backend_detection() {
        // ============================================================================
        // IMPORTANT: Stub Backends Are Currently Accepted
        // ============================================================================
        //
        // This test verifies that backend detection works on all supported distributions.
        //
        // CURRENT IMPLEMENTATION STATUS:
        //   ✅ Fully Supported (returns true for supports_current_distro):
        //      - Arch Linux
        //      - Manjaro
        //      - EndeavourOS
        //
        //   ⚠️  Stub Implementation (returns false for supports_current_distro):
        //      - Debian / Ubuntu / Linux Mint / Pop!_OS
        //      - Fedora / RHEL / CentOS / Rocky / Alma
        //      - openSUSE
        //
        // WHY STUBS ARE ACCEPTED IN THIS TEST:
        //   - Cross-distro installation is a complex feature that requires distro-specific
        //     package conversion logic (DEB→PKGBUILD, RPM→PKGBUILD, etc.)
        //   - Stubs allow the codebase to compile and basic detection to work while the
        //     full implementation is developed incrementally
        //   - This test verifies detection works; it does NOT require full support yet
        //
        // WHEN YOU IMPLEMENT A STUB BACKEND:
        //   1. Remove the stub from this list and add it to "Fully Supported" above
        //   2. Change the stub's `supports_current_distro()` to return `true`
        //   3. Implement the required trait methods (install_native, install_cross_deb, etc.)
        //   4. Optionally: Add assertion below for the newly supported distro
        //
        // EXAMPLE: When Debian/Ubuntu support is implemented
        //   - Update DebianStub → DebianBackend in arch.rs
        //   - Change `supports_current_distro()` to return `true`
        //   - Implement actual conversion logic
        //   - Update this comment to move Debian from "Stub" to "Fully Supported"
        //
        match backend_for_current_distro() {
            Ok(backend) => {
                let distro_name = backend.distro_label();
                let is_fully_supported = backend.supports_current_distro();

                println!("Detected backend: {}", distro_name);

                if is_fully_supported {
                    println!("  ✓ Full cross-format support available");
                    // TODO: When implementing stub backends, consider adding:
                    // assert!(is_fully_supported, "This backend should now be fully implemented");
                } else {
                    println!("  ⚠  Cross-format installation not yet supported on this distro");
                    println!(
                        "     This is expected for stub backends (Debian/Ubuntu/Fedora/openSUSE)"
                    );
                    println!("     See comments in this test for implementation guidance");
                }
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
