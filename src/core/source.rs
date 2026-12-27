//! Package Source Tracking Module
//!
//! This module defines package source types for tracking where packages come from.
//! It supports slots for packages that can have multiple versions installed.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Canonical package source used by CLI selectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CanonicalSource {
    Native,
    Git,
    GitHub,
    GitLab,
    CrossDeb,
    CrossRpm,
    CrossZst,
    Tar,
    AppImage,
    Flatpak,
    Language,
}

/// A source-only selector or a package qualified by a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceSelector {
    SourceOnly(CanonicalSource),
    Package {
        source: CanonicalSource,
        name: String,
    },
}

/// Parse source names and their aliases. Native manager names also require
/// validation against the detected system before executing a command.
pub fn parse_source_selector(raw: &str) -> Option<SourceSelector> {
    let raw = raw.strip_prefix(':').unwrap_or(raw);
    let (prefix, name) = raw.split_once(':')?;
    let source = match prefix.to_ascii_lowercase().as_str() {
        "sys" | "system" | "native" | "apt" | "dnf" | "pac" | "pacman" | "zypper" | "apk" => {
            CanonicalSource::Native
        }
        "git" => CanonicalSource::Git,
        "github" => CanonicalSource::GitHub,
        "gitlab" => CanonicalSource::GitLab,
        "deb" => CanonicalSource::CrossDeb,
        "rpm" => CanonicalSource::CrossRpm,
        "zst" => CanonicalSource::CrossZst,
        "tar" | "tarball" => CanonicalSource::Tar,
        "app" | "appimage" => CanonicalSource::AppImage,
        "fpk" | "flatpak" => CanonicalSource::Flatpak,
        "lang" => CanonicalSource::Language,
        _ => return None,
    };
    if name.is_empty() {
        Some(SourceSelector::SourceOnly(source))
    } else {
        Some(SourceSelector::Package {
            source,
            name: name.to_string(),
        })
    }
}

/// Return the native manager requested by a selector, if it names one.
/// Generic native selectors do not constrain the detected manager.
pub fn selector_native_manager(raw: &str) -> Option<&'static str> {
    let (prefix, _) = raw
        .strip_prefix(':')
        .unwrap_or(raw)
        .split_once(':')
        .or_else(|| raw.strip_prefix(':').map(|prefix| (prefix, "")))?;
    match prefix.to_ascii_lowercase().as_str() {
        "apt" => Some("apt"),
        "dnf" => Some("dnf"),
        "pac" | "pacman" => Some("pacman"),
        "zypper" => Some("zypper"),
        "apk" => Some("apk"),
        _ => None,
    }
}

/// Return the canonical selector token for a source.
pub const fn canonical_source_token(source: CanonicalSource) -> &'static str {
    match source {
        CanonicalSource::Native => "sys",
        CanonicalSource::Git => "git",
        CanonicalSource::GitHub => "github",
        CanonicalSource::GitLab => "gitlab",
        CanonicalSource::CrossDeb => "deb",
        CanonicalSource::CrossRpm => "rpm",
        CanonicalSource::CrossZst => "zst",
        CanonicalSource::Tar => "tar",
        CanonicalSource::AppImage => "app",
        CanonicalSource::Flatpak => "fpk",
        CanonicalSource::Language => "lang",
    }
}

/// Package source enumeration
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackageSource {
    /// Native package manager (apt, dnf, pacman, zypper, apk)
    #[default]
    Native,
    /// Cross-installed DEB package
    CrossDeb,
    /// Cross-installed RPM package
    CrossRpm,
    /// Cross-installed Zst package (Arch Linux)
    CrossZst,
    /// Tarball package
    Tar,
    /// GitHub release
    GitHub,
    /// GitLab release
    GitLab,
    /// AppImage package
    AppImage,
    /// Flatpak package
    Flatpak,
    /// URL-based package (direct URL install, no updates)
    Url,
    /// Language provider managed by ii
    Language,
}

impl PackageSource {
    /// Check if this source type supports slots
    pub fn supports_slots(&self) -> bool {
        match self {
            // Native packages - system PM controls everything, no slots
            PackageSource::Native => false,
            // Flatpak - has its own branch system
            PackageSource::Flatpak => false,
            // All others we control, can use slots
            PackageSource::CrossDeb
            | PackageSource::CrossRpm
            | PackageSource::CrossZst
            | PackageSource::Tar
            | PackageSource::GitHub
            | PackageSource::GitLab
            | PackageSource::AppImage
            | PackageSource::Url => true,
            PackageSource::Language => false,
        }
    }

