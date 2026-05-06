//! Workflow orchestration for all CLI operations
//!
//! This module provides high-level workflow orchestration for package operations,
//! delegating to package-specific modules for actual implementation.

pub mod install;
pub mod redo;
pub mod refresh;
pub mod remove;
pub mod search;
pub mod undo;
pub mod update;

// Re-export all public workflow functions
pub use install::{install, InstallOptions};
pub use redo::redo;
pub use refresh::{refresh, RefreshOutput, RefreshRepositoryStatus, RefreshSummary};
pub use remove::{purge, remove, RemoveOutput, RemovePackageEntry, RemoveSummary};
pub use search::{SearchOutput, SearchResultEntry};
pub use undo::undo;
pub use update::{update, UpdateOutput, UpdatePackage, UpdateSummary};

/// Parse package specification to extract prefix and package name
///
/// Returns (prefix, package_name) where prefix can be "tar", "deb", "rpm", "zst", "git", "url", or None.
pub fn parse_cross_package_prefix(spec: &str) -> (Option<&str>, &str) {
    if let Some(rest) = spec.strip_prefix("tar:") {
        (Some("tar"), rest)
    } else if let Some(rest) = spec.strip_prefix("deb:") {
        (Some("deb"), rest)
    } else if let Some(rest) = spec.strip_prefix("rpm:") {
        (Some("rpm"), rest)
    } else if let Some(rest) = spec.strip_prefix("zst:") {
        (Some("zst"), rest)
    } else if let Some(rest) = spec.strip_prefix("git:") {
        (Some("git"), rest)
    } else if let Some(rest) = spec.strip_prefix("url:") {
        (Some("url"), rest)
    } else if let Some(rest) = spec.strip_prefix("tarball:") {
        (Some("tar"), rest)
    } else {
        (None, spec)
    }
}

/// Determine the package source based on package type and prefix
pub fn detect_package_source(
    prefix: Option<&str>,
    package_type: &crate::core::models::package::PackageType,
) -> crate::core::source::PackageSource {
    use crate::core::models::package::PackageType;
    use crate::core::source::PackageSource;

    if let Some(pkg_type) = prefix {
        match pkg_type {
            "tar" | "tarball" => PackageSource::Tar,
            "deb" => PackageSource::CrossDeb,
            "rpm" => PackageSource::CrossRpm,
            "zst" => PackageSource::CrossZst,
            "git" => PackageSource::GitHub,
            "url" => PackageSource::Url,
            _ => PackageSource::Native,
        }
    } else {
        match package_type {
            PackageType::Native => PackageSource::Native,
            PackageType::Flatpak => PackageSource::Flatpak,
            PackageType::AppImage => PackageSource::AppImage,
            PackageType::CrossDistro => PackageSource::CrossDeb,
            PackageType::Build => PackageSource::CrossDeb,
            PackageType::Tarball => PackageSource::Tar,
            PackageType::DebFile => PackageSource::CrossDeb,
            PackageType::RpmFile => PackageSource::CrossRpm,
        }
    }
}

/// Safely check if the current process is running as root
pub fn is_running_as_root() -> bool {
    crate::security::Security::is_root()
}

#[cfg(test)]
mod tests {
    use super::parse_cross_package_prefix;

    #[test]
    fn parse_cross_package_prefix_detects_all_supported_prefixes() {
        assert_eq!(
            parse_cross_package_prefix("tar:vscode"),
            (Some("tar"), "vscode")
        );
        assert_eq!(
            parse_cross_package_prefix("deb:curl"),
            (Some("deb"), "curl")
        );
        assert_eq!(
            parse_cross_package_prefix("rpm:nginx"),
            (Some("rpm"), "nginx")
        );
        assert_eq!(
            parse_cross_package_prefix("git:https://github.com/sharkdp/bat"),
            (Some("git"), "https://github.com/sharkdp/bat")
        );
        assert_eq!(
            parse_cross_package_prefix("tarball:zed"),
            (Some("tar"), "zed")
        );
    }

    #[test]
    fn parse_cross_package_prefix_leaves_plain_package_names_unchanged() {
        assert_eq!(parse_cross_package_prefix("vim"), (None, "vim"));
    }

    #[test]
    fn parse_cross_package_prefix_tarball_alias() {
        assert_eq!(
            parse_cross_package_prefix("tarball:vscode"),
            (Some("tar"), "vscode")
        );
    }

    #[test]
    fn parse_cross_package_prefix_empty_package_name() {
        assert_eq!(parse_cross_package_prefix("deb:"), (Some("deb"), ""));
    }

    #[test]
    fn parse_cross_package_prefix_special_chars_in_name() {
        assert_eq!(
            parse_cross_package_prefix("deb:package-name"),
            (Some("deb"), "package-name")
        );
        assert_eq!(
            parse_cross_package_prefix("rpm:package_name"),
            (Some("rpm"), "package_name")
        );
    }
}
