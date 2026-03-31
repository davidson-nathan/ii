//! Output formatting for cross-install package types (DEB, RPM, Tarball).

use crate::cli::output::Output;
use crate::infra::progress::formatter::format_size;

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
        self.output.print(format!("Name:         {}", info.name));
        self.output.print(format!("Version:      {}", info.version));

        if let Some(arch) = &info.architecture {
            self.output.print(format!("Architecture: {}", arch));
        }
        if let Some(maintainer) = &info.maintainer {
            self.output.print(format!("Maintainer:   {}", maintainer));
        }
        if let Some(homepage) = &info.homepage {
            self.output.print(format!("Homepage:     {}", homepage));
        }
        if let Some(license) = &info.license {
            self.output.print(format!("License:      {}", license));
        }
        if let Some(bytes) = info.size_bytes {
            self.output
                .print(format!("Size:         {}", format_size(bytes)));
        }
    }

    pub fn show_dependencies(&self, info: &DebInstallInfo) {
        print_section(&self.output, "Dependencies");
        self.output
            .print(format!("Required:     {}", joined_or_none(&info.depends)));
        self.output.print(format!(
            "Recommends:   {}",
            joined_or_none(&info.recommends)
        ));
        self.output
            .print(format!("Suggests:     {}", joined_or_none(&info.suggests)));
        self.output
            .print(format!("Conflicts:    {}", joined_or_none(&info.conflicts)));
        self.output
            .print(format!("Breaks:       {}", joined_or_none(&info.breaks)));
    }

    pub fn show_progress(&self, step: usize, total: usize, stage: &str, percent: u8) {
        self.output
            .print(render_stage_line(step, total, stage, percent));
    }

    pub fn show_summary(&self, info: &DebInstallInfo) {
        print_section(&self.output, "Summary");
        self.output
            .print(format!("Package:      {} {}", info.name, info.version));

        if let Some(path) = &info.install_path {
            self.output.print(format!("Installed:    {}", path));
        }
        if let Some(path) = &info.binary_path {
            self.output.print(format!("Binary:       {}", path));
        }
        if let Some(path) = &info.desktop_path {
            self.output.print(format!("Desktop:      {}", path));
        }
        if let Some(script_status) = &info.script_status {
            self.output
                .print(format!("Scripts:      {}", script_status));
        }

        self.output.blank();
        self.output.section_header(&format!(
            "{} {} installed successfully",
            info.name, info.version
        ));
    }
}

impl Default for DebInstallOutput {
    fn default() -> Self {
        Self::new()
    }
}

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
        self.output.print(format!("Name:         {}", info.name));
        self.output.print(format!("Version:      {}", info.version));

        if let Some(release) = &info.release {
            self.output.print(format!("Release:      {}", release));
        }
        if let Some(arch) = &info.architecture {
            self.output.print(format!("Architecture: {}", arch));
        }
        if let Some(vendor) = &info.vendor {
            self.output.print(format!("Vendor:       {}", vendor));
        }
        if let Some(license) = &info.license {
            self.output.print(format!("License:      {}", license));
        }
        if let Some(build_host) = &info.build_host {
            self.output.print(format!("Build Host:   {}", build_host));
        }
        if let Some(bytes) = info.size_bytes {
            self.output
                .print(format!("Size:         {}", format_size(bytes)));
        }
    }

    pub fn show_dependencies(&self, info: &RpmInstallInfo) {
        print_section(&self.output, "Dependencies");
        self.output
            .print(format!("Requires:     {}", joined_or_none(&info.requires)));
        self.output
            .print(format!("Provides:     {}", joined_or_none(&info.provides)));
        self.output
            .print(format!("Obsoletes:    {}", joined_or_none(&info.obsoletes)));
    }

    pub fn show_gpg_verification(&self, info: &RpmInstallInfo) {
        print_section(&self.output, "GPG Verification");
        self.output.print(format!(
            "Signature:    {}",
            info.gpg_signature.as_deref().unwrap_or("N/A")
        ));
        self.output.print(format!(
            "Key ID:       {}",
            info.gpg_key_id.as_deref().unwrap_or("N/A")
        ));
        self.output.print(format!(
            "Status:       {}",
            info.gpg_status.as_deref().unwrap_or("unknown")
        ));
    }

    pub fn show_progress(&self, step: usize, total: usize, stage: &str, percent: u8) {
        self.output
            .print(render_stage_line(step, total, stage, percent));
    }

    pub fn show_summary(&self, info: &RpmInstallInfo) {
        print_section(&self.output, "Summary");

        let release_suffix = info
            .release
            .as_ref()
            .map(|release| format!("-{}", release))
            .unwrap_or_default();

        self.output.print(format!(
            "Package:      {} {}{}",
            info.name, info.version, release_suffix
        ));

        if let Some(path) = &info.install_path {
            self.output.print(format!("Installed:    {}", path));
        }
        if let Some(path) = &info.binary_path {
            self.output.print(format!("Binary:       {}", path));
        }
        if let Some(path) = &info.desktop_path {
            self.output.print(format!("Desktop:      {}", path));
        }

        self.output.blank();
        self.output.section_header(&format!(
            "{} {}{} installed successfully",
            info.name, info.version, release_suffix
        ));
    }
}

