//! Output formatting for tar package installations.

use crate::cli::output::Output;

/// Summary information for a completed tar package installation.
#[derive(Debug, Clone, Default)]
pub struct TarInstallSummary {
    pub package: String,
    pub version: String,
    pub slot: String,
    pub binary_path: Option<String>,
    pub installed_path: String,
    pub rollback_hint: Option<String>,
}

/// Output formatter for tar package operations.
pub struct TarOutput {
    output: Output,
}

impl TarOutput {
    /// Create a new tar output formatter.
    pub fn new() -> Self {
        Self {
            output: Output::new(),
        }
    }

    /// Display download progress for a tar package.
    pub fn show_download(&self, package: &str, downloaded: u64, total: u64) {
        self.output
            .section_header(&format!("Downloading tar package: {}", package));
        let percent = downloaded
            .checked_div(total)
            .map(|d| d * 100)
            .unwrap_or(100);
        self.output
            .print(format!("Progress: {}/{} ({}%)", downloaded, total, percent));
    }

    /// Display extraction progress for a tar package.
    pub fn show_extract(&self, package: &str, percent: u8) {
        self.output
            .print(format!("Extracting {} - {}% complete", package, percent));
    }

    /// Display installation progress for a tar package.
    pub fn show_install(&self, slot: &str, percent: u8) {
        self.output.print(format!(
            "Installing to slot '{}' - {}% complete",
            slot, percent
        ));
    }

    /// Display a summary of the tar package installation.
    pub fn show_summary(&self, summary: &TarInstallSummary) {
        self.output.separator_with('=', 80);
        self.output.print("Tar Package Installation Summary");
        self.output.separator_with('=', 80);
        self.output
            .print(format!("Package:     {}", summary.package));
        self.output
            .print(format!("Version:     {}", summary.version));
        self.output.print(format!("Slot:        {}", summary.slot));
        self.output
            .print(format!("Installed:   {}", summary.installed_path));

        if let Some(ref binary_path) = summary.binary_path {
            self.output.print(format!("Binary:      {}", binary_path));
        }

        if let Some(ref hint) = summary.rollback_hint {
            self.output.warning(format!("Rollback: {}", hint));
        }

        self.output.blank();
        self.output.section_header(&format!(
            "{} {} installed successfully to slot '{}'",
            summary.package, summary.version, summary.slot
        ));
    }

    /// Display slot information.
    pub fn show_slot_info(&self, slot: &str, path: &str) {
        self.output
            .print(format!("Slot '{}' located at: {}", slot, path));
    }

    /// Display slot list.
    pub fn show_slots(&self, slots: &[String]) {
        self.output.section_header("Installed Tar Slots");
        if slots.is_empty() {
            self.output.print("No tar packages installed.");
        } else {
            for slot in slots {
                self.output.print(format!("  - {}", slot));
            }
        }
    }
}

impl Default for TarOutput {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tar_output_creation() {
        let output = TarOutput::new();
        let default_output = TarOutput::default();
        // Just verify they can be created
        let _ = output;
        let _ = default_output;
    }

    #[test]
    fn test_tar_install_summary_default() {
        let summary = TarInstallSummary::default();
        assert!(summary.package.is_empty());
        assert!(summary.version.is_empty());
        assert!(summary.slot.is_empty());
        assert!(summary.binary_path.is_none());
        assert!(summary.installed_path.is_empty());
        assert!(summary.rollback_hint.is_none());
    }
}
