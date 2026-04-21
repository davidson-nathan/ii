//! Flatpak package type definitions.
//!
//! This module provides types for Flatpak package installation operations,
//! following the pattern established by the git and native modules.

use serde::{Deserialize, Serialize};

/// Installation options for Flatpak packages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlatpakInstallOptions {
    /// Whether to install in user mode (default: true)
    #[serde(default = "default_user_mode")]
    pub user_mode: bool,

    /// Whether to skip confirmation prompts
    #[serde(default)]
    pub no_confirm: bool,

    /// Whether to automatically answer yes to all prompts
    #[serde(default)]
    pub auto_yes: bool,

    /// Flatpak remote to use (default: "flathub")
    pub remote: Option<String>,
}

fn default_user_mode() -> bool {
    true
}

impl Default for FlatpakInstallOptions {
    fn default() -> Self {
        Self {
            user_mode: true,
            no_confirm: false,
            auto_yes: false,
            remote: None,
        }
    }
}

impl FlatpakInstallOptions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_user_mode(mut self, user_mode: bool) -> Self {
        self.user_mode = user_mode;
        self
    }

    pub fn with_no_confirm(mut self, no_confirm: bool) -> Self {
        self.no_confirm = no_confirm;
        self
    }

    pub fn with_auto_yes(mut self, auto_yes: bool) -> Self {
        self.auto_yes = auto_yes;
        self
    }

    pub fn with_remote(mut self, remote: String) -> Self {
        self.remote = Some(remote);
        self
    }
}

/// Result of a Flatpak package installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlatpakInstallResult {
    /// Name of the installed package
    pub package_name: String,

    /// App ID of the Flatpak (e.g., "com.spotify.Client")
    pub app_id: String,

    /// Version of the installed package (if available)
    pub version: Option<String>,

    /// Remote from which the package was installed
    pub remote: Option<String>,

    /// Whether the installation was successful
    pub success: bool,

    /// Error message if installation failed
    pub error: Option<String>,
}

impl FlatpakInstallResult {
    pub fn success(app_id: String) -> Self {
        Self {
            package_name: app_id.clone(),
            app_id,
            version: None,
            remote: None,
            success: true,
            error: None,
        }
    }

    pub fn failure(app_id: String, error: String) -> Self {
        Self {
            package_name: app_id.clone(),
            app_id,
            version: None,
            remote: None,
            success: false,
            error: Some(error),
        }
    }

    pub fn with_version(mut self, version: String) -> Self {
        self.version = Some(version);
        self
    }

    pub fn with_remote(mut self, remote: String) -> Self {
        self.remote = Some(remote);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flatpak_install_options_default_is_correct() {
        let options = FlatpakInstallOptions::default();
        assert!(options.user_mode);
        assert!(!options.no_confirm);
        assert!(!options.auto_yes);
        assert!(options.remote.is_none());
    }

    #[test]
    fn flatpak_install_options_builders_work() {
        let options = FlatpakInstallOptions::new()
            .with_user_mode(false)
            .with_no_confirm(true)
            .with_auto_yes(true)
            .with_remote("flathub".to_string());
        assert!(!options.user_mode);
        assert!(options.no_confirm);
        assert!(options.auto_yes);
        assert_eq!(options.remote, Some("flathub".to_string()));
    }

    #[test]
    fn flatpak_install_result_success() {
        let result = FlatpakInstallResult::success("com.spotify.Client".to_string());
        assert_eq!(result.app_id, "com.spotify.Client");
        assert_eq!(result.package_name, "com.spotify.Client");
        assert!(result.success);
        assert!(result.error.is_none());
    }

    #[test]
    fn flatpak_install_result_failure() {
        let result = FlatpakInstallResult::failure(
            "com.spotify.Client".to_string(),
            "Remote not found".to_string(),
        );
        assert_eq!(result.app_id, "com.spotify.Client");
        assert!(!result.success);
        assert_eq!(result.error, Some("Remote not found".to_string()));
    }

    #[test]
    fn flatpak_install_result_with_details() {
        let result = FlatpakInstallResult::success("com.spotify.Client".to_string())
            .with_version("1.2.3".to_string())
            .with_remote("flathub".to_string());
        assert_eq!(result.version, Some("1.2.3".to_string()));
        assert_eq!(result.remote, Some("flathub".to_string()));
    }
}
