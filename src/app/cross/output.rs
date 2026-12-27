//! Cross-distro package installation output formatting
//!
//! This module provides output formatting for cross-distro package types
//! (DEB, RPM, Tarball), displaying installation progress and information.

use crate::cli::output::Output;
use crate::infra::progress::formatter::format_size;

/// DEB package installation information
#[derive(Debug, Clone, Default)]
pub struct DebInstallInfo {
    pub name: String,
    pub version: String,
    pub architecture: Option<String>,
    pub maintainer: Option<String>,
    pub homepage: Option<String>,
    pub license: Option<String>,
    pub size_bytes: Option<u64>,
    pub depends: Vec<String>,
    pub recommends: Vec<String>,
    pub suggests: Vec<String>,
    pub conflicts: Vec<String>,
    pub breaks: Vec<String>,
    pub script_status: Option<String>,
    pub install_path: Option<String>,
    pub binary_path: Option<String>,
    pub desktop_path: Option<String>,
}

/// DEB package installation output handler
pub struct DebInstallOutput {
    output: Output,
}

impl DebInstallOutput {
    pub fn new() -> Self {
        Self {
            output: Output::new(),
        }
    }

    pub fn show_package_info(&self, info: &DebInstallInfo) {
        print_section(&self.output, "Package Information");
        self.output.key_value("Name", &info.name);
        self.output.key_value("Version", &info.version);

        if let Some(arch) = &info.architecture {
            self.output.key_value("Architecture", arch);
        }
        if let Some(maintainer) = &info.maintainer {
            self.output.key_value("Maintainer", maintainer);
        }
        if let Some(homepage) = &info.homepage {
            self.output.key_value("Homepage", homepage);
        }
        if let Some(license) = &info.license {
            self.output.key_value("License", license);
        }
        if let Some(bytes) = info.size_bytes {
            self.output.key_value("Size", format_size(bytes));
        }
    }

    pub fn show_dependencies(&self, info: &DebInstallInfo) {
        print_section(&self.output, "Dependencies");
        self.output
            .key_value("Required", joined_or_none(&info.depends));
        self.output.print(format!(
            "Recommends:   {}",
            joined_or_none(&info.recommends)
        ));
        self.output
            .key_value("Suggests", joined_or_none(&info.suggests));
        self.output
            .key_value("Conflicts", joined_or_none(&info.conflicts));
        self.output
            .key_value("Breaks", joined_or_none(&info.breaks));
    }

    pub fn show_progress(&self, step: usize, total: usize, stage: &str, percent: u8) {
        if !crate::infra::terminal::progress_enabled() {
            return;
        }
        self.output
            .print(render_stage_line(step, total, stage, percent));
    }

    pub fn show_summary(&self, info: &DebInstallInfo) {
        print_section(&self.output, "Summary");
        self.output
            .key_value("Package", format!("{} {}", info.name, info.version));

        if let Some(path) = &info.install_path {
            self.output.key_value("Installed", path);
        }
        if let Some(path) = &info.binary_path {
            self.output.key_value("Binary", path);
        }
        if let Some(path) = &info.desktop_path {
            self.output.key_value("Desktop", path);
        }
        if let Some(script_status) = &info.script_status {
            self.output.key_value("Scripts", script_status);
        }

        self.output.blank();
    }
}

impl Default for DebInstallOutput {
    fn default() -> Self {
        Self::new()
    }
}

/// RPM package installation information
#[derive(Debug, Clone, Default)]
pub struct RpmInstallInfo {
    pub name: String,
    pub version: String,
    pub release: Option<String>,
    pub architecture: Option<String>,
    pub vendor: Option<String>,
    pub license: Option<String>,
    pub build_host: Option<String>,
    pub size_bytes: Option<u64>,
    pub requires: Vec<String>,
    pub provides: Vec<String>,
    pub obsoletes: Vec<String>,
    pub gpg_signature: Option<String>,
    pub gpg_key_id: Option<String>,
    pub gpg_status: Option<String>,
    pub install_path: Option<String>,
    pub binary_path: Option<String>,
    pub desktop_path: Option<String>,
}

/// RPM package installation output handler
pub struct RpmInstallOutput {
    output: Output,
}

impl RpmInstallOutput {
    pub fn new() -> Self {
        Self {
            output: Output::new(),
        }
    }

