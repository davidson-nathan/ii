//! Flatpak package output formatting.
//!
//! This module provides output formatting specifically for Flatpak package operations,
//! following the pattern established by the git and native modules.

use crate::cli::output::Output;

/// Summary information for a completed Flatpak package installation.
#[derive(Debug, Clone, Default)]
pub struct FlatpakInstallSummary {
    /// App ID of the Flatpak (e.g., "com.spotify.Client")
    pub app_id: String,

    /// Version of the installed package (if available)
    pub version: Option<String>,

    /// Remote from which the package was installed
    pub remote: Option<String>,

    /// Whether installation was successful
    pub success: bool,

    /// Error message if installation failed
    pub error: Option<String>,
}

impl FlatpakInstallSummary {
    /// Create a new successful installation summary.
    pub fn success(app_id: String) -> Self {
        Self {
            app_id,
            version: None,
            remote: None,
            success: true,
            error: None,
        }
    }

    /// Create a new failed installation summary.
    pub fn failure(app_id: String, error: String) -> Self {
        Self {
            app_id,
            version: None,
            remote: None,
            success: false,
            error: Some(error),
        }
    }

    /// Add version information to the summary.
    pub fn with_version(mut self, version: String) -> Self {
        self.version = Some(version);
        self
    }

    /// Add remote information to the summary.
    pub fn with_remote(mut self, remote: String) -> Self {
        self.remote = Some(remote);
        self
    }
}

/// Flatpak package output handler.
///
/// This struct provides formatted output for Flatpak package operations.
pub struct FlatpakOutput {
    output: Output,
}

impl FlatpakOutput {
    /// Create a new Flatpak output handler.
    pub fn new() -> Self {
        Self {
            output: Output::new(),
        }
    }

    /// Display installation progress message.
    pub fn show_install_progress(&self, app_id: &str) {
        self.output
            .info(format!("Installing Flatpak app: {}", app_id));
    }

    /// Display removal progress message.
    pub fn show_remove_progress(&self, app_id: &str) {
        self.output
            .info(format!("Removing Flatpak app: {}", app_id));
    }

    /// Display success message for installation.
    pub fn show_install_success(&self, summary: &FlatpakInstallSummary) {
        if summary.success {
            self.output
                .success(format!("Installed '{}'", summary.app_id));
            if let Some(version) = &summary.version {
                self.output.info(format!("Version: {}", version));
            }
            if let Some(remote) = &summary.remote {
                self.output.info(format!("Remote: {}", remote));
            }
        }
    }

    /// Display success message for removal.
    pub fn show_remove_success(&self, app_id: &str) {
        self.output.success(format!("Removed '{}'", app_id));
    }

    /// Display error message.
    pub fn show_error(&self, message: &str) {
        self.output.error(message);
    }
}

impl Default for FlatpakOutput {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flatpak_install_summary_default_is_correct() {
        let summary = FlatpakInstallSummary::default();
        assert!(summary.app_id.is_empty());
        assert!(summary.version.is_none());
        assert!(summary.remote.is_none());
        assert!(!summary.success);
        assert!(summary.error.is_none());
    }

    #[test]
    fn flatpak_install_summary_success() {
        let summary = FlatpakInstallSummary::success("com.spotify.Client".to_string())
            .with_version("1.2.3".to_string())
            .with_remote("flathub".to_string());
        assert_eq!(summary.app_id, "com.spotify.Client");
        assert!(summary.success);
        assert_eq!(summary.version, Some("1.2.3".to_string()));
        assert_eq!(summary.remote, Some("flathub".to_string()));
        assert!(summary.error.is_none());
    }

    #[test]
    fn flatpak_install_summary_failure() {
        let summary = FlatpakInstallSummary::failure(
            "com.spotify.Client".to_string(),
            "Remote not found".to_string(),
        );
        assert_eq!(summary.app_id, "com.spotify.Client");
        assert!(!summary.success);
        assert_eq!(summary.error, Some("Remote not found".to_string()));
    }

    #[test]
    fn flatpak_output_default_works() {
        let _output = FlatpakOutput::default();
        // Just verify it can be created
    }
}
