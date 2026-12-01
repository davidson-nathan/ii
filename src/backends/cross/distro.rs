//! Distribution-specific backends for cross-format package installation
//!
//! This module provides backends for different Linux distributions to handle
//! cross-format package installation. Each backend knows how to convert foreign
//! package formats into the native format for its distribution.
//!
//! ## Supported Distributions
//!
//! - **Arch Linux**: Full support for DEB → PKGBUILD, RPM → PKGBUILD, ZST (native)
//! - **Debian/Ubuntu**: Native DEB, managed foreign RPM/ZST
//! - **Fedora/RHEL**: Native RPM, managed foreign DEB/ZST
//! - **openSUSE**: Native RPM, managed foreign DEB/ZST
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
use crate::cli::prompts::PromptBehavior;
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
    /// Controls replace/overwrite prompts when files are already installed.
    pub prompt_behavior: PromptBehavior,
    /// Optional full package metadata from the repo/caller (deps, url, checksum).
    pub package_meta: Option<crate::core::models::package_info::PackageInfo>,
}

pub mod arch;
pub mod family;
pub mod managed;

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
    /// * `prompt_behavior` - Replace/overwrite confirmation policy
    fn install_native(
        &self,
        config: &Config,
        package_path: &Path,
        prompt_behavior: PromptBehavior,
    ) -> Result<()>;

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
    /// * `prompt_behavior` - Replace/overwrite confirmation policy
    /// * `package_meta` - Optional full metadata (deps, url, checksum) from the repo
    fn install_cross_repo(
        &self,
        config: &Config,
        repo: &RepoConfig,
        package_url: &str,
        package_name: &str,
        package_version: &str,
        prompt_behavior: PromptBehavior,
        package_meta: Option<&crate::core::models::package_info::PackageInfo>,
    ) -> Result<()>;

    /// Install a local DEB package (cross-format)
    ///
    /// # Arguments
    /// * `config` - Application configuration
    /// * `package_path` - Path to the local .deb file
    /// * `package_name` - Preferred package name (from repo/spec; may be refined from file metadata)
    /// * `package_version` - Preferred version string
    /// * `prompt_behavior` - Replace/overwrite confirmation policy
    fn install_cross_deb(
        &self,
        config: &Config,
        package_path: &Path,
        package_name: &str,
        package_version: &str,
        prompt_behavior: PromptBehavior,
        package_meta: Option<&crate::core::models::package_info::PackageInfo>,
    ) -> Result<()>;

    /// Install a local RPM package (cross-format)
    ///
    /// # Arguments
    /// * `config` - Application configuration
    /// * `package_path` - Path to the local .rpm file
    /// * `package_name` - Preferred package name (from repo/spec; may be refined from file metadata)
    /// * `package_version` - Preferred version string
    /// * `prompt_behavior` - Replace/overwrite confirmation policy
    /// * `package_meta` - Optional full metadata (deps, url, checksum) from the repo
    fn install_cross_rpm(
        &self,
        config: &Config,
        package_path: &Path,
        package_name: &str,
        package_version: &str,
        prompt_behavior: PromptBehavior,
        package_meta: Option<&crate::core::models::package_info::PackageInfo>,
    ) -> Result<()>;

    /// Install a local ZST package (native Arch format)
    ///
    /// # Arguments
    /// * `config` - Application configuration
    /// * `package_path` - Path to the local .pkg.tar.zst file
    /// * `prompt_behavior` - Replace/overwrite confirmation policy
    fn install_cross_zst(
        &self,
        config: &Config,
        package_path: &Path,
        prompt_behavior: PromptBehavior,
    ) -> Result<()>;
}

/// Select the backend for a detected distribution.
///
/// # Errors
/// Returns an error if the distribution is not supported
fn backend_for_distro(distro: Distro) -> Result<Box<dyn CrossDistroBackend>> {
    match distro {
        Distro::Arch | Distro::Manjaro | Distro::EndeavourOS => {
            tracing::info!("Using Arch Linux backend for cross-format installation");
            Ok(Box::new(arch::ArchBackend))
        }
        Distro::Debian | Distro::Ubuntu | Distro::LinuxMint | Distro::Pop => {
            tracing::info!("Debian/Ubuntu backend: native DEB, managed foreign RPM/ZST");
            Ok(Box::new(family::DebianBackend))
        }
        Distro::Fedora | Distro::RHEL | Distro::CentOS | Distro::Rocky | Distro::Alma => {
            tracing::info!("Fedora/RHEL backend: native RPM, managed foreign DEB/ZST");
            Ok(Box::new(family::FedoraBackend))
        }
        Distro::OpenSUSE | Distro::SUSE | Distro::SLED | Distro::SLES => {
            tracing::info!("openSUSE backend: native RPM, managed foreign DEB/ZST");
            Ok(Box::new(family::OpenSuseBackend))
        }
        _ => Err(IiError::UnsupportedOperation(
            "Cross-distro installation is not supported for this distribution. \
             Supported families: Arch, Debian/Ubuntu, Fedora/RHEL, and openSUSE."
                .to_string(),
        )),
    }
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
    backend_for_distro(distro)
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
            return backend.install_native(params.config, path, params.prompt_behavior);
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
                params.prompt_behavior,
                params.package_meta.as_ref(),
            )
        }
        // Local file installation (cross-format)
        (_, _, Some(path), "deb") => {
            tracing::info!(
                "Installing local DEB package on {} (cross-format)",
                backend.distro_label()
            );
            backend.install_cross_deb(
                params.config,
                path,
                params.package_name,
                params.package_version,
                params.prompt_behavior,
                params.package_meta.as_ref(),
            )
        }
        (_, _, Some(path), "rpm") => {
            tracing::info!(
                "Installing local RPM package on {} (cross-format)",
                backend.distro_label()
            );
            backend.install_cross_rpm(
                params.config,
                path,
                params.package_name,
                params.package_version,
                params.prompt_behavior,
                params.package_meta.as_ref(),
            )
        }
        (_, _, Some(path), "zst") => {
            tracing::info!("Installing local ZST package on {}", backend.distro_label());
            backend.install_cross_zst(params.config, path, params.prompt_behavior)
        }
        _ => Err(IiError::InvalidOperation(format!(
            "Invalid installation parameters for {} format",
            params.format
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::backend_for_distro;
    use crate::backends::native::detect::Distro;

    #[test]
    fn suse_family_routes_to_opensuse_backend() {
        for distro in [Distro::OpenSUSE, Distro::SUSE, Distro::SLED, Distro::SLES] {
            let backend = backend_for_distro(distro).expect("SUSE family must be supported");
            assert_eq!(backend.distro_label(), "openSUSE");
            assert!(backend.supports_current_distro());
        }
    }

    #[test]
    fn debian_and_fedora_families_route_to_family_backends() {
        for distro in [
            Distro::Debian,
            Distro::Ubuntu,
            Distro::LinuxMint,
            Distro::Pop,
        ] {
            let backend = backend_for_distro(distro).expect("Debian family must be supported");
            assert_eq!(backend.distro_label(), "Debian/Ubuntu");
        }
        for distro in [
            Distro::Fedora,
            Distro::RHEL,
            Distro::CentOS,
            Distro::Rocky,
            Distro::Alma,
        ] {
            let backend = backend_for_distro(distro).expect("Fedora family must be supported");
            assert_eq!(backend.distro_label(), "Fedora/RHEL");
        }
    }

    #[test]
    fn alpine_is_not_supported() {
        assert!(backend_for_distro(Distro::Alpine).is_err());
    }
}
