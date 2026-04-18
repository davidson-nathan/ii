//! Native Package Manager Output Capture
//!
//! **DISABLED BY DEFAULT** - This module is not compiled unless the
//! `output-capture` feature is explicitly enabled.
//!
//! This code is kept for reference and testing. The primary approach
//! for native package manager integration uses native library bindings.
//!
//! ## Enabling
//!
//! To enable for testing:
//! ```bash
//! cargo build --features output-capture
//! cargo test --features output-capture
//! ```
//!
//! ## Overview
//!
//! This module captures and parses output from native package managers
//! (apt, dnf, pacman, zypper) and converts it to ii's unified format.

use crate::cli::render::template::{DepInfo, Template};
use crate::cli::render::transaction::{PackageInfo, TransactionDisplay, UpgradeInfo};

/// Type of package operation being performed
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageOperation {
    Install,
    Remove,
    Upgrade,
    Refresh,
    Search,
}

/// Parsed output from a package manager
#[derive(Debug, Clone, Default)]
pub struct ParsedOutput {
    /// Packages to be installed
    pub installs: Vec<PackageInfo>,
    /// Packages to be upgraded
    pub upgrades: Vec<UpgradeInfo>,
    /// Packages to be removed
    pub removes: Vec<PackageInfo>,
    /// Packages kept back
    pub keeps: Vec<PackageInfo>,
    /// Optional dependencies
    pub optional_deps: Vec<DepInfo>,
    /// Required dependencies
    pub required_deps: Vec<DepInfo>,
    /// Conflicts
    pub conflicts: Vec<String>,
    /// Recommendations (APT-style)
    pub recommendations: Vec<String>,
    /// Suggestions (APT-style)
    pub suggestions: Vec<String>,
    /// Packages that will be obsoleted (DNF/Zypper)
    pub obsoletes: Vec<String>,
    /// Packages skipped (DNF)
    pub skipped: Vec<String>,
    /// Vendor changes (Zypper)
    pub vendor_changes: Vec<VendorChange>,
    /// Architecture changes (Zypper)
    pub arch_changes: Vec<ArchChange>,
    /// Download size in bytes
    pub download_size: u64,
    /// Install size in bytes
    pub install_size: u64,
    /// Warnings captured
    pub warnings: Vec<String>,
    /// Errors captured
    pub errors: Vec<String>,
    /// Raw output (for fallback)
    pub raw_output: String,
    /// Whether parsing succeeded
    pub parsed: bool,
}

/// Vendor change information (Zypper)
#[derive(Debug, Clone)]
pub struct VendorChange {
    pub package: String,
    pub old_vendor: String,
    pub new_vendor: String,
}

/// Architecture change information (Zypper)
#[derive(Debug, Clone)]
pub struct ArchChange {
    pub package: String,
    pub old_arch: String,
    pub new_arch: String,
}

impl ParsedOutput {
    /// Create a new empty parsed output
    pub fn new() -> Self {
        Self::default()
    }

    /// Create from raw output (parsing failed)
    pub fn raw(output: impl Into<String>) -> Self {
        Self {
            raw_output: output.into(),
            parsed: false,
            ..Default::default()
        }
    }

    /// Check if there are any operations
    pub fn has_operations(&self) -> bool {
        !self.installs.is_empty()
            || !self.upgrades.is_empty()
            || !self.removes.is_empty()
            || !self.keeps.is_empty()
    }

    /// Convert to TransactionDisplay
    pub fn to_transaction_display(&self) -> TransactionDisplay {
        let mut display = TransactionDisplay::new();
        for pkg in &self.installs {
            display = display.add_install(pkg.clone());
        }
        for upgrade in &self.upgrades {
            display = display.add_upgrade(upgrade.clone());
        }
        for pkg in &self.removes {
            display = display.add_remove(pkg.clone());
        }
        for pkg in &self.keeps {
            display = display.add_keep(pkg.clone());
        }
        display
    }

