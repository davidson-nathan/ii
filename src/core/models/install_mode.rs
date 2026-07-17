//! Install mode module
//!
//! This module provides functionality for determining the appropriate installation
//! mode (system-wide or user-local) based on package type and CLI flags.

use crate::core::errors::{IiError, Result};
use crate::core::models::package::{InstallMode, PackageType};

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
        // Enforce: Cannot specify both flags
        if cli_user && cli_system {
            return Err(IiError::ConfigParseError(
                "Cannot specify both --system and --user flags".to_string(),
            ));
        }

        match package_type {
            PackageType::Native => {
                // Native packages (apt, pacman, etc) MUST run as root
                if cli_user {
                    return Err(IiError::InvalidUserFlagForNative(
                        "Native packages require system-wide installation".to_string(),
                    ));
                }

                // Strict check: Must be root
                if !has_sudo {
                    return Err(IiError::PrivilegeError(
                        "System operations require root privileges. Please run as root (e.g. sudo ii <package>).".to_string(),
                    ));
                }

                Ok(Self {
                    mode: InstallMode::System,
                    package_type: package_type.clone(),
                    has_sudo,
                    install_path: "/usr/bin".to_string(),
                })
            }
            PackageType::Flatpak | PackageType::AppImage => {
                // Determine mode
                let mode = if cli_system {
                    InstallMode::System
                } else {
                    InstallMode::User
                };

                // Security Check: System mode requires Root
                if mode == InstallMode::System && !has_sudo {
                    return Err(IiError::PrivilegeError(
                        "System-wide installation requires root privileges. Please run as root."
                            .to_string(),
                    ));
                }

                let install_path = if mode == InstallMode::System {
                    if matches!(package_type, PackageType::Flatpak) {
                        "/var/lib/flatpak".to_string()
                    } else {
                        "/opt/ii/appimage".to_string()
                    }
                } else if matches!(package_type, PackageType::Flatpak) {
                    "~/.local/share/flatpak".to_string()
                } else {
                    "~/.local/share/ii/appimage".to_string()
                };

                Ok(Self {
                    mode,
                    package_type: package_type.clone(),
                    has_sudo,
                    install_path,
                })
            }
            PackageType::CrossDistro | PackageType::DebFile | PackageType::RpmFile => {
                // Determine mode:
                // 1. If --user flag -> User
                // 2. If --system flag -> System (requires root)
                // 3. If running as root -> System
                // 4. If running as user -> User (Simulated/Local install)

                if cli_user {
                    let install_path = "~/.local".to_string();
                    Ok(Self {
                        mode: InstallMode::User,
                        package_type: package_type.clone(),
                        has_sudo,
                        install_path,
                    })
                } else if cli_system {
                    if !has_sudo {
                        return Err(IiError::PrivilegeError(
                            "System-wide installation requires root privileges.".to_string(),
                        ));
                    }
                    Ok(Self {
                        mode: InstallMode::System,
                        package_type: package_type.clone(),
                        has_sudo,
                        install_path: "/usr/bin".to_string(),
                    })
                } else {
                    Ok(Self {
                        mode: if has_sudo {
                            InstallMode::System
                        } else {
                            InstallMode::User
                        },
                        package_type: package_type.clone(),
                        has_sudo,
                        install_path: if has_sudo {
                            "/usr/bin".to_string()
                        } else {
                            "~/.local".to_string()
                        },
                    })
                }
            }
            PackageType::Tarball | PackageType::Build => {
                // Resolved Logic: No "Auto". Explicitly choose based on context.
                // If user flag -> User
                // If system flag -> System
                // Else -> Detect based on current privileges (has_sudo)

                let mode = if cli_user {
                    InstallMode::User
                } else if cli_system || has_sudo {
                    InstallMode::System
                } else {
                    InstallMode::User
                };

                let install_path = if mode == InstallMode::System {
                    "/usr/local/bin".to_string()
                } else {
                    "~/.local/bin".to_string()
                };

                // Security Check: Don't allow System mode without sudo (unless we are root)
                if mode == InstallMode::System && !has_sudo {
                    return Err(IiError::PrivilegeError(
                        "System-wide installation requires sudo.".to_string(),
                    ));
                }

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
        self.mode == InstallMode::System || self.package_type.requires_sudo()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    enum Expect {
        Ok {
            mode: InstallMode,
            path: &'static str,
            requires_root: bool,
        },
        ErrPrivilege,
        ErrInvalidUserFlag,
        ErrConfig,
        ErrAny,
    }

    #[test]
    fn install_context_policy_boundaries() {
        let cases: &[(PackageType, bool, bool, bool, Expect)] = &[
            // package, user_flag, system_flag, has_sudo, expect
            (
                PackageType::Native,
                false,
                false,
                true,
                Expect::Ok {
                    mode: InstallMode::System,
                    path: "/usr/bin",
                    requires_root: true,
                },
            ),
            (
                PackageType::Native,
                false,
                false,
                false,
                Expect::ErrPrivilege,
            ),
            (
                PackageType::Native,
                true,
                false,
                true,
                Expect::ErrInvalidUserFlag,
            ),
            (PackageType::Native, true, true, true, Expect::ErrConfig),
            (
                PackageType::Flatpak,
                false,
                true,
                false,
                Expect::ErrPrivilege,
            ),
            (
                PackageType::Flatpak,
                false,
                true,
                true,
                Expect::Ok {
                    mode: InstallMode::System,
                    path: "/var/lib/flatpak",
                    requires_root: true,
                },
            ),
            (
                PackageType::AppImage,
                false,
                true,
                false,
                Expect::ErrPrivilege,
            ),
            (
                PackageType::Tarball,
                false,
                false,
                true,
                Expect::Ok {
                    mode: InstallMode::System,
                    path: "/usr/local/bin",
                    requires_root: true,
                },
            ),
            (
                PackageType::Tarball,
                false,
                false,
                false,
                Expect::Ok {
                    mode: InstallMode::User,
                    path: "~/.local/bin",
                    requires_root: false,
                },
            ),
            (
                PackageType::Tarball,
                true,
                false,
                true,
                Expect::Ok {
                    mode: InstallMode::User,
                    path: "~/.local/bin",
                    requires_root: false,
                },
            ),
            (PackageType::Tarball, false, true, false, Expect::ErrAny),
            (
                PackageType::Build,
                false,
                false,
                true,
                Expect::Ok {
                    mode: InstallMode::System,
                    path: "/usr/local/bin",
                    requires_root: true,
                },
            ),
            (
                PackageType::Build,
                false,
                false,
                false,
                Expect::Ok {
                    mode: InstallMode::User,
                    path: "~/.local/bin",
                    requires_root: false,
                },
            ),
            (
                PackageType::CrossDistro,
                false,
                false,
                true,
                Expect::Ok {
                    mode: InstallMode::System,
                    path: "/usr/bin",
                    requires_root: true,
                },
            ),
            (
                PackageType::CrossDistro,
                false,
                false,
                false,
                Expect::Ok {
                    mode: InstallMode::User,
                    path: "~/.local",
                    requires_root: true,
                },
            ),
            (
                PackageType::CrossDistro,
                false,
                true,
                false,
                Expect::ErrPrivilege,
            ),
        ];

        for (pkg, user, system, sudo, expect) in cases {
            let result = InstallContext::determine(pkg, *user, *system, *sudo);
            match expect {
                Expect::Ok {
                    mode,
                    path,
                    requires_root,
                } => {
                    let ctx = result.unwrap_or_else(|e| {
                        panic!(
                            "expected Ok for {:?}/user={}/sys={}/sudo={}: {}",
                            pkg, user, system, sudo, e
                        )
                    });
                    assert_eq!(&ctx.mode, mode, "{:?}", pkg);
                    assert_eq!(ctx.install_path, *path, "{:?}", pkg);
                    assert_eq!(ctx.requires_root(), *requires_root, "{:?}", pkg);
                }
                Expect::ErrPrivilege => {
                    assert!(result.is_err());
                    assert!(matches!(result.unwrap_err(), IiError::PrivilegeError(_)));
                }
                Expect::ErrInvalidUserFlag => {
                    assert!(result.is_err());
                    assert!(matches!(
                        result.unwrap_err(),
                        IiError::InvalidUserFlagForNative(_)
                    ));
                }
                Expect::ErrConfig => {
                    assert!(result.is_err());
                    assert!(matches!(result.unwrap_err(), IiError::ConfigParseError(_)));
                }
                Expect::ErrAny => {
                    assert!(result.is_err(), "expected error for {:?}", pkg);
                }
            }
        }
    }

    #[test]
    fn should_warn_and_description_cover_policy_edges() {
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

        let context =
            InstallContext::determine(&PackageType::Flatpak, false, false, false).unwrap();
        let desc = context.description();
        assert!(desc.contains("flatpak"));
        assert!(desc.contains("~/.local/share/flatpak"));
        assert!(desc.contains("user-local"));
    }
}
