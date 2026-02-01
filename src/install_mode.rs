//! Install mode module
//!
//! This module provides functionality for determining the appropriate installation
//! mode (system-wide or user-local) based on package type and CLI flags.

use crate::error::{IiError, Result};
use crate::package_type::{InstallMode, PackageType};

/// Installation context containing mode, package type, and installation path
#[derive(Debug, Clone)]
pub struct InstallContext {
    /// The determined installation mode
    pub mode: InstallMode,
    /// The package type
    pub package_type: PackageType,
    /// Whether sudo is available
    pub has_sudo: bool,
    /// The installation path
    pub install_path: String,
}

impl InstallContext {
    /// Determine the installation mode based on package type and flags
    ///
    /// # Arguments
    ///
    /// * `package_type` - The detected package type
    /// * `cli_user` - Whether --user flag was specified
    /// * `cli_system` - Whether --system flag was specified
    /// * `has_sudo` - Whether running with sudo privileges
    ///
    /// # Returns
    ///
    /// The installation context with mode and path
    ///
    /// # Errors
    ///
    /// Returns an error if the combination of flags and package type is invalid
    pub fn determine(
        package_type: &PackageType,
        cli_user: bool,
        cli_system: bool,
        has_sudo: bool,
    ) -> Result<Self> {
        // Check for conflicting flags
        if cli_user && cli_system {
            return Err(IiError::ConfigParseError(
                "Cannot specify both --system and --user flags".to_string(),
            ));
        }

        // Validate package type + flag combinations
        match package_type {
            PackageType::Native => {
                // Native packages require sudo
                if cli_user {
                    return Err(IiError::InvalidUserFlagForNative(
                        "Native packages are always system-wide".to_string(),
                    ));
                }
                if !has_sudo && !cli_system {
                    return Err(IiError::NativePackageRequiresSudo(
                        "Run with sudo".to_string(),
                    ));
                }

                let mode = if cli_system {
                    InstallMode::System
                } else {
                    InstallMode::System
                };

                Ok(Self {
                    mode,
                    package_type: package_type.clone(),
                    has_sudo,
                    install_path: "/usr/bin".to_string(),
                })
            }
            PackageType::Flatpak | PackageType::AppImage => {
                // These prefer user-local mode
                let mode = if cli_user {
                    InstallMode::User
                } else if cli_system {
                    InstallMode::System
                } else {
                    InstallMode::User // Default to user
                };

                let install_path = if mode == InstallMode::System {
                    if matches!(package_type, PackageType::Flatpak) {
                        "/var/lib/flatpak".to_string()
                    } else {
                        "/opt/appimages".to_string()
                    }
                } else {
                    if matches!(package_type, PackageType::Flatpak) {
                        "~/.local/share/flatpak".to_string()
                    } else {
                        "~/.local/applications".to_string()
                    }
                };

                Ok(Self {
                    mode,
                    package_type: package_type.clone(),
                    has_sudo,
                    install_path,
                })
            }
            PackageType::Tarball | PackageType::Build | PackageType::CrossDistro
            | PackageType::DebFile | PackageType::RpmFile => {
                // Auto-detect based on sudo
                let mode = if cli_user {
                    InstallMode::User
                } else if cli_system {
                    InstallMode::System
                } else {
                    InstallMode::Auto
                };

                let install_path =
                    if mode == InstallMode::System || (mode == InstallMode::Auto && has_sudo) {
                        "/usr/local/bin".to_string()
                    } else {
                        "~/.local/bin".to_string()
                    };

                Ok(Self {
                    mode,
                    package_type: package_type.clone(),
                    has_sudo,
                    install_path,
                })
            }
        }
    }

