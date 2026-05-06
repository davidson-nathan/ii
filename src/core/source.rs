//! Package Source Tracking Module
//!
//! This module defines package source types for tracking where packages come from.
//! It supports slots for packages that can have multiple versions installed.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Package source enumeration
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackageSource {
    /// Native package manager (apt, dnf, pacman, zypper, apk)
    #[default]
    Native,
    /// Cross-installed DEB package
    CrossDeb,
    /// Cross-installed RPM package
    CrossRpm,
    /// Cross-installed Zst package (Arch Linux)
    CrossZst,
    /// Tarball package
    Tar,
    /// GitHub release
    GitHub,
    /// GitLab release
    GitLab,
    /// AppImage package
    AppImage,
    /// Flatpak package
    Flatpak,
    /// URL-based package (direct URL install, no updates)
    Url,
}

impl PackageSource {
    /// Check if this source type supports slots
    pub fn supports_slots(&self) -> bool {
        match self {
            // Native packages - system PM controls everything, no slots
            PackageSource::Native => false,
            // Flatpak - has its own branch system
            PackageSource::Flatpak => false,
            // All others we control, can use slots
            PackageSource::CrossDeb
            | PackageSource::CrossRpm
            | PackageSource::CrossZst
            | PackageSource::Tar
            | PackageSource::GitHub
            | PackageSource::GitLab
            | PackageSource::AppImage
            | PackageSource::Url => true,
        }
    }

    /// Get the default slot name
    pub fn default_slot(&self) -> &'static str {
        "default"
    }

    /// Check if this is a native package
    pub fn is_native(&self) -> bool {
        matches!(self, PackageSource::Native)
    }

    /// Check if this is a cross-distro package (deb/rpm/zst)
    pub fn is_cross(&self) -> bool {
        matches!(
            self,
            PackageSource::CrossDeb | PackageSource::CrossRpm | PackageSource::CrossZst
        )
    }

    /// Check if this is a tarball package
    pub fn is_tar(&self) -> bool {
        matches!(self, PackageSource::Tar)
    }

    /// Get a human-readable name for the source
    pub fn display_name(&self) -> &'static str {
        match self {
            PackageSource::Native => "Native",
            PackageSource::CrossDeb => "Cross-DEB",
            PackageSource::CrossRpm => "Cross-RPM",
            PackageSource::CrossZst => "Cross-Zst",
            PackageSource::Tar => "Tarball",
            PackageSource::GitHub => "GitHub",
            PackageSource::GitLab => "GitLab",
            PackageSource::AppImage => "appimage",
            PackageSource::Flatpak => "Flatpak",
            PackageSource::Url => "url",
        }
    }
}

impl fmt::Display for PackageSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

impl std::str::FromStr for PackageSource {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "native" => Ok(PackageSource::Native),
            "cross-deb" | "crossdeb" | "deb" => Ok(PackageSource::CrossDeb),
            "cross-rpm" | "crossrpm" | "rpm" => Ok(PackageSource::CrossRpm),
            "cross-zst" | "crosszst" | "zst" => Ok(PackageSource::CrossZst),
            "tar" | "tarball" => Ok(PackageSource::Tar),
            "github" | "git-github" => Ok(PackageSource::GitHub),
            "gitlab" | "git-gitlab" => Ok(PackageSource::GitLab),
            "appimage" => Ok(PackageSource::AppImage),
            "flatpak" => Ok(PackageSource::Flatpak),
            "url" => Ok(PackageSource::Url),
            _ => Err(format!("Unknown package source: {}", s)),
        }
    }
}

/// Slot information for a package
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotInfo {
    /// Package name
    pub name: String,
    /// Slot name
    pub slot: String,
    /// Package source
    pub source: PackageSource,
    /// Binary path
    pub binary_path: Option<String>,
    /// Version
    pub version: Option<String>,
}

impl SlotInfo {
    /// Generate binary name from package name and slot
    pub fn generate_binary_name(package_name: &str, slot: &str) -> String {
        if slot == "default" {
            package_name.to_string()
        } else {
            format!("{}-{}", package_name, slot)
        }
    }
}

/// Validate slot name (alphanumeric, dash, underscore)
pub fn validate_slot_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Slot name cannot be empty".to_string());
    }

    if name.len() > 50 {
        return Err("Slot name too long (max 50 characters)".to_string());
    }

    // Check for valid characters (alphanumeric, dash, underscore, dot)
    let is_valid = name
        .chars()
        .all(|c| c.is_alphanumeric() || c == '-' || c == '_' || c == '.');

    if !is_valid {
        return Err(
            "Slot name can only contain alphanumeric characters, dashes, underscores, and dots"
                .to_string(),
        );
    }

    // Reserved names
    if name == "default" {
        return Err("'default' is a reserved slot name".to_string());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_package_source_supports_slots() {
        assert!(!PackageSource::Native.supports_slots());
        assert!(!PackageSource::Flatpak.supports_slots());
        assert!(PackageSource::CrossDeb.supports_slots());
        assert!(PackageSource::CrossRpm.supports_slots());
        assert!(PackageSource::Tar.supports_slots());
        assert!(PackageSource::GitHub.supports_slots());
        assert!(PackageSource::GitLab.supports_slots());
        assert!(PackageSource::AppImage.supports_slots());
    }

    #[test]
    fn test_package_source_from_str() {
        assert_eq!(
            "native".parse::<PackageSource>().unwrap(),
            PackageSource::Native
        );
        assert_eq!(
            "cross-deb".parse::<PackageSource>().unwrap(),
            PackageSource::CrossDeb
        );
        assert_eq!(
            "github".parse::<PackageSource>().unwrap(),
            PackageSource::GitHub
        );
        assert!("invalid".parse::<PackageSource>().is_err());
    }

    #[test]
    fn test_package_source_display() {
        assert_eq!(PackageSource::Native.to_string(), "Native");
        assert_eq!(PackageSource::CrossDeb.to_string(), "Cross-DEB");
        assert_eq!(PackageSource::Flatpak.to_string(), "Flatpak");
    }

    #[test]
    fn test_validate_slot_name() {
        assert!(validate_slot_name("nightly").is_ok());
        assert!(validate_slot_name("v1.0.0").is_ok());
        assert!(validate_slot_name("beta_2").is_ok());
        assert!(validate_slot_name("").is_err());
        assert!(validate_slot_name("default").is_err());
        assert!(validate_slot_name("test@invalid").is_err());
    }

    #[test]
    fn test_generate_binary_name() {
        assert_eq!(
            SlotInfo::generate_binary_name("firefox", "default"),
            "firefox"
        );
        assert_eq!(
            SlotInfo::generate_binary_name("firefox", "nightly"),
            "firefox-nightly"
        );
        assert_eq!(SlotInfo::generate_binary_name("go", "1.21"), "go-1.21");
    }
}
