//! Transaction Display
//!
//! Professional transaction summary display with pacman-style formatting.
//! Shows install, upgrade, remove, and keep-back sections.

use std::fmt;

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
        assert!(output.contains("Packages (1) to install:"));
        assert!(output.contains("vim-9.0.0"));
        assert!(output.contains("Summary"));
    }

    #[test]
    fn test_transaction_display_upgrades() {
        let display = TransactionDisplay::new()
            .use_colors(false)
            .add_upgrade(UpgradeInfo::new("curl", "7.80.0", "8.0.0"));

        let output = display.render();
        assert!(output.contains("Packages (1) to upgrade:"));
        assert!(output.contains("curl 7.80.0 -> 8.0.0"));
    }

    #[test]
    fn test_transaction_display_removes() {
        let display = TransactionDisplay::new()
            .use_colors(false)
            .add_remove(PackageInfo::new("old-package", "1.0.0"));

        let output = display.render();
        assert!(output.contains("Packages (1) to remove:"));
        assert!(output.contains("old-package-1.0.0"));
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
    fn test_format_size() {
        assert!(PackageInfo::format_size(1024).contains("KiB"));
        assert!(PackageInfo::format_size(1024 * 1024).contains("MiB"));
        assert!(PackageInfo::format_size(1024 * 1024 * 1024).contains("GiB"));
    }

    #[test]
    fn test_full_transaction() {
        let display = TransactionDisplay::new()
            .use_colors(false)
            .add_install(PackageInfo::new("vim", "9.0.0").with_size(1_000_000))
            .add_upgrade(UpgradeInfo::new("curl", "7.80.0", "8.0.0").with_download_size(500_000))
            .add_remove(PackageInfo::new("old-package", "1.0.0").with_size(200_000));

        let output = display.render();
        assert!(output.contains("Packages (1) to install:"));
        assert!(output.contains("Packages (1) to upgrade:"));
        assert!(output.contains("Packages (1) to remove:"));
        assert!(output.contains("Summary"));
        assert!(output.contains("Total Download Size"));
        assert!(output.contains("Net Change"));
    }
}