    /// Check if this installation should show a warning
    ///
    /// Returns a warning message if the installation mode is not recommended
    /// for the package type
    pub fn should_warn(&self) -> Option<&'static str> {
        match (&self.package_type, &self.mode) {
            (PackageType::Flatpak, InstallMode::System) => {
                Some("Flatpak is designed for user-local installation")
            }
            (PackageType::AppImage, InstallMode::System) => {
                Some("AppImage is designed for user-local installation")
            }
            _ => None,
        }
    }

    /// Get a user-friendly description of the installation
    pub fn description(&self) -> String {
        format!(
            "Installing {} to {} ({})",
            self.package_type, self.install_path, self.mode
        )
    }

    /// Check if this installation requires root privileges
    pub fn requires_root(&self) -> bool {
        self.mode == InstallMode::System
            || (self.mode == InstallMode::Auto && self.has_sudo)
            || self.package_type.requires_sudo()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_native_package_with_sudo() {
        let context = InstallContext::determine(&PackageType::Native, false, false, true).unwrap();
        assert_eq!(context.mode, InstallMode::System);
        assert_eq!(context.install_path, "/usr/bin");
        assert!(context.requires_root());
    }

    #[test]
    fn test_native_package_without_sudo() {
        let result = InstallContext::determine(&PackageType::Native, false, false, false);
        assert!(result.is_err());
        match result.unwrap_err() {
            IiError::NativePackageRequiresSudo(_) => {}
            _ => panic!("Expected NativePackageRequiresSudo error"),
        }
    }

    #[test]
    fn test_native_package_with_user_flag() {
        let result = InstallContext::determine(&PackageType::Native, true, false, true);
        assert!(result.is_err());
        match result.unwrap_err() {
            IiError::InvalidUserFlagForNative(_) => {}
            _ => panic!("Expected InvalidUserFlagForNative error"),
        }
    }

    #[test]
    fn test_flatpak_default() {
        let context =
            InstallContext::determine(&PackageType::Flatpak, false, false, false).unwrap();
        assert_eq!(context.mode, InstallMode::User);
        assert_eq!(context.install_path, "~/.local/share/flatpak");
        assert!(!context.requires_root());
    }

    #[test]
    fn test_flatpak_with_system_flag() {
        let context = InstallContext::determine(&PackageType::Flatpak, false, true, true).unwrap();
        assert_eq!(context.mode, InstallMode::System);
        assert_eq!(context.install_path, "/var/lib/flatpak");
        assert!(context.should_warn().is_some());
    }

    #[test]
    fn test_appimage_default() {
        let context =
            InstallContext::determine(&PackageType::AppImage, false, false, false).unwrap();
        assert_eq!(context.mode, InstallMode::User);
        assert_eq!(context.install_path, "~/.local/applications");
        assert!(!context.requires_root());
    }

    #[test]
    fn test_appimage_with_system_flag() {
        let context = InstallContext::determine(&PackageType::AppImage, false, true, true).unwrap();
        assert_eq!(context.mode, InstallMode::System);
        assert_eq!(context.install_path, "/opt/appimages");
        assert!(context.should_warn().is_some());
    }

    #[test]
    fn test_tarball_with_sudo() {
        let context = InstallContext::determine(&PackageType::Tarball, false, false, true).unwrap();
        assert_eq!(context.mode, InstallMode::Auto);
        assert_eq!(context.install_path, "/usr/local/bin");
        assert!(context.requires_root());
    }

    #[test]
    fn test_tarball_without_sudo() {
        let context =
            InstallContext::determine(&PackageType::Tarball, false, false, false).unwrap();
        assert_eq!(context.mode, InstallMode::Auto);
        assert_eq!(context.install_path, "~/.local/bin");
        assert!(!context.requires_root());
    }

    #[test]
    fn test_tarball_with_user_flag() {
        let context = InstallContext::determine(&PackageType::Tarball, true, false, true).unwrap();
        assert_eq!(context.mode, InstallMode::User);
        assert_eq!(context.install_path, "~/.local/bin");
        assert!(!context.requires_root());
    }

    #[test]
    fn test_tarball_with_system_flag() {
        let context = InstallContext::determine(&PackageType::Tarball, false, true, false).unwrap();
        assert_eq!(context.mode, InstallMode::System);
        assert_eq!(context.install_path, "/usr/local/bin");
        assert!(context.requires_root());
    }

    #[test]
    fn test_build_with_sudo() {
        let context = InstallContext::determine(&PackageType::Build, false, false, true).unwrap();
        assert_eq!(context.mode, InstallMode::Auto);
        assert_eq!(context.install_path, "/usr/local/bin");
        assert!(context.requires_root());
    }

    #[test]
    fn test_build_without_sudo() {
        let context = InstallContext::determine(&PackageType::Build, false, false, false).unwrap();
        assert_eq!(context.mode, InstallMode::Auto);
        assert_eq!(context.install_path, "~/.local/bin");
        assert!(!context.requires_root());
    }

    #[test]
    fn test_cross_distro_with_sudo() {
        let context =
            InstallContext::determine(&PackageType::CrossDistro, false, false, true).unwrap();
        assert_eq!(context.mode, InstallMode::Auto);
        assert_eq!(context.install_path, "/usr/local/bin");
        assert!(context.requires_root());
    }

    #[test]
    fn test_cross_distro_without_sudo() {
        let context =
            InstallContext::determine(&PackageType::CrossDistro, false, false, false).unwrap();
        assert_eq!(context.mode, InstallMode::Auto);
        assert_eq!(context.install_path, "~/.local/bin");
        assert!(!context.requires_root());
    }

    #[test]
    fn test_conflicting_flags() {
        let result = InstallContext::determine(&PackageType::Native, true, true, true);
        assert!(result.is_err());
        match result.unwrap_err() {
            IiError::ConfigParseError(_) => {}
            _ => panic!("Expected ConfigParseError"),
        }
    }

    #[test]
    fn test_should_warn() {
        let flatpak_system =
            InstallContext::determine(&PackageType::Flatpak, false, true, true).unwrap();
        assert!(flatpak_system.should_warn().is_some());

        let appimage_system =
            InstallContext::determine(&PackageType::AppImage, false, true, true).unwrap();
        assert!(appimage_system.should_warn().is_some());

        let flatpak_user =
            InstallContext::determine(&PackageType::Flatpak, true, false, false).unwrap();
        assert!(flatpak_user.should_warn().is_none());

        let native_system =
            InstallContext::determine(&PackageType::Native, false, false, true).unwrap();
        assert!(native_system.should_warn().is_none());
    }

    #[test]
    fn test_description() {
        let context =
            InstallContext::determine(&PackageType::Flatpak, false, false, false).unwrap();
        let desc = context.description();
        assert!(desc.contains("flatpak"));
        assert!(desc.contains("~/.local/share/flatpak"));
        assert!(desc.contains("user-local"));
    }
}
