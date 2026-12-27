//! Transaction Display
//!
//! Professional transaction summary display with pacman-style formatting.
//! Shows install, upgrade, remove, and keep-back sections.

use std::fmt;

use crate::cli::output::{CellColor, Column, OutputStyle, Row, Table};
use crate::cli::theme::ThemeConfig;

/// Package information for transaction display
#[derive(Debug, Clone)]
pub struct PackageInfo {
    pub name: String,
    pub version: String,
    pub size: u64,
    pub repository: Option<String>,
    pub description: Option<String>,
}

impl PackageInfo {
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            version: version.into(),
            size: 0,
            repository: None,
            description: None,
        }
    }

    pub fn with_size(mut self, size: u64) -> Self {
        self.size = size;
        self
    }

    pub fn with_repository(mut self, repo: impl Into<String>) -> Self {
        self.repository = Some(repo.into());
        self
    }

    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }

    /// Format size as human-readable
    fn format_size(bytes: u64) -> String {
        const KB: u64 = 1024;
        const MB: u64 = KB * 1024;
        const GB: u64 = MB * 1024;

        if bytes >= GB {
            format!("{:.2} GiB", bytes as f64 / GB as f64)
        } else if bytes >= MB {
            format!("{:.1} MiB", bytes as f64 / MB as f64)
        } else if bytes >= KB {
            format!("{:.1} KiB", bytes as f64 / KB as f64)
        } else {
            format!("{} B", bytes)
        }
    }
}

/// Upgrade information with old and new versions
#[derive(Debug, Clone)]
pub struct UpgradeInfo {
    pub name: String,
    pub old_version: String,
    pub new_version: String,
    pub download_size: u64,
    pub repository: Option<String>,
}

impl UpgradeInfo {
    pub fn new(name: impl Into<String>, old: impl Into<String>, new: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            old_version: old.into(),
            new_version: new.into(),
            download_size: 0,
            repository: None,
        }
    }

    pub fn with_download_size(mut self, size: u64) -> Self {
        self.download_size = size;
        self
    }

    pub fn with_repository(mut self, repo: impl Into<String>) -> Self {
        self.repository = Some(repo.into());
        self
    }
}

/// Transaction summary statistics
#[derive(Debug, Clone, Default)]
pub struct TransactionSummary {
    pub download_size: u64,
    pub install_size: u64,
    pub net_change: i64,
}

impl TransactionSummary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_download(&mut self, size: u64) {
        self.download_size += size;
    }

    pub fn add_install(&mut self, size: u64) {
        self.install_size += size;
    }

    pub fn add_removal(&mut self, size: u64) {
        self.install_size = self.install_size.saturating_sub(size);
        self.net_change -= size as i64;
    }

    fn format_size(bytes: u64) -> String {
        PackageInfo::format_size(bytes)
    }

    fn format_signed_size(bytes: i64) -> String {
        const KB: i64 = 1024;
        const MB: i64 = KB * 1024;
        const GB: i64 = MB * 1024;

        let sign = if bytes >= 0 { "+" } else { "-" };
        let abs_bytes = bytes.abs();

        let formatted = if abs_bytes >= GB {
            format!("{:.2} GiB", abs_bytes as f64 / GB as f64)
        } else if abs_bytes >= MB {
            format!("{:.1} MiB", abs_bytes as f64 / MB as f64)
        } else if abs_bytes >= KB {
            format!("{:.1} KiB", abs_bytes as f64 / KB as f64)
        } else {
            format!("{} B", abs_bytes)
        };

        format!("{}{}", sign, formatted)
    }
}

/// Transaction display for showing package operations
#[derive(Debug, Clone, Default)]
pub struct TransactionDisplay {
    pub installs: Vec<PackageInfo>,
    pub upgrades: Vec<UpgradeInfo>,
    pub removes: Vec<PackageInfo>,
    pub keeps: Vec<PackageInfo>,
    pub use_colors: bool,
}

impl TransactionDisplay {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn use_colors(mut self, use_colors: bool) -> Self {
        self.use_colors = use_colors;
        self
    }