impl Default for RpmInstallOutput {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Default)]
pub struct TarballInstallInfo {
    pub name: String,
    pub version: String,
    pub archive: String,
    pub platform: Option<String>,
    pub size_bytes: Option<u64>,
    pub extracted_files: Option<u64>,
    pub extracted_size_bytes: Option<u64>,
    pub install_path: Option<String>,
    pub binary_path: Option<String>,
    pub desktop_path: Option<String>,
}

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
        self.output.print(format!("Name:         {}", info.name));
        self.output.print(format!("Version:      {}", info.version));
        self.output.print(format!("Archive:      {}", info.archive));

        if let Some(bytes) = info.size_bytes {
            self.output
                .print(format!("Size:         {}", format_size(bytes)));
        }
        if let Some(platform) = &info.platform {
            self.output.print(format!("Platform:     {}", platform));
        }
    }

    pub fn show_download_progress(
        &self,
        archive: &str,
        downloaded: u64,
        total: u64,
        speed: Option<&str>,
        eta: Option<&str>,
    ) {
        print_section(&self.output, "Download Progress");
        self.output
            .progress_line(archive, downloaded, total, speed, eta);
    }

    pub fn show_extraction(
        &self,
        percent: u8,
        extracted_files: Option<u64>,
        extracted_size: Option<u64>,
    ) {
        print_section(&self.output, "Installation Progress");
        self.output
            .print(render_stage_line(1, 3, "Extracting", percent));

        if let Some(file_count) = extracted_files {
            let size = extracted_size
                .map(format_size)
                .unwrap_or_else(|| "unknown size".to_string());
            self.output
                .print(format!("      Extracted {} files ({})", file_count, size));
        }
    }

    pub fn show_launcher_creation(&self, launcher_path: &str, target_path: &str, percent: u8) {
        self.output
            .print(render_stage_line(2, 3, "Creating launcher", percent));
        self.output
            .print(format!("      {} -> {}", launcher_path, target_path));
    }

    pub fn show_summary(&self, info: &TarballInstallInfo) {
        print_section(&self.output, "Summary");
        self.output
            .print(format!("Package:      {} {}", info.name, info.version));

        if let Some(path) = &info.install_path {
            self.output.print(format!("Installed:    {}", path));
        }
        if let Some(path) = &info.binary_path {
            self.output.print(format!("Binary:       {}", path));
        }
        if let Some(path) = &info.desktop_path {
            self.output.print(format!("Desktop:      {}", path));
        }

        if let Some(file_count) = info.extracted_files {
            let size = info
                .extracted_size_bytes
                .map(format_size)
                .unwrap_or_else(|| "unknown size".to_string());
            self.output
                .print(format!("Files:        {} files ({})", file_count, size));
        }

        self.output.blank();
        self.output.section_header(&format!(
            "{} {} installed successfully",
            info.name, info.version
        ));
    }
}

impl Default for TarballInstallOutput {
    fn default() -> Self {
        Self::new()
    }
}

fn print_section(output: &Output, title: &str) {
    output.separator_with('=', 80);
    output.print(title);
    output.separator_with('=', 80);
}

fn joined_or_none(values: &[String]) -> String {
    if values.is_empty() {
        "(none)".to_string()
    } else {
        values.join(", ")
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joined_or_none_returns_none_for_empty_input() {
        let items: Vec<String> = Vec::new();
        assert_eq!(joined_or_none(&items), "(none)");
    }

    #[test]
    fn joined_or_none_joins_values_with_commas() {
        let items = vec!["a".to_string(), "b".to_string()];
        assert_eq!(joined_or_none(&items), "a, b");
    }

    #[test]
    fn render_stage_line_has_expected_shape() {
        let line = render_stage_line(2, 4, "Installing", 75);
        assert!(line.contains("[2/4]"));
        assert!(line.contains("Installing"));
        assert!(line.contains("75%"));
    }

    #[test]
    fn render_stage_line_caps_percent() {
        let line = render_stage_line(1, 3, "Downloading", 255);
        assert!(line.contains("100%"));
    }

    #[test]
    fn deb_install_info_defaults_to_empty_lists() {
        let info = DebInstallInfo::default();
        assert!(info.depends.is_empty());
        assert!(info.recommends.is_empty());
        assert!(info.suggests.is_empty());
    }

    #[test]
    fn rpm_install_info_defaults_to_empty_lists() {
        let info = RpmInstallInfo::default();
        assert!(info.requires.is_empty());
        assert!(info.provides.is_empty());
        assert!(info.obsoletes.is_empty());
    }

    #[test]
    fn tarball_install_info_defaults_to_empty_optional_stats() {
        let info = TarballInstallInfo::default();
        assert!(info.extracted_files.is_none());
        assert!(info.extracted_size_bytes.is_none());
    }
}
