//! Output formatter for search operations.

use crate::cli::output::{CellColor, Column, Output, Row, Table};

#[derive(Debug, Clone, Default)]
pub struct SearchResultEntry {
    pub source: String,
    pub package: String,
    pub version: String,
    pub description: String,
    pub exact_match: bool,
    pub installed: bool,
}

pub struct SearchOutput {
    output: Output,
}

impl SearchOutput {
    pub fn new() -> Self {
        Self {
            output: Output::new(),
        }
    }

    pub fn show_results(&self, query: &str, results: &[SearchResultEntry]) {
        self.output
            .section_header(&format!("Searching for '{}'...", query));
        self.output.separator_with('=', 80);
        self.output.print("Search Results");
        self.output.separator_with('=', 80);

        if results.is_empty() {
            self.output.print("No matching packages found.");
            return;
        }

        let mut table = Table::new()
            .column(Column::new("Source", 14).color(CellColor::Cyan))
            .column(Column::new("Package", 20))
            .column(Column::new("Version", 14))
            .column(Column::new("Description", 30));

        for result in results {
            let package_label = if result.exact_match {
                format!("{} [exact]", result.package)
            } else {
                result.package.clone()
            };

            let source_cell = if result.installed {
                format!("{} [installed]", result.source)
            } else {
                result.source.clone()
            };

            let row = if result.installed {
                Row::new()
                    .cell_with_color(source_cell, CellColor::Green)
                    .cell_with_color(package_label, CellColor::Green)
                    .cell_with_color(result.version.as_str(), CellColor::Green)
                    .cell(result.description.as_str())
            } else if result.exact_match {
                Row::new()
                    .cell(source_cell)
                    .cell_with_color(package_label, CellColor::Bold)
                    .cell(result.version.as_str())
                    .cell(result.description.as_str())
            } else {
                Row::new()
                    .cell(source_cell)
                    .cell(result.package.as_str())
                    .cell(result.version.as_str())
                    .cell(result.description.as_str())
            };

            table = table.add_row(row);
        }

        self.output.table(&table);
    }

    pub fn show_summary(&self, query: &str, result_count: usize) {
        self.output.separator_with('=', 80);
        self.output.print("Summary");
        self.output.separator_with('=', 80);
        self.output.print(format!(
            "Found: {} package(s) matching '{}'",
            result_count, query
        ));

        if result_count > 0 {
            self.output
                .section_header("Use 'ii install <package>' to install");
        }
    }
}

impl Default for SearchOutput {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_result_defaults_to_unflagged() {
        let result = SearchResultEntry::default();
        assert!(!result.exact_match);
        assert!(!result.installed);
    }

    #[test]
    fn search_output_constructor_builds_default_instance() {
        let _ = SearchOutput::new();
    }
}