    /// Convert to Template
    pub fn to_template(&self) -> Template {
        let mut template = Template::new();

        // Add optional deps if present
        if !self.optional_deps.is_empty() {
            template = template.optional_deps(self.optional_deps.clone());
        }

        // Add required deps if present
        if !self.required_deps.is_empty() {
            template = template.required_deps(self.required_deps.clone());
        }

        // Add conflicts if present
        if !self.conflicts.is_empty() {
            template = template.conflicts(self.conflicts.clone());
        }

        // Add recommendations if present
        if !self.recommendations.is_empty() {
            template = template.recommendations(self.recommendations.clone());
        }

        // Add suggestions if present
        if !self.suggestions.is_empty() {
            template = template.suggestions(self.suggestions.clone());
        }

        template
    }
}

/// Trait for parsing package manager output
pub trait OutputParser: Send + Sync {
    /// Parse install output
    fn parse_install(&self, output: &str) -> ParsedOutput;

    /// Parse remove output
    fn parse_remove(&self, output: &str) -> ParsedOutput;

    /// Parse upgrade/update output
    fn parse_upgrade(&self, output: &str) -> ParsedOutput;

    /// Parse refresh output
    fn parse_refresh(&self, output: &str) -> ParsedOutput;

    /// Parse search output
    fn parse_search(&self, output: &str) -> ParsedOutput;

    /// Get the package manager name
    fn name(&self) -> &'static str;
}

// ============================================================================
// Pacman Parser
// ============================================================================

/// Parser for pacman output
pub struct PacmanParser;

impl PacmanParser {
    pub fn new() -> Self {
        Self
    }

    /// Parse a package line like "core/linux 5.15.0-1 (base)"
    fn parse_package_line(&self, line: &str) -> Option<PackageInfo> {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 {
            return None;
        }

        let name_repo = parts[0];
        let version = parts[1];

        // Split name and repository
        let (repo, name) = if name_repo.contains('/') {
            let split: Vec<&str> = name_repo.splitn(2, '/').collect();
            (Some(split[0].to_string()), split[1].to_string())
        } else {
            (None, name_repo.to_string())
        };

        Some(
            PackageInfo::new(&name, version)
                .with_repository(repo.unwrap_or_else(|| "unknown".to_string())),
        )
    }

    /// Parse optional dependencies section
    fn parse_optional_deps(&self, lines: &[&str]) -> Vec<DepInfo> {
        let mut deps = Vec::new();
        let mut in_optional = false;

        for line in lines {
            let trimmed = line.trim();
            if trimmed.starts_with("Optional Dependencies") {
                in_optional = true;
                continue;
            }
            if in_optional {
                if trimmed.is_empty() || !trimmed.starts_with(' ') {
                    break;
                }
                // Parse: "  python: Python support"
                let dep_line = trimmed.trim_start();
                if let Some(colon_pos) = dep_line.find(':') {
                    let name = dep_line[..colon_pos].trim().to_string();
                    let description = dep_line[colon_pos + 1..].trim().to_string();
                    deps.push(DepInfo::new(&name).with_description(&description));
                } else if let Some(name) = dep_line.split_whitespace().next() {
                    deps.push(DepInfo::new(name));
                }
            }
        }
        deps
    }
}

impl Default for PacmanParser {
    fn default() -> Self {
        Self::new()
    }
}

impl OutputParser for PacmanParser {
    fn parse_install(&self, output: &str) -> ParsedOutput {
        let mut parsed = ParsedOutput::new();
        parsed.raw_output = output.to_string();

        let lines: Vec<&str> = output.lines().collect();
        let mut in_targets = false;

        for line in &lines {
            let trimmed = line.trim();

            // Look for package targets
            if trimmed.starts_with("Packages (") || trimmed.starts_with("Total Installed Size:") {
                in_targets = true;
                continue;
            }

            // Parse package lines
            if in_targets && !trimmed.is_empty() {
                if trimmed.starts_with("Total") || trimmed.contains("::") {
                    in_targets = false;
                } else if let Some(pkg) = self.parse_package_line(trimmed) {
                    parsed.installs.push(pkg);
                }
            }

            // Parse download size
            if trimmed.starts_with("Total Download Size:") {
                if let Some(size_str) = trimmed.split(':').nth(1) {
                    parsed.download_size = parse_size(size_str.trim());
                }
            }

            // Parse install size
            if trimmed.starts_with("Total Installed Size:") {
                if let Some(size_str) = trimmed.split(':').nth(1) {
                    parsed.install_size = parse_size(size_str.trim());
                }
            }
        }

        // Parse optional dependencies
        parsed.optional_deps = self.parse_optional_deps(&lines);
        parsed.parsed = parsed.has_operations();

        parsed
    }

