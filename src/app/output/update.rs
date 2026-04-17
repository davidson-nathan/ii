//! Output formatter for update operations.

use crate::cli::output::{CellColor, Column, Output, Row, Table};
use crate::infra::progress::formatter::format_size;

#[derive(Debug, Clone, Default)]
pub struct UpdatePackage {
    pub name: String,
    pub current_version: String,
    pub new_version: String,
    pub download_bytes: u64,
    pub install_bytes: u64,
    pub changelog_summary: Option<String>,
    pub conflict: Option<String>,
    pub dependency_change: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateSummary {
    pub update_count: usize,
    pub total_download_bytes: u64,
    pub total_install_bytes: u64,
    pub failed: usize,
}

pub struct UpdateOutput {
    output: Output,
}

impl UpdateOutput {
    pub fn new() -> Self {
        Self {
            output: Output::new(),
        }
    }

    /// Format download size, showing "N/A" for unknown sizes
    fn format_download_size(bytes: u64) -> String {
        if bytes == 0 {
            "N/A".to_string()
        } else {
            format_size(bytes)
        }
    }

    pub fn show_available_updates(&self, updates: &[UpdatePackage]) {
        if updates.is_empty() {
            self.output.print("All packages are up to date.");
            return;
        }

        self.output.separator_with('=', 80);
        self.output.print("Available Updates");
        self.output.separator_with('=', 80);

        let mut table = Table::new()
            .column(Column::new("Package", 20).color(CellColor::Cyan))
            .column(Column::new("Current", 16))
            .column(Column::new("New", 16))
            .column(Column::new("Size", 12).color(CellColor::Yellow));

        for update in updates {
            table = table.add_row(
                Row::new()
                    .cell(update.name.as_str())
                    .cell(update.current_version.as_str())
                    .cell(update.new_version.as_str())
                    .cell(Self::format_download_size(update.download_bytes)),
            );
        }

        self.output.table(&table);

        for update in updates {
            if let Some(changelog) = &update.changelog_summary {
                self.output
                    .print(format!(" - {} changelog: {}", update.name, changelog));
            }
            if let Some(conflict) = &update.conflict {
                self.output
                    .warning(format!("{} conflict: {}", update.name, conflict));
            }
            if let Some(dep_change) = &update.dependency_change {
                self.output.print(format!(
                    " - {} dependency changes: {}",
                    update.name, dep_change
                ));
            }
        }
    }

    pub fn show_progress(&self, step: usize, total: usize, label: &str, percent: u8) {
        self.output
            .print(render_stage_line(step, total, label, percent));
    }

    pub fn show_summary(&self, summary: &UpdateSummary) {
        self.output.separator_with('=', 80);
        self.output.print("Summary");
        self.output.separator_with('=', 80);
        self.output.print(format!(
            "Updates available:    {} packages",
            summary.update_count
        ));
        self.output.print(format!(
            "Total download:       {}",
            Self::format_download_size(summary.total_download_bytes)
        ));
        self.output.print(format!(
            "Total install:        {}",
            Self::format_download_size(summary.total_install_bytes)
        ));

        if summary.failed > 0 {
            self.output.warning(format!(
                "{} package(s) failed during update.",
                summary.failed
            ));
        }
    }
}

impl Default for UpdateOutput {
    fn default() -> Self {
        Self::new()
    }
}

fn render_stage_line(step: usize, total: usize, stage: &str, percent: u8) -> String {
    const WIDTH: usize = 39;
    let bounded = percent.min(100);
    let filled = (WIDTH * bounded as usize) / 100;
    let bar = format!("{}{}", "#".repeat(filled), "-".repeat(WIDTH - filled));
    format!(
        "[{}/{}] {:<24} [{}] {:>3}%",
        step, total, stage, bar, bounded
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_stage_line_has_expected_shape() {
        let line = render_stage_line(1, 3, "Retrieving packages", 33);
        assert!(line.contains("[1/3]"));
        assert!(line.contains("Retrieving packages"));
        assert!(line.contains("33%"));
    }

    #[test]
    fn update_summary_defaults_to_zero() {
        let summary = UpdateSummary::default();
        assert_eq!(summary.update_count, 0);
        assert_eq!(summary.total_download_bytes, 0);
        assert_eq!(summary.total_install_bytes, 0);
        assert_eq!(summary.failed, 0);
    }

    #[test]
    fn update_package_defaults_to_empty_versions() {
        let pkg = UpdatePackage::default();
        assert!(pkg.current_version.is_empty());
        assert!(pkg.new_version.is_empty());
    }
}