    pub fn add_install(mut self, package: PackageInfo) -> Self {
        self.installs.push(package);
        self
    }

    pub fn add_upgrade(mut self, upgrade: UpgradeInfo) -> Self {
        self.upgrades.push(upgrade);
        self
    }

    pub fn add_remove(mut self, package: PackageInfo) -> Self {
        self.removes.push(package);
        self
    }

    pub fn add_keep(mut self, package: PackageInfo) -> Self {
        self.keeps.push(package);
        self
    }

    /// Calculate transaction summary
    pub fn summary(&self) -> TransactionSummary {
        let mut summary = TransactionSummary::new();

        // Add install sizes
        for pkg in &self.installs {
            summary.add_download(pkg.size);
            summary.add_install(pkg.size);
        }

        // Add upgrade sizes
        for upgrade in &self.upgrades {
            summary.add_download(upgrade.download_size);
        }

        // Subtract removal sizes
        for pkg in &self.removes {
            summary.add_removal(pkg.size);
        }

        summary
    }

    /// Format a section header
    fn format_header(&self, text: &str) -> String {
        if self.use_colors {
            format!("\x1b[1;36m::\x1b[0m {}", text)
        } else {
            format!(":: {}", text)
        }
    }

    /// Render the transaction display
    pub fn render(&self) -> String {
        self.render_with_style(
            OutputStyle::Polished,
            &ThemeConfig::default_theme(),
            self.use_colors,
        )
    }

    /// Render a transaction using the selected global output style.
    pub fn render_with_style(
        &self,
        style: OutputStyle,
        theme: &ThemeConfig,
        use_colors: bool,
    ) -> String {
        if style == OutputStyle::Compact {
            return self.render_compact();
        }

        self.render_polished(theme, use_colors)
    }

    fn render_compact(&self) -> String {
        let mut output = String::new();
        for pkg in &self.installs {
            output.push_str(&format!("+ {} {}\n", pkg.name, pkg.version));
        }
        for upgrade in &self.upgrades {
            output.push_str(&format!(
                "↑ {} {} -> {}\n",
                upgrade.name, upgrade.old_version, upgrade.new_version
            ));
        }
        for pkg in &self.removes {
            output.push_str(&format!("- {} {}\n", pkg.name, pkg.version));
        }
        if !output.is_empty() {
            output.push_str(&format!(
                "Total: {} package(s)\n",
                self.installs.len() + self.upgrades.len() + self.removes.len()
            ));
        }
        output
    }

    fn render_polished(&self, theme: &ThemeConfig, use_colors: bool) -> String {
        if self.installs.is_empty()
            && self.upgrades.is_empty()
            && self.removes.is_empty()
            && self.keeps.is_empty()
        {
            return String::new();
        }

        let mut table = Table::new()
            .column(Column::new("Action", 10))
            .column(Column::new("Package", 22).color(CellColor::Cyan))
            .column(Column::new("Version", 24))
            .column(Column::new("Source", 16))
            .column(Column::new("Size", 12).color(CellColor::Dim));
        for pkg in &self.installs {
            table = table.add_row(
                Row::new()
                    .cell_with_color("Install", CellColor::Green)
                    .cell(pkg.name.as_str())
                    .cell(pkg.version.as_str())
                    .cell(pkg.repository.as_deref().unwrap_or("-"))
                    .cell(if pkg.size > 0 {
                        PackageInfo::format_size(pkg.size)
                    } else {
                        "-".to_string()
                    }),
            );
        }
        for upgrade in &self.upgrades {
            table = table.add_row(
                Row::new()
                    .cell_with_color("Update", CellColor::Yellow)
                    .cell(upgrade.name.as_str())
                    .cell(format!(
                        "{} -> {}",
                        upgrade.old_version, upgrade.new_version
                    ))
                    .cell(upgrade.repository.as_deref().unwrap_or("-"))
                    .cell(if upgrade.download_size > 0 {
                        PackageInfo::format_size(upgrade.download_size)
                    } else {
                        "-".to_string()
                    }),
            );
        }
        for pkg in &self.removes {
            table = table.add_row(
                Row::new()
                    .cell_with_color("Remove", CellColor::Red)
                    .cell(pkg.name.as_str())
                    .cell(pkg.version.as_str())
                    .cell(pkg.repository.as_deref().unwrap_or("-"))
                    .cell(if pkg.size > 0 {
                        PackageInfo::format_size(pkg.size)
                    } else {
                        "-".to_string()
                    }),
            );
        }
        for pkg in &self.keeps {
            table = table.add_row(
                Row::new()
                    .cell("Keep")
                    .cell(pkg.name.as_str())
                    .cell(pkg.version.as_str())
                    .cell(pkg.repository.as_deref().unwrap_or("-"))
                    .cell("-"),
            );
        }
        let summary = self.summary();
        let count =
            self.installs.len() + self.upgrades.len() + self.removes.len() + self.keeps.len();
        let mut output = format!("Transaction preview: {} package(s)\n", count);
        output.push_str(&table.polished(theme, use_colors, crate::infra::terminal::stdout_width()));
        output.push_str(&format!(
            "Total installed size: {}",
            TransactionSummary::format_size(summary.install_size)
        ));
        if summary.download_size > 0 {
            output.push_str(&format!(
                ", download: {}",
                TransactionSummary::format_size(summary.download_size)
            ));
        }
        output.push('\n');
        output
    }