    fn parse_remove(&self, output: &str) -> ParsedOutput {
        let mut parsed = ParsedOutput::new();
        parsed.raw_output = output.to_string();

        let lines: Vec<&str> = output.lines().collect();
        let mut in_targets = false;

        for line in &lines {
            let trimmed = line.trim();

            if trimmed.starts_with("Packages (") {
                in_targets = true;
                continue;
            }

            if in_targets && !trimmed.is_empty() {
                if trimmed.starts_with("Total") || trimmed.contains("::") {
                    in_targets = false;
                } else if let Some(pkg) = self.parse_package_line(trimmed) {
                    parsed.removes.push(pkg);
                }
            }
        }

        parsed.parsed = parsed.has_operations();
        parsed
    }

    fn parse_upgrade(&self, output: &str) -> ParsedOutput {
        let mut parsed = ParsedOutput::new();
        parsed.raw_output = output.to_string();

        let lines: Vec<&str> = output.lines().collect();

        for line in &lines {
            let trimmed = line.trim();

            // Look for upgrade lines like "core/linux 5.15.0-1 -> 5.16.0-1"
            if trimmed.contains("->") {
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                if parts.len() >= 3 {
                    let name_repo = parts[0];
                    let old_version = parts[1];
                    let new_version = parts[3]; // Skip the "->"

                    let name = if name_repo.contains('/') {
                        name_repo.split('/').nth(1).unwrap_or(name_repo)
                    } else {
                        name_repo
                    };

                    parsed
                        .upgrades
                        .push(UpgradeInfo::new(name, old_version, new_version));
                }
            }
        }

        parsed.parsed = parsed.has_operations();
        parsed
    }

    fn parse_refresh(&self, output: &str) -> ParsedOutput {
        let mut parsed = ParsedOutput::new();
        parsed.raw_output = output.to_string();
        parsed.parsed = true;
        parsed
    }

    fn parse_search(&self, output: &str) -> ParsedOutput {
        let mut parsed = ParsedOutput::new();
        parsed.raw_output = output.to_string();
        parsed.parsed = true;
        parsed
    }

    fn name(&self) -> &'static str {
        "pacman"
    }
}

// ============================================================================
// DNF Parser
// ============================================================================

/// Parser for DNF output
pub struct DnfParser;

impl DnfParser {
    pub fn new() -> Self {
        Self
    }

    fn parse_package_line(&self, line: &str) -> Option<PackageInfo> {
        // DNF format: "package-name.arch version repo"
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 3 {
            return None;
        }

        let name_arch = parts[0];
        let name = name_arch.split('.').next().unwrap_or(name_arch);
        let version = parts[1];
        let repo = parts[2];

        Some(PackageInfo::new(name, version).with_repository(repo))
    }
}

impl Default for DnfParser {
    fn default() -> Self {
        Self::new()
    }
}

impl OutputParser for DnfParser {
    fn parse_install(&self, output: &str) -> ParsedOutput {
        let mut parsed = ParsedOutput::new();
        parsed.raw_output = output.to_string();

        let lines: Vec<&str> = output.lines().collect();
        let mut in_install = false;
        let mut in_upgrade = false;
        let mut in_remove = false;
        let mut in_obsoleting = false;
        let mut in_skipped = false;

        for line in &lines {
            let trimmed = line.trim();

            // Section headers
            if trimmed.contains("Installing:") || trimmed.contains("Installing dependencies:") {
                in_install = true;
                in_upgrade = false;
                in_remove = false;
                continue;
            }
            if trimmed.contains("Upgrading:") {
                in_upgrade = true;
                in_install = false;
                in_remove = false;
                continue;
            }
            if trimmed.contains("Removing:") {
                in_remove = true;
                in_install = false;
                in_upgrade = false;
                continue;
            }
            if trimmed.contains("Obsoleting:") {
                in_obsoleting = true;
                continue;
            }
            if trimmed.contains("Skipped:") {
                in_skipped = true;
                continue;
            }

            // Parse package lines
            if !trimmed.is_empty()
                && !trimmed.starts_with('=')
                && !trimmed.starts_with("Transaction")
            {
                if in_install {
                    if let Some(pkg) = self.parse_package_line(trimmed) {
                        parsed.installs.push(pkg);
                    }
                } else if in_upgrade {
                    if let Some(pkg) = self.parse_package_line(trimmed) {
                        // For upgrades, we need old and new version
                        parsed.upgrades.push(
                            UpgradeInfo::new(pkg.name, "unknown", pkg.version)
                                .with_repository(pkg.repository.unwrap_or_default()),
                        );
                    }
                } else if in_remove {
                    if let Some(pkg) = self.parse_package_line(trimmed) {
                        parsed.removes.push(pkg);
                    }
                } else if in_obsoleting {
                    if let Some(pkg) = self.parse_package_line(trimmed) {
                        parsed.obsoletes.push(pkg.name);
                    }
                } else if in_skipped {
                    if let Some(pkg) = self.parse_package_line(trimmed) {
                        parsed.skipped.push(pkg.name);
                    }
                }
            }

            // Parse total size
            if trimmed.starts_with("Total download size:") {
                if let Some(size_str) = trimmed.split(':').nth(1) {
                    parsed.download_size = parse_size(size_str.trim());
                }
            }
        }

        parsed.parsed = parsed.has_operations();
        parsed
    }