    /// Get the default slot name
    pub fn default_slot(&self) -> &'static str {
        "default"
    }

    /// Check if this is a native package
    pub fn is_native(&self) -> bool {
        matches!(self, PackageSource::Native)
    }

    /// Check if this is a cross-distro package (deb/rpm/zst)
    pub fn is_cross(&self) -> bool {
        matches!(
            self,
            PackageSource::CrossDeb | PackageSource::CrossRpm | PackageSource::CrossZst
        )
    }

    /// Check if this is a tarball package
    pub fn is_tar(&self) -> bool {
        matches!(self, PackageSource::Tar)
    }

    /// Get a human-readable name for the source
    pub fn display_name(&self) -> &'static str {
        match self {
            PackageSource::Native => "Native",
            PackageSource::CrossDeb => "Cross-DEB",
            PackageSource::CrossRpm => "Cross-RPM",
            PackageSource::CrossZst => "Cross-Zst",
            PackageSource::Tar => "Tarball",
            PackageSource::GitHub => "GitHub",
            PackageSource::GitLab => "GitLab",
            PackageSource::AppImage => "appimage",
            PackageSource::Flatpak => "Flatpak",
            PackageSource::Url => "url",
            PackageSource::Language => "language",
        }
    }
}

impl fmt::Display for PackageSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

impl std::str::FromStr for PackageSource {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            // Short CLI prefixes and current long forms written by install paths
            "sys" | "native" => Ok(PackageSource::Native),
            "deb" | "cross-deb" => Ok(PackageSource::CrossDeb),
            "rpm" | "cross-rpm" => Ok(PackageSource::CrossRpm),
            "zst" | "cross-zst" => Ok(PackageSource::CrossZst),
            "tar" => Ok(PackageSource::Tar),
            "git-github" => Ok(PackageSource::GitHub),
            "git-gitlab" => Ok(PackageSource::GitLab),
            "app" | "appimage" => Ok(PackageSource::AppImage),
            "fpk" | "flatpak" => Ok(PackageSource::Flatpak),
            "url" => Ok(PackageSource::Url),
            "language" | "lang" => Ok(PackageSource::Language),
            _ => Err(format!("Unknown package source: {}", s)),
        }
    }
}

/// Slot information for a package
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotInfo {
    /// Package name
    pub name: String,
    /// Slot name
    pub slot: String,
    /// Package source
    pub source: PackageSource,
    /// Binary path
    pub binary_path: Option<String>,
    /// Version
    pub version: Option<String>,
}

impl SlotInfo {
    /// Generate binary name from package name and slot
    pub fn generate_binary_name(package_name: &str, slot: &str) -> String {
        if slot == "default" {
            package_name.to_string()
        } else {
            format!("{}-{}", package_name, slot)
        }
    }
}

/// Validate slot name (alphanumeric, dash, underscore)
pub fn validate_slot_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Slot name cannot be empty".to_string());
    }

    if name.len() > 50 {
        return Err("Slot name too long (max 50 characters)".to_string());
    }

    // Check for valid characters (alphanumeric, dash, underscore, dot)
    let is_valid = name
        .chars()
        .all(|c| c.is_alphanumeric() || c == '-' || c == '_' || c == '.');

    if !is_valid {
        return Err(
            "Slot name can only contain alphanumeric characters, dashes, underscores, and dots"
                .to_string(),
        );
    }

    // Reserved names
    if name == "default" {
        return Err("'default' is a reserved slot name".to_string());
    }

    Ok(())
}

