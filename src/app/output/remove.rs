//! Output formatter for remove operations.

use crate::cli::output::{CellColor, Column, Output, Row, Table};
use crate::infra::progress::formatter::format_size;

#[derive(Debug, Clone, Default)]
pub struct RemovePackageEntry {
    pub name: String,
    pub version: String,
    pub size_bytes: u64,
    pub config_action: String,
}

#[derive(Debug, Clone, Default)]
pub struct RemoveSummary {
    pub remove_count: usize,
    pub dependency_count: usize,
    pub free_space_bytes: u64,
    pub kept_configs_for: Vec<String>,
}

pub struct RemoveOutput {
    output: Output,
}

impl RemoveOutput {
    pub fn new() -> Self {
        Self {
            output: Output::new(),
        }
    }

    pub fn show_packages_to_remove(&self, packages: &[RemovePackageEntry]) {
        self.output.section_header("Removing packages...");
        self.output.separator_with('=', 80);
        self.output.print("Packages to Remove");
        self.output.separator_with('=', 80);

        if packages.is_empty() {
            self.output.print("No packages selected for removal.");
            return;
        }

        let mut table = Table::new()
            .column(Column::new("Package", 22).color(CellColor::Cyan))
            .column(Column::new("Version", 16))
            .column(Column::new("Size", 12).color(CellColor::Yellow))
            .column(Column::new("Config", 12));

        for package in packages {
            table = table.add_row(
                Row::new()
                    .cell(package.name.as_str())
                    .cell(package.version.as_str())
                    .cell(format_size(package.size_bytes))
                    .cell(package.config_action.as_str()),
            );
        }

        self.output.table(&table);
    }

    pub fn show_dependencies_to_remove(&self, dependencies: &[RemovePackageEntry]) {
        self.output.separator_with('=', 80);
        self.output.print("Dependencies to Remove");
        self.output.separator_with('=', 80);

        if dependencies.is_empty() {
            self.output.print("No dependent packages will be removed.");
            return;
        }

        let mut table = Table::new()
            .column(Column::new("Package", 22).color(CellColor::Cyan))
            .column(Column::new("Version", 16))
            .column(Column::new("Size", 12).color(CellColor::Yellow));

        for dep in dependencies {
            table = table.add_row(
                Row::new()
                    .cell(dep.name.as_str())
                    .cell(dep.version.as_str())
                    .cell(format_size(dep.size_bytes)),
            );
        }

        self.output.table(&table);
    }

    pub fn show_summary(&self, summary: &RemoveSummary) {
        self.output.separator_with('=', 80);
        self.output.print("Summary");
        self.output.separator_with('=', 80);

        self.output.print(format!(
            "Remove:           {} package(s)",
            summary.remove_count
        ));
        self.output.print(format!(
            "Dependencies:     {} package(s)",
            summary.dependency_count
        ));
        self.output.print(format!(
            "Free space:       {}",
            format_size(summary.free_space_bytes)
        ));

        if !summary.kept_configs_for.is_empty() {
            self.output.print(format!(
                "Configuration files kept for: {}",
                summary.kept_configs_for.join(", ")
            ));
        }
    }
}

impl Default for RemoveOutput {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_summary_defaults_to_zero_counts() {
        let summary = RemoveSummary::default();
        assert_eq!(summary.remove_count, 0);
        assert_eq!(summary.dependency_count, 0);
        assert_eq!(summary.free_space_bytes, 0);
        assert!(summary.kept_configs_for.is_empty());
    }

    #[test]
    fn remove_entry_defaults_to_empty_strings() {
        let entry = RemovePackageEntry::default();
        assert!(entry.name.is_empty());
        assert!(entry.version.is_empty());
        assert!(entry.config_action.is_empty());
    }
}