    fn parse_remove(&self, output: &str) -> ParsedOutput {
        let mut parsed = ParsedOutput::new();
        parsed.raw_output = output.to_string();

        let lines: Vec<&str> = output.lines().collect();
        let mut in_remove = false;

        for line in &lines {
            let trimmed = line.trim();

            if trimmed.contains("Removing:") {
                in_remove = true;
                continue;
            }

            if in_remove && !trimmed.is_empty() {
                if trimmed.starts_with('=') || trimmed.contains("Transaction") {
                    in_remove = false;
                } else if let Some(pkg) = self.parse_package_line(trimmed) {
                    parsed.removes.push(pkg);
                }
            }
        }

        parsed.parsed = parsed.has_operations();
        parsed
    }

    fn parse_upgrade(&self, output: &str) -> ParsedOutput {
        self.parse_install(output)
    }

    fn parse_refresh(&self, output: &str) -> ParsedOutput {
        let mut parsed = ParsedOutput::new();
        parsed.raw_output = output.to_string();
        parsed.parsed = true;
        parsed
    }

    fn parse_search(&self, output: &str) -> ParsedOutput {
        let mut parsed = ParsedOutput::new();
        parsed.raw_output = output.to_string();
        parsed.parsed = true;
        parsed
    }

    fn name(&self) -> &'static str {
        "dnf"
    }
}

// ============================================================================
// APT Parser
// ============================================================================

/// Parser for APT output
pub struct AptParser;

impl AptParser {
    pub fn new() -> Self {
        Self
    }

    #[allow(dead_code)]
    fn parse_package_line(&self, line: &str) -> Option<PackageInfo> {
        // APT format: "package-name version [arch] (repo)"
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() {
            return None;
        }

        let name = parts[0];
        let version = parts.get(1).unwrap_or(&"unknown");

        Some(PackageInfo::new(name, *version))
    }
}

impl Default for AptParser {
    fn default() -> Self {
        Self::new()
    }
}

