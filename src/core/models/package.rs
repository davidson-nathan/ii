//! Package type detection module
//!
//! This module provides functionality for detecting the type of package
//! based on its name or identifier (prefixes, suffixes, etc.).

use crate::core::errors::{IiError, Result};

/// Package type enumeration
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageType {
    /// Native package (apt, pacman, dnf, etc.)
    Native,
    /// Flatpak package (flatpak: prefix)
    Flatpak,
    /// AppImage package (.AppImage suffix)
    AppImage,
    /// Tarball archive (.tar.gz, .tar.xz, etc.)
    Tarball,
    /// Build from source (PKGBUILD)
    Build,
    /// Cross-distro package (deb:, rpm:, etc.)
    CrossDistro,
    /// Local .deb file
    DebFile,
    /// Local .rpm file
    RpmFile,
}

impl std::fmt::Display for PackageType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PackageType::Native => write!(f, "native"),
            PackageType::Flatpak => write!(f, "flatpak"),
            PackageType::AppImage => write!(f, "appimage"),
            PackageType::Tarball => write!(f, "tarball"),
            PackageType::Build => write!(f, "build"),
            PackageType::CrossDistro => write!(f, "cross-distro"),
            PackageType::DebFile => write!(f, ".deb file"),
            PackageType::RpmFile => write!(f, ".rpm file"),
        }
    }
}

impl PackageType {
    /// Detect package type from package string
    ///
    /// # Arguments
    ///
    /// * `package` - The package name or identifier
    ///
    /// # Returns
    ///
    /// The detected package type
    ///
    /// # Examples
    ///
    /// ```
    /// use ii::core::models::package::PackageType;
    ///
    /// assert_eq!(PackageType::detect("vim").unwrap(), PackageType::Native);
    /// assert_eq!(PackageType::detect("flatpak:com.spotify.Client").unwrap(), PackageType::Flatpak);
    /// assert_eq!(PackageType::detect("app.AppImage").unwrap(), PackageType::AppImage);
    /// assert_eq!(PackageType::detect("app.tar.gz").unwrap(), PackageType::Tarball);
    /// assert_eq!(PackageType::detect("deb:vscode").unwrap(), PackageType::CrossDistro);
    /// ```
    pub fn detect(package: &str) -> Result<Self> {
        if package.is_empty() {
            return Err(IiError::PackageTypeDetectionFailed(
                "Package name cannot be empty".to_string(),
            ));
        }

        // Check for prefixes first
        if package.starts_with("flatpak:") || package.starts_with("fpk:") {
            return Ok(PackageType::Flatpak);
        }
        if package.starts_with("appi:")
            || package.starts_with("appimage:")
            || package.starts_with("app:")
        {
            return Ok(PackageType::AppImage);
        }
        if package.starts_with("deb:")
            || package.starts_with("rpm:")
            || package.starts_with("tar:")
            || package.starts_with("tarball:")
            || package.starts_with("zst:")
            || package.starts_with("git:")
        {
            return Ok(PackageType::CrossDistro);
        }

        // Check for .deb file (local file or URL)
        if package.ends_with(".deb") {
            return Ok(PackageType::DebFile);
        }

        // Check for .rpm file (local file or URL)
        if package.ends_with(".rpm") {
            return Ok(PackageType::RpmFile);
        }

        let lower = package.to_ascii_lowercase();

        // Check for AppImage suffixes (plain filenames and URL query/fragment variants)
        if lower.ends_with(".appimage")
            || lower.contains(".appimage?")
            || lower.contains(".appimage#")
        {
            return Ok(PackageType::AppImage);
        }
        if lower.ends_with(".tar.gz")
            || lower.ends_with(".tar.xz")
            || lower.ends_with(".tar.bz2")
            || lower.ends_with(".tgz")
            || lower.ends_with(".tar")
        {
            return Ok(PackageType::Tarball);
        }

        // Check for PKGBUILD (build from source)
        if package == "PKGBUILD" || package.ends_with("/PKGBUILD") {
            return Ok(PackageType::Build);
        }

        // Default to native package
        Ok(PackageType::Native)
    }

