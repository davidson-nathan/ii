//! Native package output formatting.
//!
//! This module provides output formatting specifically for native package operations,
//! following the pattern established by the git module.

use crate::cli::output::Output;

/// Summary information for a completed native package installation.
#[derive(Debug, Clone, Default)]
pub struct NativeInstallSummary {
    /// Name of the installed package
    pub package: String,

    /// Version of the installed package (if available)
    pub version: Option<String>,

    /// Whether installation was successful
    pub success: bool,

    /// Error message if installation failed
    pub error: Option<String>,
}

impl NativeInstallSummary {
    /// Create a new successful installation summary.
    pub fn success(package: String) -> Self {
        Self {
            package,
            version: None,
            success: true,
            error: None,
        }
    }

    /// Create a new failed installation summary.
    pub fn failure(package: String, error: String) -> Self {
        Self {
            package,
            version: None,
            success: false,
            error: Some(error),
        }
    }

    /// Add version information to the summary.
    pub fn with_version(mut self, version: String) -> Self {
        self.version = Some(version);
        self
    }
}

/// Native package output handler.
///
/// This struct provides formatted output for native package operations.
pub struct NativeOutput {
    output: Output,
}

impl NativeOutput {
    /// Create a new native output handler.
    pub fn new() -> Self {
        Self {
            output: Output::new(),
        }
    }

    /// Display installation progress message.
    pub fn show_install_progress(&self, package: &str) {
        self.output
            .info(format!("Installing native package: {}", package));
    }

    /// Display removal progress message.
    pub fn show_remove_progress(&self, package: &str) {
        self.output
            .info(format!("Removing native package: {}", package));
    }

    /// Display success message for installation.
    pub fn show_install_success(&self, summary: &NativeInstallSummary) {
        if summary.success {
            self.output.success(format!("Installed '{}'", summary.package));
            if let Some(version) = &summary.version {
                self.output.info(format!("Version: {}", version));
            }
        }
    }

    /// Display success message for removal.
    pub fn show_remove_success(&self, package: &str) {
        self.output.success(format!("Removed '{}'", package));
    }

    /// Display error message.
    pub fn show_error(&self, message: &str) {
        self.output.error(message);
    }
}

impl Default for NativeOutput {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_install_summary_default_is_correct() {
        let summary = NativeInstallSummary::default();
        assert!(summary.package.is_empty());
        assert!(summary.version.is_none());
        assert!(!summary.success);
        assert!(summary.error.is_none());
    }

    #[test]
    fn native_install_summary_success() {
        let summary = NativeInstallSummary::success("vim".to_string())
            .with_version("9.0".to_string());
        assert_eq!(summary.package, "vim");
        assert!(summary.success);
        assert_eq!(summary.version, Some("9.0".to_string()));
        assert!(summary.error.is_none());
    }

    #[test]
    fn native_install_summary_failure() {
        let summary = NativeInstallSummary::failure(
            "vim".to_string(),
            "Package not found".to_string(),
        );
        assert_eq!(summary.package, "vim");
        assert!(!summary.success);
        assert_eq!(summary.error, Some("Package not found".to_string()));
    }

    #[test]
    fn native_output_default_works() {
        let _output = NativeOutput::default();
        // Just verify it can be created
    }
}