    #[allow(dead_code)]
    fn render_legacy(&self) -> String {
        let mut output = String::new();
        let mut has_content = false;

        // Packages to install
        if !self.installs.is_empty() {
            has_content = true;
            output.push_str(
                &self.format_header(&format!("Packages ({}) to install:", self.installs.len())),
            );
            output.push('\n');

            for pkg in &self.installs {
                let size_str = if pkg.size > 0 {
                    format!(" ({})", PackageInfo::format_size(pkg.size))
                } else {
                    String::new()
                };
                output.push_str(&format!("  {}-{}{}\n", pkg.name, pkg.version, size_str));
            }
            output.push('\n');
        }

        // Packages to upgrade
        if !self.upgrades.is_empty() {
            has_content = true;
            output.push_str(
                &self.format_header(&format!("Packages ({}) to upgrade:", self.upgrades.len())),
            );
            output.push('\n');

            for upgrade in &self.upgrades {
                let size_str = if upgrade.download_size > 0 {
                    format!(" ({})", PackageInfo::format_size(upgrade.download_size))
                } else {
                    String::new()
                };
                output.push_str(&format!(
                    "  {} {} -> {}{}\n",
                    upgrade.name, upgrade.old_version, upgrade.new_version, size_str
                ));
            }
            output.push('\n');
        }

        // Packages to remove
        if !self.removes.is_empty() {
            has_content = true;
            output.push_str(
                &self.format_header(&format!("Packages ({}) to remove:", self.removes.len())),
            );
            output.push('\n');

            for pkg in &self.removes {
                output.push_str(&format!("  {}-{}\n", pkg.name, pkg.version));
            }
            output.push('\n');
        }

        // Packages kept back
        if !self.keeps.is_empty() {
            has_content = true;
            output.push_str(
                &self.format_header(&format!("Packages ({}) kept back:", self.keeps.len())),
            );
            output.push('\n');

            for pkg in &self.keeps {
                output.push_str(&format!("  {}-{}\n", pkg.name, pkg.version));
            }
            output.push('\n');
        }

        // Summary
        if has_content {
            let summary = self.summary();
            output.push_str(&self.format_header("Summary"));
            output.push('\n');

            if summary.download_size > 0 {
                output.push_str(&format!(
                    "  Total Download Size:    {}\n",
                    TransactionSummary::format_size(summary.download_size)
                ));
            }

            output.push_str(&format!(
                "  Total Installed Size:   {}\n",
                TransactionSummary::format_size(summary.install_size)
            ));

            output.push_str(&format!(
                "  Net Change:             {}\n",
                TransactionSummary::format_signed_size(summary.net_change)
            ));
        }

        output
    }
}

