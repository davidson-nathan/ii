//! Output formatting for AppImage operations.

use crate::cli::output::Output;
use crate::infra::progress::formatter::format_size;

#[derive(Debug, Clone, Default)]
pub struct AppImageSummary {
    pub name: String,
    pub version: String,
    pub source: String,
    pub installed_path: Option<String>,
    pub binary_path: Option<String>,
    pub desktop_path: Option<String>,
}

#[derive(Debug)]
pub struct AppImageOutput {
    output: Output,
}

impl AppImageOutput {
    pub fn new() -> Self {
        Self {
            output: Output::new(),
        }
    }

    pub fn show_download(
        &self,
        filename: &str,
        downloaded: u64,
        total: u64,
        speed: Option<&str>,
        eta: Option<&str>,
    ) {
        self.output.separator_with('=', 80);
        self.output.print("Download Progress");
        self.output.separator_with('=', 80);
        self.output
            .progress_line(filename, downloaded, total, speed, eta);
    }

    pub fn show_install(&self, stage: &str, percent: u8) {
        self.output
            .print(render_stage_line(stage, percent.min(100)));
    }

    pub fn show_summary(&self, summary: &AppImageSummary) {
        self.output.separator_with('=', 80);
        self.output.print("Summary");
        self.output.separator_with('=', 80);
        self.output.print(format!(
            "Package:      {} {}",
            summary.name, summary.version
        ));
        self.output
            .print(format!("Source:       {}", summary.source.to_lowercase()));

        if let Some(path) = &summary.installed_path {
            self.output.print(format!("Installed:    {}", path));
        }
        if let Some(path) = &summary.binary_path {
            self.output.print(format!("Binary:       {}", path));
        }
        if let Some(path) = &summary.desktop_path {
            self.output.print(format!("Desktop:      {}", path));
        }

        self.output.blank();
        self.output.section_header(&format!(
            "{} {} installed successfully",
            summary.name, summary.version
        ));
    }

    pub fn show_update_available(
        &self,
        package: &str,
        installed_version: &str,
        available_version: &str,
        download_size_bytes: Option<u64>,
    ) {
        self.output
            .section_header("Checking for AppImage updates...");
        self.output.separator_with('=', 80);
        self.output.print("Update Available");
        self.output.separator_with('=', 80);
        self.output.print(format!("Package:      {}", package));
        self.output
            .print(format!("Installed:    {}", installed_version));
        self.output
            .print(format!("Available:    {}", available_version));
        self.output.print("Source:       appimage");

        self.output.separator_with('=', 80);
        self.output.print("Summary");
        self.output.separator_with('=', 80);
        if let Some(bytes) = download_size_bytes {
            self.output
                .print(format!("Download size: {}", format_size(bytes)));
        } else {
            self.output.print("Download size: unknown");
        }
    }
}

impl Default for AppImageOutput {
    fn default() -> Self {
        Self::new()
    }
}

fn render_stage_line(stage: &str, percent: u8) -> String {
    const WIDTH: usize = 39;
    let filled = (WIDTH * percent as usize) / 100;
    let bar = format!("{}{}", "#".repeat(filled), "-".repeat(WIDTH - filled));
    format!(":: {:<24} [{}] {:>3}%", stage, bar, percent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_stage_line_has_expected_shape() {
        let line = render_stage_line("Making executable", 100);
        assert!(line.contains("Making executable"));
        assert!(line.contains("100%"));
    }

    #[test]
    fn summary_defaults_are_empty() {
        let summary = AppImageSummary::default();
        assert!(summary.name.is_empty());
        assert!(summary.version.is_empty());
        assert!(summary.installed_path.is_none());
    }
}