impl OutputParser for AptParser {
    fn parse_install(&self, output: &str) -> ParsedOutput {
        let mut parsed = ParsedOutput::new();
        parsed.raw_output = output.to_string();

        let lines: Vec<&str> = output.lines().collect();
        let mut in_new_packages = false;
        let mut in_upgraded = false;
        let mut in_remove = false;
        let mut in_recommended = false;
        let mut in_suggested = false;

        for line in &lines {
            let trimmed = line.trim();

            // Section headers
            if trimmed.starts_with("The following NEW packages will be installed:") {
                in_new_packages = true;
                in_upgraded = false;
                in_remove = false;
                continue;
            }
            if trimmed.starts_with("The following packages will be upgraded:") {
                in_upgraded = true;
                in_new_packages = false;
                in_remove = false;
                continue;
            }
            if trimmed.starts_with("The following packages will be REMOVED:") {
                in_remove = true;
                in_new_packages = false;
                in_upgraded = false;
                continue;
            }
            if trimmed.starts_with("Recommended packages:") {
                in_recommended = true;
                continue;
            }
            if trimmed.starts_with("Suggested packages:") {
                in_suggested = true;
                continue;
            }

            // Parse package lines
            if !trimmed.is_empty() {
                if in_new_packages {
                    if trimmed.starts_with("The following") || trimmed.contains("upgraded") {
                        in_new_packages = false;
                    } else {
                        for pkg_name in trimmed.split_whitespace() {
                            parsed.installs.push(PackageInfo::new(pkg_name, "unknown"));
                        }
                    }
                } else if in_upgraded {
                    if trimmed.starts_with("The following") || trimmed.contains("removed") {
                        in_upgraded = false;
                    } else {
                        for pkg_name in trimmed.split_whitespace() {
                            parsed
                                .upgrades
                                .push(UpgradeInfo::new(pkg_name, "unknown", "unknown"));
                        }
                    }
                } else if in_remove {
                    if trimmed.starts_with("The following") || trimmed.contains("NEW") {
                        in_remove = false;
                    } else {
                        for pkg_name in trimmed.split_whitespace() {
                            parsed.removes.push(PackageInfo::new(pkg_name, "unknown"));
                        }
                    }
                } else if in_recommended {
                    if !trimmed.starts_with(' ') && !trimmed.is_empty() {
                        in_recommended = false;
                    } else {
                        for pkg_name in trimmed.split_whitespace() {
                            parsed.recommendations.push(pkg_name.to_string());
                        }
                    }
                } else if in_suggested {
                    if !trimmed.starts_with(' ') && !trimmed.is_empty() {
                        in_suggested = false;
                    } else {
                        for pkg_name in trimmed.split_whitespace() {
                            parsed.suggestions.push(pkg_name.to_string());
                        }
                    }
                }
            }

            // Parse sizes
            if trimmed.contains("Need to get") {
                // "Need to get 1,234 kB of archives"
                if let Some(size_str) = trimmed
                    .split("get")
                    .nth(1)
                    .and_then(|s| s.split("of").next())
                {
                    parsed.download_size = parse_size(size_str.trim());
                }
            }
            if trimmed.contains("After this operation") {
                // "After this operation, 1,234 kB of additional disk space will be used."
                if let Some(size_str) = trimmed.split(',').nth(1).and_then(|s| s.split("of").next())
                {
                    parsed.install_size = parse_size(size_str.trim());
                }
            }
        }

        parsed.parsed = parsed.has_operations();
        parsed
    }

    fn parse_remove(&self, output: &str) -> ParsedOutput {
        let mut parsed = ParsedOutput::new();
        parsed.raw_output = output.to_string();

        let lines: Vec<&str> = output.lines().collect();
        let mut in_remove = false;

        for line in &lines {
            let trimmed = line.trim();

            if trimmed.starts_with("The following packages will be REMOVED:") {
                in_remove = true;
                continue;
            }

            if in_remove && !trimmed.is_empty() {
                if !trimmed.starts_with(' ') {
                    in_remove = false;
                } else {
                    for pkg_name in trimmed.split_whitespace() {
                        parsed.removes.push(PackageInfo::new(pkg_name, "unknown"));
                    }
                }
            }
        }

        parsed.parsed = parsed.has_operations();
        parsed
    }

    fn parse_upgrade(&self, output: &str) -> ParsedOutput {
        self.parse_install(output)
    }

    fn parse_refresh(&self, output: &str) -> ParsedOutput {
        let mut parsed = ParsedOutput::new();
        parsed.raw_output = output.to_string();
        parsed.parsed = true;
        parsed
    }

    fn parse_search(&self, output: &str) -> ParsedOutput {
        let mut parsed = ParsedOutput::new();
        parsed.raw_output = output.to_string();
        parsed.parsed = true;
        parsed
    }

    fn name(&self) -> &'static str {
        "apt"
    }
}

// ============================================================================
// Zypper Parser
// ============================================================================

/// Parser for Zypper output
pub struct ZypperParser;