impl fmt::Display for TransactionDisplay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.render())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_package_info() {
        let pkg = PackageInfo::new("vim", "9.0.0")
            .with_size(10_000_000)
            .with_repository("core");

        assert_eq!(pkg.name, "vim");
        assert_eq!(pkg.version, "9.0.0");
        assert_eq!(pkg.size, 10_000_000);
        assert_eq!(pkg.repository, Some("core".to_string()));
    }

    #[test]
    fn test_upgrade_info() {
        let upgrade = UpgradeInfo::new("curl", "7.80.0", "8.0.0").with_download_size(500_000);

        assert_eq!(upgrade.name, "curl");
        assert_eq!(upgrade.old_version, "7.80.0");
        assert_eq!(upgrade.new_version, "8.0.0");
        assert_eq!(upgrade.download_size, 500_000);
    }

    #[test]
    fn test_transaction_display_empty() {
        let display = TransactionDisplay::new();
        let output = display.render();
        assert!(output.is_empty());
    }

    #[test]
    fn test_transaction_display_installs() {
        let display = TransactionDisplay::new()
            .use_colors(false)
            .add_install(PackageInfo::new("vim", "9.0.0").with_size(1_000_000));

        let output = display.render();
        assert!(output.contains("Transaction preview: 1 package(s)"));
        assert!(output.contains("Install"));
        assert!(output.contains("vim"));
        assert!(output.contains("Total installed size"));
    }

    #[test]
    fn test_transaction_display_upgrades() {
        let display = TransactionDisplay::new()
            .use_colors(false)
            .add_upgrade(UpgradeInfo::new("curl", "7.80.0", "8.0.0"));

        let output = display.render();
        assert!(output.contains("Update"));
        assert!(output.contains("curl"));
        assert!(output.contains("7.80.0 -> 8.0.0"));
    }

    #[test]
    fn test_transaction_display_removes() {
        let display = TransactionDisplay::new()
            .use_colors(false)
            .add_remove(PackageInfo::new("old-package", "1.0.0"));

        let output = display.render();
        assert!(output.contains("Remove"));
        assert!(output.contains("old-package"));
    }

    #[test]
    fn test_transaction_summary() {
        let mut summary = TransactionSummary::new();
        summary.add_download(1_000_000);
        summary.add_install(1_000_000);
        // After install: install_size = 1_000_000, net_change = 0 (starts at 0)
        summary.add_removal(500_000);
        // After removal: install_size = 500_000, net_change = -500_000

        assert_eq!(summary.download_size, 1_000_000);
        assert_eq!(summary.install_size, 500_000);
        assert_eq!(summary.net_change, -500_000);
    }

    #[test]
    fn test_full_transaction() {
        let display = TransactionDisplay::new()
            .use_colors(false)
            .add_install(PackageInfo::new("vim", "9.0.0").with_size(1_000_000))
            .add_upgrade(UpgradeInfo::new("curl", "7.80.0", "8.0.0").with_download_size(500_000))
            .add_remove(PackageInfo::new("old-package", "1.0.0").with_size(200_000));

        let output = display.render();
        assert!(output.contains("Install"));
        assert!(output.contains("Update"));
        assert!(output.contains("Remove"));
        assert!(output.contains("Total installed size"));
    }

    #[test]
    fn compact_transaction_uses_one_line_actions_and_total() {
        let display = TransactionDisplay::new()
            .add_install(PackageInfo::new("vim", "9.0"))
            .add_upgrade(UpgradeInfo::new("curl", "8.0", "8.1"))
            .add_remove(PackageInfo::new("nano", "7.0"));
        let output =
            display.render_with_style(OutputStyle::Compact, &ThemeConfig::default_theme(), false);
        assert_eq!(
            output,
            "+ vim 9.0\n↑ curl 8.0 -> 8.1\n- nano 7.0\nTotal: 3 package(s)\n"
        );
    }
}
