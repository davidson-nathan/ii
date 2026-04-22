//! Search workflow and output formatting.

use crate::cli::output::{CellColor, Column, Output, Row, Table};

/// Normalize a repo type string to a short, user-friendly package type label.
pub fn repo_type_to_package_type(repo_type: &str) -> String {
    match repo_type.to_ascii_lowercase().as_str() {
        "deb" | "debian" => "deb".to_string(),
        "rpm" => "rpm".to_string(),
        "tarball" | "tar" | "cross-tar" => "tar".to_string(),
        "zst" | "zstd" => "zst".to_string(),
        "appimage" | "appi" => "appimage".to_string(),
        "flatpak" => "flatpak".to_string(),
        "git" | "github" | "gitlab" | "git-github" | "git-gitlab" => "git".to_string(),
        "native" | "sys" | "system" => "native".to_string(),
        other => other.to_string(),
    }
}

#[derive(Debug, Clone, Default)]
pub struct SearchResultEntry {
    pub source: String,
    pub package_type: String,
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
            .column(Column::new("Type", 10).color(CellColor::Cyan))
            .column(Column::new("Package", 22))
            .column(Column::new("Version", 14))
            .column(Column::new("Description", 32));

        for result in results {
            let package_label = if result.exact_match {
                format!("{} [exact]", result.package)
            } else {
                result.package.clone()
            };

            let type_label = if result.installed {
                format!("{} [installed]", result.package_type)
            } else {
                result.package_type.clone()
            };

            let row = if result.installed {
                Row::new()
                    .cell_with_color(type_label, CellColor::Green)
                    .cell_with_color(package_label, CellColor::Green)
                    .cell_with_color(result.version.as_str(), CellColor::Green)
                    .cell(result.description.as_str())
            } else if result.exact_match {
                Row::new()
                    .cell(type_label)
                    .cell_with_color(package_label, CellColor::Bold)
                    .cell(result.version.as_str())
                    .cell(result.description.as_str())
            } else {
                Row::new()
                    .cell(type_label)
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
            self.output.section_header("Use 'ii <package>' to install");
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

    #[test]
    fn test_repo_type_to_package_type() {
        assert_eq!(repo_type_to_package_type("deb"), "deb");
        assert_eq!(repo_type_to_package_type("rpm"), "rpm");
        assert_eq!(repo_type_to_package_type("tarball"), "tar");
        assert_eq!(repo_type_to_package_type("tar"), "tar");
        assert_eq!(repo_type_to_package_type("Tarball"), "tar");
        assert_eq!(repo_type_to_package_type("TARBALL"), "tar");
        assert_eq!(repo_type_to_package_type("zst"), "zst");
        assert_eq!(repo_type_to_package_type("native"), "native");
        assert_eq!(repo_type_to_package_type("git"), "git");
        assert_eq!(repo_type_to_package_type("github"), "git");
        assert_eq!(repo_type_to_package_type("appimage"), "appimage");
        assert_eq!(repo_type_to_package_type("flatpak"), "flatpak");
        assert_eq!(repo_type_to_package_type("unknown"), "unknown");
    }
}