    /// Get the default installation mode for this package type
    ///
    /// Returns the recommended installation mode based on the package type's
    /// natural behavior.
    pub fn default_mode(&self) -> InstallMode {
        match self {
            PackageType::Native => InstallMode::System,
            PackageType::Flatpak => InstallMode::User,
            PackageType::AppImage => InstallMode::User,
            PackageType::Tarball => InstallMode::User, // Default to User for safety
            PackageType::Build => InstallMode::User,   // Default to User for safety
            PackageType::CrossDistro => InstallMode::System,
            PackageType::DebFile => InstallMode::System,
            PackageType::RpmFile => InstallMode::System,
        }
    }

    /// Check if this package type requires sudo for installation
    pub fn requires_sudo(&self) -> bool {
        matches!(
            self,
            PackageType::Native
                | PackageType::CrossDistro
                | PackageType::DebFile
                | PackageType::RpmFile
        )
    }

    /// Check if this package type prefers user-local installation
    pub fn prefers_user_local(&self) -> bool {
        matches!(
            self,
            PackageType::Flatpak
                | PackageType::AppImage
                | PackageType::Tarball
                | PackageType::Build
        )
    }

    /// Check if this package type supports auto-detection based on sudo
    pub fn supports_auto_detect(&self) -> bool {
        // Technically all support detection, but this method was used to see if we CAN switch modes.
        matches!(self, PackageType::Tarball | PackageType::Build)
    }
    /// Extract the actual package name from a prefixed package string
    ///
    /// # Arguments
    ///
    /// * `package` - The package name or identifier (e.g., "tar:vscode", "deb:package")
    ///
    /// # Returns
    ///
    /// The actual package name without the prefix (e.g., "vscode", "package")
    ///
    /// # Examples
    ///
    /// ```
    /// use ii::core::models::package::PackageType;
    ///
    /// assert_eq!(PackageType::extract_package_name("tar:vscode"), "vscode");
    /// assert_eq!(PackageType::extract_package_name("deb:package"), "package");
    /// assert_eq!(PackageType::extract_package_name("flatpak:app.id"), "app.id");
    /// assert_eq!(PackageType::extract_package_name("vim"), "vim");
    /// ```
    pub fn extract_package_name(package: &str) -> &str {
        // Check for known prefixes and strip them
        if let Some(rest) = package.strip_prefix("flatpak:") {
            return rest;
        }
        if let Some(rest) = package.strip_prefix("fpk:") {
            return rest;
        }
        if let Some(rest) = package.strip_prefix("appi:") {
            return rest;
        }
        if let Some(rest) = package.strip_prefix("appimage:") {
            return rest;
        }
        if let Some(rest) = package.strip_prefix("app:") {
            return rest;
        }
        if let Some(rest) = package.strip_prefix("deb:") {
            return rest;
        }
        if let Some(rest) = package.strip_prefix("rpm:") {
            return rest;
        }
        if let Some(rest) = package.strip_prefix("tar:") {
            return rest;
        }
        if let Some(rest) = package.strip_prefix("tarball:") {
            return rest;
        }
        if let Some(rest) = package.strip_prefix("zst:") {
            return rest;
        }
        if let Some(rest) = package.strip_prefix("git:") {
            return rest;
        }

        // No prefix found, return as-is
        package
    }
}

/// Installation mode
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallMode {
    /// System-wide installation (requires sudo)
    System,
    /// User-local installation (no sudo required)
    User,
}