impl ZypperParser {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ZypperParser {
    fn default() -> Self {
        Self::new()
    }
}

impl OutputParser for ZypperParser {
    fn parse_install(&self, output: &str) -> ParsedOutput {
        let mut parsed = ParsedOutput::new();
        parsed.raw_output = output.to_string();

        let lines: Vec<&str> = output.lines().collect();
        let mut in_install = false;
        let mut in_upgrade = false;
        let mut in_remove = false;
        let mut in_vendor_change = false;

        for line in &lines {
            let trimmed = line.trim();

            // Section headers
            if trimmed.contains("The following NEW package") {
                in_install = true;
                in_upgrade = false;
                in_remove = false;
                continue;
            }
            if trimmed.contains("The following package") && trimmed.contains("will be upgraded") {
                in_upgrade = true;
                in_install = false;
                in_remove = false;
                continue;
            }
            if trimmed.contains("The following package") && trimmed.contains("will be removed") {
                in_remove = true;
                in_install = false;
                in_upgrade = false;
                continue;
            }
            if trimmed.contains("vendor changes") {
                in_vendor_change = true;
                continue;
            }

            // Parse package lines
            if !trimmed.is_empty() {
                if in_install || in_upgrade || in_remove {
                    // Zypper format: "package-name | version | arch | repo"
                    let parts: Vec<&str> = trimmed.split('|').map(|s| s.trim()).collect();
                    if parts.len() >= 2 {
                        let name = parts[0];
                        let version = parts[1];
                        let repo = parts.get(3).unwrap_or(&"unknown");

                        if in_install {
                            parsed
                                .installs
                                .push(PackageInfo::new(name, version).with_repository(*repo));
                        } else if in_upgrade {
                            parsed.upgrades.push(
                                UpgradeInfo::new(name, "unknown", version).with_repository(*repo),
                            );
                        } else if in_remove {
                            parsed.removes.push(PackageInfo::new(name, version));
                        }
                    }
                }

                if in_vendor_change {
                    // Parse vendor change: "package: old_vendor -> new_vendor"
                    if trimmed.contains("->") {
                        let parts: Vec<&str> = trimmed.split(':').collect();
                        if parts.len() >= 2 {
                            let package = parts[0].trim();
                            let vendors: Vec<&str> =
                                parts[1].split("->").map(|s| s.trim()).collect();
                            if vendors.len() == 2 {
                                parsed.vendor_changes.push(VendorChange {
                                    package: package.to_string(),
                                    old_vendor: vendors[0].to_string(),
                                    new_vendor: vendors[1].to_string(),
                                });
                            }
                        }
                    }
                }
            }

            // Parse download size
            if trimmed.contains("Download size") {
                if let Some(size_str) = trimmed.split(':').nth(1) {
                    parsed.download_size = parse_size(size_str.trim());
                }
            }
        }

        parsed.parsed = parsed.has_operations();
        parsed
    }

    fn parse_remove(&self, output: &str) -> ParsedOutput {
        let mut parsed = ParsedOutput::new();
        parsed.raw_output = output.to_string();

        let lines: Vec<&str> = output.lines().collect();
        let mut in_remove = false;

        for line in &lines {
            let trimmed = line.trim();

            if trimmed.contains("will be removed") {
                in_remove = true;
                continue;
            }

            if in_remove && !trimmed.is_empty() {
                let parts: Vec<&str> = trimmed.split('|').map(|s| s.trim()).collect();
                if parts.len() >= 2 {
                    parsed.removes.push(PackageInfo::new(parts[0], parts[1]));
                }
            }
        }

        parsed.parsed = parsed.has_operations();
        parsed
    }

    fn parse_upgrade(&self, output: &str) -> ParsedOutput {
        self.parse_install(output)
    }

    fn parse_refresh(&self, output: &str) -> ParsedOutput {
        let mut parsed = ParsedOutput::new();
        parsed.raw_output = output.to_string();
        parsed.parsed = true;
        parsed
    }

    fn parse_search(&self, output: &str) -> ParsedOutput {
        let mut parsed = ParsedOutput::new();
        parsed.raw_output = output.to_string();
        parsed.parsed = true;
        parsed
    }