    pub fn show_package_info(&self, info: &RpmInstallInfo) {
        print_section(&self.output, "Package Information");
        self.output.key_value("Name", &info.name);
        self.output.key_value("Version", &info.version);

        if let Some(release) = &info.release {
            self.output.key_value("Release", release);
        }
        if let Some(arch) = &info.architecture {
            self.output.key_value("Architecture", arch);
        }
        if let Some(vendor) = &info.vendor {
            self.output.key_value("Vendor", vendor);
        }
        if let Some(license) = &info.license {
            self.output.key_value("License", license);
        }
        if let Some(bytes) = info.size_bytes {
            self.output.key_value("Size", format_size(bytes));
        }
    }

    pub fn show_dependencies(&self, info: &RpmInstallInfo) {
        print_section(&self.output, "Dependencies");
        self.output
            .key_value("Requires", joined_or_none(&info.requires));
        self.output
            .key_value("Provides", joined_or_none(&info.provides));
        self.output
            .key_value("Obsoletes", joined_or_none(&info.obsoletes));
    }

    pub fn show_gpg_verification(&self, info: &RpmInstallInfo) {
        print_section(&self.output, "GPG Verification");

        if let Some(status) = &info.gpg_status {
            self.output.key_value("Status", status);
        }
        if let Some(key_id) = &info.gpg_key_id {
            self.output.key_value("Key ID", key_id);
        }
        if let Some(signature) = &info.gpg_signature {
            self.output.key_value("Signature", signature);
        }
    }

    pub fn show_progress(&self, step: usize, total: usize, stage: &str, percent: u8) {
        if !crate::infra::terminal::progress_enabled() {
            return;
        }
        self.output
            .print(render_stage_line(step, total, stage, percent));
    }

    pub fn show_summary(&self, info: &RpmInstallInfo) {
        print_section(&self.output, "Summary");
        self.output
            .key_value("Package", format!("{} {}", info.name, info.version));

        if let Some(path) = &info.install_path {
            self.output.key_value("Installed", path);
        }
        if let Some(path) = &info.binary_path {
            self.output.key_value("Binary", path);
        }
        if let Some(path) = &info.desktop_path {
            self.output.key_value("Desktop", path);
        }

        self.output.blank();
    }
}

impl Default for RpmInstallOutput {
    fn default() -> Self {
        Self::new()
    }
}

/// Tarball package installation information
#[derive(Debug, Clone, Default)]
pub struct TarballInstallInfo {
    pub name: String,
    pub version: String,
    pub archive: Option<String>,
    pub platform: Option<String>,
    pub size_bytes: Option<u64>,
    pub extracted_files: Option<u64>,
    pub extracted_size_bytes: Option<u64>,
    pub install_path: Option<String>,
    pub binary_path: Option<String>,
    pub desktop_path: Option<String>,
}

/// Tarball package installation output handler
pub struct TarballInstallOutput {
    output: Output,
}

impl TarballInstallOutput {
    pub fn new() -> Self {
        Self {
            output: Output::new(),
        }
    }

    pub fn show_package_info(&self, info: &TarballInstallInfo) {
        print_section(&self.output, "Package Information");
        self.output.key_value("Name", &info.name);
        self.output.key_value("Version", &info.version);

        if let Some(archive) = &info.archive {
            self.output.key_value("Archive", archive);
        }
        if let Some(platform) = &info.platform {
            self.output.key_value("Platform", platform);
        }
        if let Some(bytes) = info.size_bytes {
            self.output.key_value("Size", format_size(bytes));
        }
    }

    pub fn show_download_progress(
        &self,
        filename: &str,
        total_bytes: u64,
        downloaded_bytes: u64,
        speed: Option<u64>,
        eta: Option<u64>,
    ) {
        if !crate::infra::terminal::progress_enabled() {
            return;
        }
        let _percent = if total_bytes > 0 {
            (downloaded_bytes as f64 / total_bytes as f64 * 100.0) as u8
        } else {
            0
        };

        let speed_str = speed
            .map(|s| format!(" ({}/s)", format_size(s)))
            .unwrap_or_default();
        let eta_str = eta.map(|e| format!(" ETA: {}s", e)).unwrap_or_default();

        self.output.print(format!(
            "Downloading: {} ({}/{}){}{}",
            filename,
            format_size(downloaded_bytes),
            format_size(total_bytes),
            speed_str,
            eta_str
        ));
    }