impl std::fmt::Display for InstallMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InstallMode::System => write!(f, "system-wide"),
            InstallMode::User => write!(f, "user-local"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_native_package() {
        assert_eq!(PackageType::detect("vim").unwrap(), PackageType::Native);
        assert_eq!(PackageType::detect("curl").unwrap(), PackageType::Native);
        assert_eq!(PackageType::detect("git").unwrap(), PackageType::Native);
    }

    #[test]
    fn test_detect_flatpak_package() {
        assert_eq!(
            PackageType::detect("flatpak:com.spotify.Client").unwrap(),
            PackageType::Flatpak
        );
        assert_eq!(
            PackageType::detect("flatpak:org.gimp.GIMP").unwrap(),
            PackageType::Flatpak
        );
    }

    #[test]
    fn test_detect_appimage_package() {
        assert_eq!(
            PackageType::detect("app.AppImage").unwrap(),
            PackageType::AppImage
        );
        assert_eq!(
            PackageType::detect("my-app-1.0-x86_64.AppImage").unwrap(),
            PackageType::AppImage
        );
        assert_eq!(
            PackageType::detect("https://example.com/firefox-123.0-x86_64.AppImage").unwrap(),
            PackageType::AppImage
        );
        assert_eq!(
            PackageType::detect("https://example.com/firefox.AppImage?download=1").unwrap(),
            PackageType::AppImage
        );
        assert_eq!(
            PackageType::detect("firefox-123.0-x86_64.appimage").unwrap(),
            PackageType::AppImage
        );
    }

    #[test]
    fn test_detect_tarball_package() {
        assert_eq!(
            PackageType::detect("app.tar.gz").unwrap(),
            PackageType::Tarball
        );
        assert_eq!(
            PackageType::detect("app.tar.xz").unwrap(),
            PackageType::Tarball
        );
        assert_eq!(
            PackageType::detect("app.tar.bz2").unwrap(),
            PackageType::Tarball
        );
        assert_eq!(
            PackageType::detect("app.tgz").unwrap(),
            PackageType::Tarball
        );
        assert_eq!(
            PackageType::detect("app.tar").unwrap(),
            PackageType::Tarball
        );
    }

    #[test]
    fn test_detect_cross_distro_package() {
        assert_eq!(
            PackageType::detect("deb:vscode").unwrap(),
            PackageType::CrossDistro
        );
        assert_eq!(
            PackageType::detect("rpm:vscode").unwrap(),
            PackageType::CrossDistro
        );
        assert_eq!(
            PackageType::detect("tarball:vscode").unwrap(),
            PackageType::CrossDistro
        );
        assert_eq!(
            PackageType::detect("git:https://github.com/sharkdp/bat").unwrap(),
            PackageType::CrossDistro
        );
    }

    #[test]
    fn test_detect_build_package() {
        assert_eq!(PackageType::detect("PKGBUILD").unwrap(), PackageType::Build);
        assert_eq!(
            PackageType::detect("/path/to/PKGBUILD").unwrap(),
            PackageType::Build
        );
    }

    #[test]
    fn test_detect_empty_package() {
        assert!(PackageType::detect("").is_err());
    }

    #[test]
    fn test_default_mode() {
        assert_eq!(PackageType::Native.default_mode(), InstallMode::System);
        assert_eq!(PackageType::Flatpak.default_mode(), InstallMode::User);
        assert_eq!(PackageType::AppImage.default_mode(), InstallMode::User);
        assert_eq!(PackageType::Tarball.default_mode(), InstallMode::User);
        assert_eq!(PackageType::Build.default_mode(), InstallMode::User);
        assert_eq!(PackageType::CrossDistro.default_mode(), InstallMode::System);
    }

    #[test]
    fn test_requires_sudo() {
        assert!(PackageType::Native.requires_sudo());
        assert!(!PackageType::Flatpak.requires_sudo());
        assert!(!PackageType::AppImage.requires_sudo());
        assert!(!PackageType::Tarball.requires_sudo());
        assert!(!PackageType::Build.requires_sudo());
        assert!(PackageType::CrossDistro.requires_sudo());
    }

    #[test]
    fn test_prefers_user_local() {
        assert!(!PackageType::Native.prefers_user_local());
        assert!(PackageType::Flatpak.prefers_user_local());
        assert!(PackageType::AppImage.prefers_user_local());
        assert!(PackageType::Tarball.prefers_user_local());
        assert!(PackageType::Build.prefers_user_local());
        assert!(!PackageType::CrossDistro.prefers_user_local());
    }

    #[test]
    fn test_supports_auto_detect() {
        assert!(!PackageType::Native.supports_auto_detect());
        assert!(!PackageType::Flatpak.supports_auto_detect());
        assert!(!PackageType::AppImage.supports_auto_detect());
        assert!(PackageType::Tarball.supports_auto_detect());
        assert!(PackageType::Build.supports_auto_detect());
        assert!(!PackageType::CrossDistro.supports_auto_detect());
    }
}