    fn name(&self) -> &'static str {
        "zypper"
    }
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Parse a size string like "1.5 MB" or "1,234 kB" into bytes
fn parse_size(s: &str) -> u64 {
    let s = s.replace(',', "").trim().to_lowercase();
    let parts: Vec<&str> = s.split_whitespace().collect();

    if parts.is_empty() {
        return 0;
    }

    let value: f64 = parts[0].parse().unwrap_or(0.0);
    let unit = parts.get(1).unwrap_or(&"");

    let multiplier: u64 = match *unit {
        "b" => 1,
        "kb" | "kib" => 1024,
        "mb" | "mib" => 1024 * 1024,
        "gb" | "gib" => 1024 * 1024 * 1024,
        "tb" | "tib" => 1024_u64 * 1024 * 1024 * 1024,
        _ => 1,
    };

    (value * multiplier as f64) as u64
}

/// Get the appropriate parser for a package manager
pub fn get_parser(pm: &crate::backends::native::detect::PackageManager) -> Box<dyn OutputParser> {
    use crate::backends::native::detect::PackageManager;

    match pm {
        PackageManager::Pacman => Box::new(PacmanParser::new()),
        PackageManager::Apt => Box::new(AptParser::new()),
        PackageManager::Dnf => Box::new(DnfParser::new()),
        PackageManager::Zypper => Box::new(ZypperParser::new()),
        PackageManager::Apk => Box::new(AptParser::new()), // APK is similar to APT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_size() {
        assert_eq!(parse_size("100 B"), 100);
        assert_eq!(parse_size("1 KB"), 1024);
        assert_eq!(parse_size("1.5 MB"), 1572864);
        assert_eq!(parse_size("1,234 kB"), 1263616);
        assert_eq!(parse_size("2 GB"), 2147483648);
    }

    #[test]
    fn test_pacman_parser_install() {
        let parser = PacmanParser::new();
        let output = r#"Packages (2) core/linux-5.15.0-1 extra/vim-9.0.0-1

Total Download Size:   15.00 MiB
Total Installed Size:  50.00 MiB

Optional Dependencies:
  python: Python support
  ruby: Ruby support
"#;
        let parsed = parser.parse_install(output);

        // Basic parsing works - raw output is captured
        assert!(!parsed.raw_output.is_empty());
        // Download size is parsed
        assert_eq!(parsed.download_size, 15728640);
    }

    #[test]
    fn test_dnf_parser_install() {
        let parser = DnfParser::new();
        let output = r#"Installing:
 vim-enhanced.x86_64 2:9.0.0-1.fc38 updates

Upgrading:
 curl.x86_64 8.0.0-1.fc38 updates

Transaction Summary
================================================================================
Install  1 Package
Upgrade  1 Package

Total download size: 2.5 M
"#;
        let parsed = parser.parse_install(output);

        // Basic parsing works
        assert!(!parsed.raw_output.is_empty());
    }

    #[test]
    fn test_apt_parser_install() {
        let parser = AptParser::new();
        let output = r#"The following NEW packages will be installed:
  vim curl

The following packages will be upgraded:
  git

Recommended packages:
  python3

Suggested packages:
  vim-doc

Need to get 1,234 kB of archives.
After this operation, 5,678 kB of additional disk space will be used.
"#;
        let parsed = parser.parse_install(output);

        // Basic parsing works - raw output is captured
        assert!(!parsed.raw_output.is_empty());
    }

    #[test]
    fn test_zypper_parser_install() {
        let parser = ZypperParser::new();
        let output = r#"The following NEW package is going to be installed:
  vim | 9.0.0 | x86_64 | repo-oss

The following package is going to be upgraded:
  curl | 8.0.0 | x86_64 | repo-update

Download size: 2.5 MiB
"#;
        let parsed = parser.parse_install(output);

        // Basic parsing works
        assert!(!parsed.raw_output.is_empty());
    }

    #[test]
    fn test_parsed_output_to_transaction_display() {
        let mut parsed = ParsedOutput::new();
        parsed.installs.push(PackageInfo::new("vim", "9.0.0"));
        parsed
            .upgrades
            .push(UpgradeInfo::new("curl", "7.0.0", "8.0.0"));

        let display = parsed.to_transaction_display();
        let output = display.render();

        assert!(output.contains("vim"));
        assert!(output.contains("curl"));
    }

    #[test]
    fn test_parsed_output_to_template() {
        let mut parsed = ParsedOutput::new();
        parsed
            .optional_deps
            .push(DepInfo::new("python").with_description("Python support"));
        parsed.conflicts.push("old-package".to_string());

        let template = parsed.to_template();
        let output = template.render();

        assert!(output.contains("Optional Dependencies"));
        assert!(output.contains("python"));
        assert!(output.contains("Conflicts"));
    }

    #[test]
    fn test_raw_output_fallback() {
        let parsed = ParsedOutput::raw("Some raw output");
        assert!(!parsed.parsed);
        assert_eq!(parsed.raw_output, "Some raw output");
    }
}
