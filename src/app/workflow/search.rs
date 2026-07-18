//! Search workflow and output formatting.

use crate::cli::output::{CellColor, Column, Output, OutputStyle, Row, Table};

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
        if self.output.style() == OutputStyle::Compact {
            self.output.print(format!("Search: \"{}\"", query));
            if results.is_empty() {
                self.output.print("No matches.");
                return;
            }
            for result in results {
                self.output.print(compact_result_line(result));
            }
            return;
        }

        self.output.header(format!("Search: \"{}\"", query));

        if results.is_empty() {
            self.output.print("No matching packages found.");
            return;
        }

        let mut table = Table::new()
            .column(Column::new("Type", 10).color(CellColor::Cyan))
            .column(Column::new("Package", 22))
            .column(Column::new("Version", 14))
            .column(Column::new("Status", 20))
            .column(Column::new("Description", 32));

        for result in results {
            let package_label = if result.exact_match {
                format!("{} [exact]", result.package)
            } else {
                result.package.clone()
            };

            let type_label = result.package_type.clone();
            let status = result_status(result);

            let row = if result.installed {
                Row::new()
                    .cell_with_color(type_label, CellColor::Green)
                    .cell_with_color(package_label, CellColor::Green)
                    .cell_with_color(result.version.as_str(), CellColor::Green)
                    .cell(status)
                    .cell(result.description.as_str())
            } else if result.exact_match {
                Row::new()
                    .cell(type_label)
                    .cell_with_color(package_label, CellColor::Bold)
                    .cell(result.version.as_str())
                    .cell(status)
                    .cell(result.description.as_str())
            } else {
                Row::new()
                    .cell(type_label)
                    .cell(result.package.as_str())
                    .cell(result.version.as_str())
                    .cell(status)
                    .cell(result.description.as_str())
            };

            table = table.add_row(row);
        }

        self.output.table(&table);
    }

    pub fn show_summary(&self, query: &str, result_count: usize) {
        self.output
            .print(format!("Matches: {} for \"{}\"", result_count, query));

        if result_count > 0 {
            self.output.print("Install: ii <package>");
        }
    }
}

fn result_status(result: &SearchResultEntry) -> String {
    match (result.exact_match, result.installed) {
        (true, true) => "Exact, installed".to_string(),
        (true, false) => "Exact".to_string(),
        (false, true) => "Installed".to_string(),
        (false, false) => "Match".to_string(),
    }
}

fn compact_result_line(result: &SearchResultEntry) -> String {
    format!(
        "{} {} {} {}",
        result.package_type,
        result.package,
        result.version,
        result_status(result).to_ascii_lowercase()
    )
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

    #[test]
    fn compact_result_omits_description_and_marks_status() {
        let line = compact_result_line(&SearchResultEntry {
            package_type: "tar".to_string(),
            package: "ripgrep".to_string(),
            version: "14.1".to_string(),
            description: "a long description that must not appear".to_string(),
            exact_match: true,
            installed: true,
            ..Default::default()
        });
        assert_eq!(line, "tar ripgrep 14.1 exact, installed");
        assert!(!line.contains("description"));
    }
}
