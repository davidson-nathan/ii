//! Native package type definitions.
//!
//! This module provides types for native package installation operations,
//! following the pattern established by the git module.

use serde::{Deserialize, Serialize};

/// Installation options for native packages.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeInstallOptions {
    /// Whether to skip confirmation prompts
    #[serde(default)]
    pub no_confirm: bool,

    /// Whether to automatically answer yes to all prompts
    #[serde(default)]
    pub auto_yes: bool,
}

impl NativeInstallOptions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_no_confirm(mut self, no_confirm: bool) -> Self {
        self.no_confirm = no_confirm;
        self
    }

    pub fn with_auto_yes(mut self, auto_yes: bool) -> Self {
        self.auto_yes = auto_yes;
        self
    }
}

/// Result of a native package installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeInstallResult {
    /// Name of the installed package
    pub package_name: String,

    /// Version of the installed package (if available)
    pub version: Option<String>,

    /// Whether the installation was successful
    pub success: bool,

    /// Error message if installation failed
    pub error: Option<String>,
}

impl NativeInstallResult {
    pub fn success(package_name: String) -> Self {
        Self {
            package_name,
            version: None,
            success: true,
            error: None,
        }
    }

    pub fn failure(package_name: String, error: String) -> Self {
        Self {
            package_name,
            version: None,
            success: false,
            error: Some(error),
        }
    }

    pub fn with_version(mut self, version: String) -> Self {
        self.version = Some(version);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_install_options_default_is_correct() {
        let options = NativeInstallOptions::default();
        assert!(!options.no_confirm);
        assert!(!options.auto_yes);
    }

    #[test]
    fn native_install_options_builders_work() {
        let options = NativeInstallOptions::new()
            .with_no_confirm(true)
            .with_auto_yes(true);
        assert!(options.no_confirm);
        assert!(options.auto_yes);
    }

    #[test]
    fn native_install_result_success() {
        let result = NativeInstallResult::success("vim".to_string());
        assert_eq!(result.package_name, "vim");
        assert!(result.success);
        assert!(result.error.is_none());
    }

    #[test]
    fn native_install_result_failure() {
        let result = NativeInstallResult::failure(
            "vim".to_string(),
            "Package not found".to_string(),
        );
        assert_eq!(result.package_name, "vim");
        assert!(!result.success);
        assert_eq!(result.error, Some("Package not found".to_string()));
    }

    #[test]
    fn native_install_result_with_version() {
        let result = NativeInstallResult::success("vim".to_string())
            .with_version("9.0".to_string());
        assert_eq!(result.version, Some("9.0".to_string()));
    }
}
