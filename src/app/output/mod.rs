//! Unified application output components.
//!
//! This module provides dedicated output renderers for cross-install workflows,
//! while preserving the legacy output-capture formatter used by optional
//! `output-capture` flows.

pub mod appimage;
mod capture;
pub mod git;
pub mod install;
pub mod refresh;
pub mod remove;
pub mod search;
pub mod update;

use crate::cli::output::Output;

#[cfg(feature = "output-capture")]
pub use capture::format_parsed_output;
pub use capture::OutputFormatter;

/// Cross package type for installation output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossPackageType {
    Deb,
    Rpm,
    Tarball,
}

impl std::fmt::Display for CrossPackageType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Deb => write!(f, "DEB"),
            Self::Rpm => write!(f, "RPM"),
            Self::Tarball => write!(f, "Tarball"),
        }
    }
}

/// Summary information for a completed cross installation.
#[derive(Debug, Clone, Default)]
pub struct CrossInstallSummary {
    pub package: String,
    pub version: String,
    pub installed_path: Option<String>,
    pub binary_path: Option<String>,
    pub desktop_path: Option<String>,
    pub rollback_hint: Option<String>,
}

/// Unified output coordinator for cross-install operations.
pub struct CrossInstallOutput {
    output: Output,
    package_type: CrossPackageType,
}

impl CrossInstallOutput {
    pub fn new(package_type: CrossPackageType) -> Self {
        Self {
            output: Output::new(),
            package_type,
        }
    }

    /// Show the download stage with pacman-style progress formatting.
    pub fn show_download(
        &self,
        package_label: &str,
        downloaded: u64,
        total: u64,
        speed: Option<&str>,
        eta: Option<&str>,
    ) {
        self.output.section_header(&format!(
            "Installing {} package: {}",
            self.package_type, package_label
        ));
        self.output
            .print(Self::render_stage_line(1, 4, "Downloading", 100));
        self.output
            .progress_line(package_label, downloaded, total, speed, eta);
    }

    /// Show the extraction stage.
    pub fn show_extract(&self, percent: u8) {
        self.output
            .print(Self::render_stage_line(2, 4, "Extracting", percent));
    }

    /// Show the install stage.
    pub fn show_install(&self, percent: u8) {
        self.output
            .print(Self::render_stage_line(3, 4, "Installing", percent));
    }

    /// Show the configure stage.
    pub fn show_configure(&self, percent: u8) {
        self.output
            .print(Self::render_stage_line(4, 4, "Configuring", percent));
    }

    /// Show a summary including install paths and rollback hint.
    pub fn show_summary(&self, summary: &CrossInstallSummary) {
        self.output.separator_with('=', 80);
        self.output.print("Summary");
        self.output.separator_with('=', 80);
        self.output.print(format!(
            "Package:     {} {}",
            summary.package, summary.version
        ));

        if let Some(path) = &summary.installed_path {
            self.output.print(format!("Installed:   {}", path));
        }
        if let Some(path) = &summary.binary_path {
            self.output.print(format!("Binary:      {}", path));
        }
        if let Some(path) = &summary.desktop_path {
            self.output.print(format!("Desktop:     {}", path));
        }

        if let Some(hint) = &summary.rollback_hint {
            self.output.warning(format!("Rollback: {}", hint));
        }

        self.output.blank();
        self.output.section_header(&format!(
            "{} {} installed successfully",
            summary.package, summary.version
        ));
    }

    fn render_stage_line(step: usize, total: usize, stage: &str, percent: u8) -> String {
        const WIDTH: usize = 39;
        let bounded = percent.min(100);
        let filled = (WIDTH * bounded as usize) / 100;
        let bar = format!("{}{}", "#".repeat(filled), "-".repeat(WIDTH - filled));
        format!(
            "[{}/{}] {:<16} [{}] {:>3}%",
            step, total, stage, bar, bounded
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cross_package_type_display_matches_expected_labels() {
        assert_eq!(CrossPackageType::Deb.to_string(), "DEB");
        assert_eq!(CrossPackageType::Rpm.to_string(), "RPM");
        assert_eq!(CrossPackageType::Tarball.to_string(), "Tarball");
    }

    #[test]
    fn stage_line_uses_pacman_style_progress_shape() {
        let line = CrossInstallOutput::render_stage_line(1, 4, "Downloading", 50);
        assert!(line.contains("[1/4]"));
        assert!(line.contains("Downloading"));
        assert!(line.contains("50%"));
    }

    #[test]
    fn stage_line_caps_percentage_at_one_hundred() {
        let line = CrossInstallOutput::render_stage_line(4, 4, "Configuring", 255);
        assert!(line.contains("100%"));
    }

    #[test]
    fn summary_defaults_are_empty() {
        let summary = CrossInstallSummary::default();
        assert!(summary.package.is_empty());
        assert!(summary.version.is_empty());
        assert!(summary.installed_path.is_none());
    }
}