    pub fn show_extraction(&self, percent: u8) {
        if !crate::infra::terminal::progress_enabled() {
            return;
        }
        self.show_extraction_detailed(percent, None, None);
    }

    pub fn show_extraction_detailed(
        &self,
        percent: u8,
        extracted_files: Option<u64>,
        extracted_size: Option<u64>,
    ) {
        if !crate::infra::terminal::progress_enabled() {
            return;
        }
        if let Some(files) = extracted_files {
            if let Some(size) = extracted_size {
                self.output.print(format!(
                    "Extracting: {}% ({} files, {})",
                    percent,
                    files,
                    format_size(size)
                ));
            } else {
                self.output
                    .print(format!("Extracting: {}% ({} files)", percent, files));
            }
        } else {
            self.output.print(format!("Extracting: {}%", percent));
        }
    }

    pub fn show_launcher_creation(&self, launcher_path: &str, install_dir: &str, percent: u8) {
        if !crate::infra::terminal::progress_enabled() {
            return;
        }
        self.output.print(format!(
            "Creating launcher: {} -> {} ({}%)",
            launcher_path, install_dir, percent
        ));
    }

    pub fn show_summary(&self, info: &TarballInstallInfo) {
        print_section(&self.output, "Summary");
        self.output
            .key_value("Package", format!("{} {}", info.name, info.version));

        if let Some(path) = &info.install_path {
            self.output.key_value("Installed", path);
        }
        if let Some(path) = &info.binary_path {
            self.output.key_value("Binary", path);
        }
        if let Some(path) = &info.desktop_path {
            self.output.key_value("Desktop", path);
        }
        if let Some(files) = info.extracted_files {
            if let Some(size) = info.extracted_size_bytes {
                self.output.print(format!(
                    "Extracted:    {} files, {}",
                    files,
                    format_size(size)
                ));
            }
        }

        self.output.blank();
    }
}

impl Default for TarballInstallOutput {
    fn default() -> Self {
        Self::new()
    }
}

// Helper functions

fn print_section(output: &Output, title: &str) {
    output.blank();
    output.section_header(title);
}

fn joined_or_none(items: &[String]) -> String {
    if items.is_empty() {
        "none".to_string()
    } else {
        items.join(", ")
    }
}

fn render_stage_line(step: usize, total: usize, stage: &str, percent: u8) -> String {
    format!("({}/{}) {}... {}%", step, total, stage, percent)
}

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
        if !crate::infra::terminal::progress_enabled() {
            return;
        }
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
        if !crate::infra::terminal::progress_enabled() {
            return;
        }
        self.output
            .print(Self::render_stage_line(2, 4, "Extracting", percent));
    }

    /// Show the install stage.
    pub fn show_install(&self, percent: u8) {
        if !crate::infra::terminal::progress_enabled() {
            return;
        }
        self.output
            .print(Self::render_stage_line(3, 4, "Installing", percent));
    }

    /// Show the configure stage.
    pub fn show_configure(&self, percent: u8) {
        if !crate::infra::terminal::progress_enabled() {
            return;
        }
        self.output
            .print(Self::render_stage_line(4, 4, "Configuring", percent));
    }

    /// Show a summary including install paths and rollback hint.
    pub fn show_summary(&self, summary: &CrossInstallSummary) {
        self.output.separator_with('=', 80);
        self.output.header("Summary");
        self.output.separator_with('=', 80);
        self.output.key_value(
            "Package",
            format!("{} {}", summary.package, summary.version),
        );

        if let Some(path) = &summary.installed_path {
            self.output.key_value("Installed", path);
        }
        if let Some(path) = &summary.binary_path {
            self.output.key_value("Binary", path);
        }
        if let Some(path) = &summary.desktop_path {
            self.output.key_value("Desktop", path);
        }

        if let Some(hint) = &summary.rollback_hint {
            self.output.hint("Rollback", hint);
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
        let bar = crate::cli::render::progress::stage_bar(filled, WIDTH);
        format!(
            "[{}/{}] {:<16} [{}] {:>3}%",
            step, total, stage, bar, bounded
        )
    }
}
