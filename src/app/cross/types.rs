//! Types for cross-distro package installation
//!
//! This module contains the core types used for cross-distro package management,
//! including installation options, result types, and package format enumerations.

use crate::cli::prompts::PromptBehavior;

/// Options for direct package installation
///
/// Used when installing packages with explicit type prefixes (e.g., "deb:", "rpm:", "tar:").
/// This bypasses the normal install system and goes directly to cross-package operations.
#[derive(Debug, Clone, Copy)]
pub struct DirectInstallOptions<'a> {
    /// Git installation options
    pub git_options: &'a crate::app::git::GitInstallOptions,
    /// Optional slot name for versioned installations
    pub slot: Option<&'a str>,
    /// Prompt behavior for user interactions
    pub prompt_behavior: PromptBehavior,
    /// Optional specific component to install (for multi-binary packages)
    pub component: Option<&'a str>,
    /// Whether to link all executables (for language toolchains)
    pub link_all: bool,
    /// Desktop entry creation preference: None=prompt, Some(true)=always, Some(false)=never
    pub create_desktop: Option<bool>,
}

/// Package format enumeration
///
/// Represents the different package formats supported by cross-distro installation.
/// The Zst variant is reserved for future use (Phase 11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageFormat {
    /// DEB package format (Debian-based systems)
    Deb,
    /// RPM package format (Red Hat-based systems)
    Rpm,
    /// Tarball archive format
    Tarball,
    /// Zstandard compressed archive (Phase 11 support)
    Zst,
}

impl PackageFormat {
    /// Get the file extension for this package format
    pub fn extension(&self) -> &str {
        match self {
            PackageFormat::Deb => ".deb",
            PackageFormat::Rpm => ".rpm",
            PackageFormat::Tarball => ".tar.gz",
            PackageFormat::Zst => ".tar.zst",
        }
    }

    /// Get the string identifier for this package format
    pub fn as_str(&self) -> &str {
        match self {
            PackageFormat::Deb => "deb",
            PackageFormat::Rpm => "rpm",
            PackageFormat::Tarball => "tar",
            PackageFormat::Zst => "zst",
        }
    }
}

impl std::str::FromStr for PackageFormat {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "deb" => Ok(PackageFormat::Deb),
            "rpm" => Ok(PackageFormat::Rpm),
            "tar" | "tarball" => Ok(PackageFormat::Tarball),
            "zst" | "zstd" => Ok(PackageFormat::Zst),
            _ => Err(format!("Unknown package format: {}", s)),
        }
    }
}

/// Result of a cross-distro package installation
///
/// Contains all the information about an installed package,
/// including paths and metadata.
#[derive(Debug, Clone)]
pub struct CrossInstallResult {
    /// Package name
    pub name: String,
    /// Package version
    pub version: String,
    /// Installation directory path
    pub install_dir: Option<String>,
    /// Launcher script path
    pub launcher_path: Option<String>,
    /// Desktop entry file path
    pub desktop_entry_path: Option<String>,
}

/// Result of a tarball installation
///
/// Contains detailed information about a tarball package installation.
#[derive(Debug, Clone)]
pub struct TarballInstallResult {
    /// Installation directory path
    pub install_dir: std::path::PathBuf,
    /// Launcher script path
    pub launcher_path: std::path::PathBuf,
    /// Desktop entry file path (optional)
    pub desktop_entry_path: Option<std::path::PathBuf>,
    /// Number of extracted files
    pub extracted_files: u64,
    /// Total size of extracted files in bytes
    pub extracted_size_bytes: u64,
}

/// Zst package information (Arch Linux format)
///
/// Contains metadata about a .zst package for cross-distro installation.
#[derive(Debug, Clone)]
pub struct ZstPackageInfo {
    /// Package name
    pub name: String,
    /// Package version
    pub version: String,
    /// Compression algorithm (typically "zstd")
    pub compression: String,
    /// Target architecture (e.g., "x86_64", "aarch64")
    pub arch: String,
    /// Package size in bytes
    pub size_bytes: u64,
}

/// Locations for tarball package installation
///
/// Defines the default installation paths for tarball packages
/// based on system/user scope.
#[derive(Debug, Clone)]
pub struct TarballLocations {
    /// System-wide installation root
    pub app_root_system: std::path::PathBuf,
    /// User-specific installation root
    pub app_root_user: std::path::PathBuf,
    /// Binary directory for launcher scripts
    pub bin_dir: std::path::PathBuf,
    /// Desktop entry directory
    pub desktop_dir: std::path::PathBuf,
}

impl Default for TarballLocations {
    fn default() -> Self {
        Self {
            app_root_system: std::path::PathBuf::from("/opt/ii/apps"),
            app_root_user: dirs::data_local_dir()
                .unwrap_or_else(|| std::path::PathBuf::from("~/.local/share"))
                .join("ii/apps"),
            bin_dir: if crate::security::Security::is_root() {
                std::path::PathBuf::from("/usr/local/bin")
            } else {
                dirs::home_dir()
                    .unwrap_or_else(|| std::path::PathBuf::from("~"))
                    .join(".local/bin")
            },
            desktop_dir: if crate::security::Security::is_root() {
                std::path::PathBuf::from("/usr/local/share/applications")
            } else {
                dirs::data_dir()
                    .unwrap_or_else(|| std::path::PathBuf::from("~/.local/share"))
                    .join("applications")
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::*;

    #[test]
    fn test_package_format_extensions() {
        assert_eq!(PackageFormat::Deb.extension(), ".deb");
        assert_eq!(PackageFormat::Rpm.extension(), ".rpm");
        assert_eq!(PackageFormat::Tarball.extension(), ".tar.gz");
        assert_eq!(PackageFormat::Zst.extension(), ".tar.zst");
    }

    #[test]
    fn test_package_format_from_str() {
        assert_eq!(PackageFormat::from_str("deb"), Ok(PackageFormat::Deb));
        assert_eq!(PackageFormat::from_str("rpm"), Ok(PackageFormat::Rpm));
        assert_eq!(PackageFormat::from_str("tar"), Ok(PackageFormat::Tarball));
        assert_eq!(
            PackageFormat::from_str("tarball"),
            Ok(PackageFormat::Tarball)
        );
        assert_eq!(PackageFormat::from_str("zst"), Ok(PackageFormat::Zst));
        assert!(PackageFormat::from_str("unknown").is_err());
    }
}