/// Parse package specification to extract prefix and package name
///
/// Returns (prefix, package_name) where prefix can be "tar", "deb", "rpm", "zst", "git", "url", or None.
pub fn parse_cross_package_prefix(spec: &str) -> (Option<&str>, &str) {
    if let Some(rest) = spec.strip_prefix("lang:") {
        (Some("lang"), rest)
    } else if let Some(rest) = spec.strip_prefix("tar:") {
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
) -> PackageSource {
    use crate::core::models::package::PackageType;

    if let Some(pkg_type) = prefix {
        match pkg_type {
            "tar" | "tarball" => PackageSource::Tar,
            "lang" => PackageSource::Language,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_selector_parser_normalizes_documented_tokens() {
        for (token, source) in [
            ("sys:", CanonicalSource::Native),
            ("git:", CanonicalSource::Git),
            ("github:", CanonicalSource::GitHub),
            ("gitlab:", CanonicalSource::GitLab),
            ("deb:", CanonicalSource::CrossDeb),
            ("rpm:", CanonicalSource::CrossRpm),
            ("zst:", CanonicalSource::CrossZst),
            ("tar:", CanonicalSource::Tar),
            ("app:", CanonicalSource::AppImage),
            ("fpk:", CanonicalSource::Flatpak),
            ("native:", CanonicalSource::Native),
            ("tarball:", CanonicalSource::Tar),
            ("appimage:", CanonicalSource::AppImage),
            ("flatpak:", CanonicalSource::Flatpak),
            ("apt:", CanonicalSource::Native),
            ("dnf:", CanonicalSource::Native),
            ("pac:", CanonicalSource::Native),
            ("pacman:", CanonicalSource::Native),
            ("zypper:", CanonicalSource::Native),
            ("apk:", CanonicalSource::Native),
        ] {
            assert_eq!(
                parse_source_selector(token),
                Some(SourceSelector::SourceOnly(source)),
                "{token}"
            );
        }
        assert_eq!(
            parse_source_selector("git:bat"),
            Some(SourceSelector::Package {
                source: CanonicalSource::Git,
                name: "bat".to_string()
            })
        );
        for rejected in ["fp:", "appi:", "nat:", "distro:", "unknown:"] {
            assert!(parse_source_selector(rejected).is_none(), "{rejected}");
        }
    }

    #[test]
    fn test_validate_slot_name() {
        assert!(validate_slot_name("nightly").is_ok());
        assert!(validate_slot_name("v1.0.0").is_ok());
        assert!(validate_slot_name("beta_2").is_ok());
        assert!(validate_slot_name("").is_err());
        assert!(validate_slot_name("default").is_err());
        assert!(validate_slot_name("test@invalid").is_err());
    }

    #[test]
    fn test_generate_binary_name() {
        assert_eq!(
            SlotInfo::generate_binary_name("firefox", "default"),
            "firefox"
        );
        assert_eq!(
            SlotInfo::generate_binary_name("firefox", "nightly"),
            "firefox-nightly"
        );
        assert_eq!(SlotInfo::generate_binary_name("go", "1.21"), "go-1.21");
    }

    #[test]
    fn test_from_str_accepts_canonical_prefixes() {
        // Short CLI prefixes
        assert_eq!("sys".parse::<PackageSource>(), Ok(PackageSource::Native));
        assert_eq!("deb".parse::<PackageSource>(), Ok(PackageSource::CrossDeb));
        assert_eq!("rpm".parse::<PackageSource>(), Ok(PackageSource::CrossRpm));
        assert_eq!("zst".parse::<PackageSource>(), Ok(PackageSource::CrossZst));
        assert_eq!("tar".parse::<PackageSource>(), Ok(PackageSource::Tar));
        assert_eq!("app".parse::<PackageSource>(), Ok(PackageSource::AppImage));
        assert_eq!("fpk".parse::<PackageSource>(), Ok(PackageSource::Flatpak));
        assert_eq!("url".parse::<PackageSource>(), Ok(PackageSource::Url));

        // Long forms currently written by install paths
        assert_eq!("native".parse::<PackageSource>(), Ok(PackageSource::Native));
        assert_eq!(
            "cross-deb".parse::<PackageSource>(),
            Ok(PackageSource::CrossDeb)
        );
        assert_eq!(
            "cross-rpm".parse::<PackageSource>(),
            Ok(PackageSource::CrossRpm)
        );
        assert_eq!(
            "cross-zst".parse::<PackageSource>(),
            Ok(PackageSource::CrossZst)
        );
        assert_eq!(
            "git-github".parse::<PackageSource>(),
            Ok(PackageSource::GitHub)
        );
        assert_eq!(
            "git-gitlab".parse::<PackageSource>(),
            Ok(PackageSource::GitLab)
        );
        assert_eq!(
            "appimage".parse::<PackageSource>(),
            Ok(PackageSource::AppImage)
        );
        assert_eq!(
            "flatpak".parse::<PackageSource>(),
            Ok(PackageSource::Flatpak)
        );
    }

    #[test]
    fn test_from_str_rejects_pure_legacy_aliases() {
        assert!("github".parse::<PackageSource>().is_err());
        assert!("gitlab".parse::<PackageSource>().is_err());
        assert!("crossdeb".parse::<PackageSource>().is_err());
        assert!("crossrpm".parse::<PackageSource>().is_err());
        assert!("crosszst".parse::<PackageSource>().is_err());
        assert!("tarball".parse::<PackageSource>().is_err());
    }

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
        assert_eq!(
            parse_cross_package_prefix("url:https://example.com/a.tar.gz"),
            (Some("url"), "https://example.com/a.tar.gz")
        );
        assert_eq!(parse_cross_package_prefix("zst:pkg"), (Some("zst"), "pkg"));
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

    #[test]
    fn detect_package_source_from_prefix_and_package_type() {
        use crate::core::models::package::PackageType;
        assert_eq!(
            detect_package_source(Some("tar"), &PackageType::Native),
            PackageSource::Tar
        );
        assert_eq!(
            detect_package_source(Some("deb"), &PackageType::Native),
            PackageSource::CrossDeb
        );
        assert_eq!(
            detect_package_source(Some("unknown"), &PackageType::Native),
            PackageSource::Native
        );
        assert_eq!(
            detect_package_source(None, &PackageType::Flatpak),
            PackageSource::Flatpak
        );
        assert_eq!(
            detect_package_source(None, &PackageType::Native),
            PackageSource::Native
        );
    }
}
