//! Data models for the normalized package schema
//!
//! This module defines all the Rust structs for the normalized schema.
//! These models replace the fragmented approach where package
//! data was spread across multiple tables (installed_packages, git_packages, etc.).

use chrono::{DateTime, Utc};
use std::str::FromStr;

/// Package status enumeration
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageStatus {
    /// Package is currently installed
    Installed,
    /// Package was removed but data may still exist for rollback
    Removed,
    /// Package is installed but broken (missing files, etc.)
    Broken,
}

impl std::fmt::Display for PackageStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PackageStatus::Installed => write!(f, "installed"),
            PackageStatus::Removed => write!(f, "removed"),
            PackageStatus::Broken => write!(f, "broken"),
        }
    }
}

impl PackageStatus {
    /// Convert to database string representation
    pub fn as_str(&self) -> &'static str {
        match self {
            PackageStatus::Installed => "installed",
            PackageStatus::Removed => "removed",
            PackageStatus::Broken => "broken",
        }
    }
}

impl FromStr for PackageStatus {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "installed" => Ok(PackageStatus::Installed),
            "removed" => Ok(PackageStatus::Removed),
            "broken" => Ok(PackageStatus::Broken),
            _ => Err(format!("Unknown package status: {}", s)),
        }
    }
}

/// Source type enumeration - how the package was obtained
///
/// # Normalization Strategy
///
/// To disambiguate between git repositories and release downloads:
/// - "github" (user input, CLI) → "git-github" (database storage)
/// - "gitlab" (user input, CLI) → "git-gitlab" (database storage)
///
/// This normalization happens via:
/// 1. Database migration 002 (source_type normalization)
/// 2. `normalize_source_values()` in history.rs
/// 3. `FromStr` accepts both forms for backward compatibility
///
/// # Database Schema
///
/// The `source_type` column stores the normalized form ("git-github").
/// Query data using the normalized form, or use `SourceType::as_str()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceType {
    /// Installed via native package manager (apt, pacman, etc.)
    Native,
    /// Cloned from a git repository
    Git,
    /// Downloaded from GitHub release
    Github,
    /// Downloaded from GitLab release
    Gitlab,
    /// Extracted from a tar archive
    Tar,
    /// Downloaded from a direct URL
    Url,
    /// Local file (deb, rpm, AppImage, etc.)
    Local,
    /// Manually installed (not tracked by any package manager)
    Manual,
}

impl std::fmt::Display for SourceType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SourceType::Native => write!(f, "native"),
            SourceType::Git => write!(f, "git"),
            SourceType::Github => write!(f, "git-github"),
            SourceType::Gitlab => write!(f, "git-gitlab"),
            SourceType::Tar => write!(f, "tar"),
            SourceType::Url => write!(f, "url"),
            SourceType::Local => write!(f, "local"),
            SourceType::Manual => write!(f, "manual"),
        }
    }
}

impl SourceType {
    /// Convert to database string representation
    pub fn as_str(&self) -> &'static str {
        match self {
            SourceType::Native => "native",
            SourceType::Git => "git",
            SourceType::Github => "git-github",
            SourceType::Gitlab => "git-gitlab",
            SourceType::Tar => "tar",
            SourceType::Url => "url",
            SourceType::Local => "local",
            SourceType::Manual => "manual",
        }
    }
}

impl FromStr for SourceType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "native" => Ok(SourceType::Native),
            "git" => Ok(SourceType::Git),
            // Accept both "github" and "git-github" for backward compatibility
            // Database normalizes to "git-github" via migration 002
            "github" | "git-github" => Ok(SourceType::Github),
            // Accept both "gitlab" and "git-gitlab" for backward compatibility
            "gitlab" | "git-gitlab" => Ok(SourceType::Gitlab),
            "tar" => Ok(SourceType::Tar),
            "url" => Ok(SourceType::Url),
            "local" => Ok(SourceType::Local),
            "manual" => Ok(SourceType::Manual),
            _ => Err(format!("Unknown source type: {}", s)),
        }
    }
}

/// Installation mode - where the package is installed
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallMode {
    /// System-wide installation (requires sudo)
    Native,
    /// Cloned/pulled from git repository
    Git,
    /// Extracted from archive file
    Archive,
    /// Downloaded from URL
    Url,
    /// Local file installation
    Local,
    /// Manual installation
    Manual,
}

impl std::fmt::Display for InstallMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InstallMode::Native => write!(f, "native"),
            InstallMode::Git => write!(f, "git"),
            InstallMode::Archive => write!(f, "archive"),
            InstallMode::Url => write!(f, "url"),
            InstallMode::Local => write!(f, "local"),
            InstallMode::Manual => write!(f, "manual"),
        }
    }
}

impl InstallMode {
    /// Convert to database string
    pub fn as_str(&self) -> &'static str {
        match self {
            InstallMode::Native => "native",
            InstallMode::Git => "git",
            InstallMode::Archive => "archive",
            InstallMode::Url => "url",
            InstallMode::Local => "local",
            InstallMode::Manual => "manual",
        }
    }
}

impl FromStr for InstallMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "native" => Ok(InstallMode::Native),
            "git" => Ok(InstallMode::Git),
            "archive" => Ok(InstallMode::Archive),
            "url" => Ok(InstallMode::Url),
            "local" => Ok(InstallMode::Local),
            "manual" => Ok(InstallMode::Manual),
            _ => Err(format!("Unknown install mode: {}", s)),
        }
    }
}

/// File type enumeration for package_files
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileType {
    /// Executable binary
    Binary,
    /// Shared library
    Library,
    /// Desktop entry file
    DesktopEntry,
    /// Configuration file
    Config,
    /// Data file
    Data,
    /// Cache file
    Cache,
    /// Manually tracked file
    Manual,
    /// Other/unknown file type
    Other,
}

impl std::fmt::Display for FileType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FileType::Binary => write!(f, "binary"),
            FileType::Library => write!(f, "library"),
            FileType::DesktopEntry => write!(f, "desktop-entry"),
            FileType::Config => write!(f, "config"),
            FileType::Data => write!(f, "data"),
            FileType::Cache => write!(f, "cache"),
            FileType::Manual => write!(f, "manual"),
            FileType::Other => write!(f, "other"),
        }
    }
}

impl FileType {
    pub fn as_str(&self) -> &'static str {
        match self {
            FileType::Binary => "binary",
            FileType::Library => "library",
            FileType::DesktopEntry => "desktop-entry",
            FileType::Config => "config",
            FileType::Data => "data",
            FileType::Cache => "cache",
            FileType::Manual => "manual",
            FileType::Other => "other",
        }
    }
}

impl FromStr for FileType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "binary" => Ok(FileType::Binary),
            "library" => Ok(FileType::Library),
            "desktop-entry" => Ok(FileType::DesktopEntry),
            "config" => Ok(FileType::Config),
            "data" => Ok(FileType::Data),
            "cache" => Ok(FileType::Cache),
            "manual" => Ok(FileType::Manual),
            "other" => Ok(FileType::Other),
            _ => Err(format!("Unknown file type: {}", s)),
        }
    }
}

/// The canonical Package struct - single source of truth for all packages
#[derive(Debug, Clone)]
pub struct Package {
    /// Database primary key
    pub id: i64,
    /// Package name (e.g., "vim", "opencode")
    pub name: String,
    /// Installed version
    pub version: String,
    /// How the package was obtained
    pub source_type: SourceType,
    /// Source identifier (e.g., repository name for native, "github" for GitHub, URL for tar)
    pub source_name: String,
    /// Foreign key to repositories table (None for git/github/gitlab/tar/url/manual)
    pub repository_id: Option<i64>,
    /// Installation location type
    pub install_mode: InstallMode,
    /// Slot for multiple versions (default "default")
    pub slot: String,
    /// Where the package is installed
    pub install_path: String,
    /// Path to launcher binary (if any)
    pub launcher_path: Option<String>,
    /// When the package was installed
    pub installed_at: DateTime<Utc>,
    /// Last update time
    pub updated_at: DateTime<Utc>,
    /// Last time update check was performed
    pub last_checked_at: Option<DateTime<Utc>>,
    /// Latest available version (if checked)
    pub latest_available: Option<String>,
    /// Whether this is the default slot for the package name
    pub is_default: bool,
    /// Whether this is the package manager itself
    pub is_self: bool,
    /// Current package status
    pub status: PackageStatus,
}

impl Package {
    /// Create a new Package with default values
    pub fn new(
        name: String,
        version: String,
        source_type: SourceType,
        source_name: String,
        install_path: String,
    ) -> Self {
        let now = Utc::now();
        Self {
            id: 0, // Will be set by database
            name,
            version,
            source_type,
            source_name,
            repository_id: None,
            install_mode: InstallMode::Manual,
            slot: "default".to_string(),
            install_path,
            launcher_path: None,
            installed_at: now,
            updated_at: now,
            last_checked_at: None,
            latest_available: None,
            is_default: false,
            is_self: false,
            status: PackageStatus::Installed,
        }
    }

    /// Get the package identity tuple
    pub fn identity(&self) -> (&str, &str, &str, &str) {
        (
            &self.name,
            self.source_type.as_str(),
            &self.source_name,
            &self.slot,
        )
    }
}

/// Git-specific package details
#[derive(Debug, Clone)]
pub struct GitPackageDetails {
    /// Foreign key to packages table
    pub package_id: i64,
    /// Clone URL of the git repository
    pub repository_url: String,
    /// Repository owner (owner/organization)
    pub repository_owner: Option<String>,
    /// Repository name
    pub repository_name: Option<String>,
    /// Branch being tracked (if specific branch)
    pub branch: Option<String>,
    /// Tag being used (if specific tag)
    pub tag: Option<String>,
    /// Commit hash at install time
    pub commit_hash: Option<String>,
    /// Downloaded asset filename (if using releases)
    pub asset_name: Option<String>,
    /// Asset format (e.g., "tar.gz", "zip")
    pub asset_format: Option<String>,
    /// Downloaded file checksum
    pub checksum: Option<String>,
    /// Checksum algorithm
    pub checksum_type: Option<String>,
}

impl GitPackageDetails {
    /// Create new git package details
    pub fn new(package_id: i64, repository_url: String) -> Self {
        Self {
            package_id,
            repository_url,
            repository_owner: None,
            repository_name: None,
            branch: None,
            tag: None,
            commit_hash: None,
            asset_name: None,
            asset_format: None,
            checksum: None,
            checksum_type: Some("sha256".to_string()),
        }
    }
}

/// Tar/archive-specific package details
#[derive(Debug, Clone)]
pub struct TarPackageDetails {
    /// Foreign key to packages table
    pub package_id: i64,
    /// URL or path to the archive
    pub source_url: String,
    /// Path within archive to extract from
    pub archive_path: Option<String>,
    /// Archive format (tar.gz, tar.xz, etc.)
    pub archive_format: Option<String>,
    /// Checksum of the archive
    pub checksum: String,
    /// Checksum algorithm
    pub checksum_type: String,
    /// Subdirectory to use as root after extraction
    pub extracted_root: Option<String>,
}

impl TarPackageDetails {
    /// Create new tar package details
    pub fn new(package_id: i64, source_url: String, checksum: String) -> Self {
        Self {
            package_id,
            source_url,
            archive_path: None,
            archive_format: None,
            checksum,
            checksum_type: "sha256".to_string(),
            extracted_root: None,
        }
    }
}

/// URL download-specific package details
#[derive(Debug, Clone)]
pub struct UrlPackageDetails {
    /// Foreign key to packages table
    pub package_id: i64,
    /// Original URL requested
    pub original_url: String,
    /// Final URL after redirects (if different)
    pub final_url: Option<String>,
    /// Path to cached/downloaded file
    pub cached_file_path: Option<String>,
    /// Content-Type header from download
    pub content_type: Option<String>,
    /// File checksum
    pub checksum: Option<String>,
    /// Checksum algorithm
    pub checksum_type: Option<String>,
    /// ETag header from download
    pub download_etag: Option<String>,
    /// Last-Modified header from download
    pub download_last_modified: Option<String>,
}

impl UrlPackageDetails {
    /// Create new URL package details
    pub fn new(package_id: i64, original_url: String) -> Self {
        Self {
            package_id,
            original_url,
            final_url: None,
            cached_file_path: None,
            content_type: None,
            checksum: None,
            checksum_type: Some("sha256".to_string()),
            download_etag: None,
            download_last_modified: None,
        }
    }
}

/// Package binary or symlink
#[derive(Debug, Clone)]
pub struct PackageBinary {
    /// Database primary key
    pub id: i64,
    /// Foreign key to packages table
    pub package_id: i64,
    /// Binary filename
    pub binary_name: String,
    /// Actual path where binary is installed
    pub target_path: String,
    /// Symlink path (if different from target)
    pub symlink_path: String,
    /// Whether this is the primary binary for the package
    pub is_primary: bool,
}

impl PackageBinary {
    /// Create a new package binary
    pub fn new(
        package_id: i64,
        binary_name: String,
        target_path: String,
        symlink_path: String,
    ) -> Self {
        Self {
            id: 0,
            package_id,
            binary_name,
            target_path,
            symlink_path,
            is_primary: false,
        }
    }
}

/// Package desktop entry
#[derive(Debug, Clone)]
pub struct PackageDesktopEntry {
    /// Database primary key
    pub id: i64,
    /// Foreign key to packages table
    pub package_id: i64,
    /// Desktop entry name
    pub name: String,
    /// Path to .desktop file
    pub desktop_entry_path: String,
}

impl PackageDesktopEntry {
    /// Create a new desktop entry
    pub fn new(package_id: i64, name: String, desktop_entry_path: String) -> Self {
        Self {
            id: 0,
            package_id,
            name,
            desktop_entry_path,
        }
    }
}

/// File ownership record
#[derive(Debug, Clone)]
pub struct PackageFile {
    /// Database primary key
    pub id: i64,
    /// Foreign key to packages table
    pub package_id: i64,
    /// Absolute path to the file
    pub file_path: String,
    /// Type of file
    pub file_type: FileType,
    /// File checksum (if tracked)
    pub checksum: Option<String>,
    /// Checksum algorithm
    pub checksum_type: Option<String>,
    /// File permissions (e.g., "755")
    pub permissions: Option<String>,
    /// File size in bytes
    pub size: Option<i64>,
    /// When the file was created
    pub created_at: DateTime<Utc>,
}

impl PackageFile {
    /// Create a new package file
    pub fn new(package_id: i64, file_path: String, file_type: FileType) -> Self {
        Self {
            id: 0,
            package_id,
            file_path,
            file_type,
            checksum: None,
            checksum_type: Some("sha256".to_string()),
            permissions: None,
            size: None,
            created_at: Utc::now(),
        }
    }
}

/// Combined package info with all details (for queries that need joined data)
#[derive(Debug, Clone)]
pub struct PackageWithDetails {
    /// Core package data
    pub package: Package,
    /// Git-specific details (if any)
    pub git_details: Option<GitPackageDetails>,
    /// Tar-specific details (if any)
    pub tar_details: Option<TarPackageDetails>,
    /// URL-specific details (if any)
    pub url_details: Option<UrlPackageDetails>,
    /// Associated binaries
    pub binaries: Vec<PackageBinary>,
    /// Associated desktop entries
    pub desktop_entries: Vec<PackageDesktopEntry>,
    /// Associated files
    pub files: Vec<PackageFile>,
}

/// Repository information (new schema - without metadata field)
#[derive(Debug, Clone)]
pub struct Repository {
    pub id: i64,
    pub name: String,
    pub url: String,
    pub repo_type: String,
    pub enabled: bool,
    pub priority: i32,
    pub gpg_key_id: Option<i64>,
    pub added_at: DateTime<Utc>,
    pub last_refreshed_at: Option<DateTime<Utc>>,
    pub last_refresh_status: Option<String>,
    pub config_path: Option<String>,
    pub last_synced_at: Option<DateTime<Utc>>,
    pub sync_status: String,
}

/// GPG key information
#[derive(Debug, Clone)]
pub struct Key {
    pub id: i64,
    pub fingerprint: String,
    pub key_id: String,
    pub name: String,
    pub email: Option<String>,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub key_data: String,
    pub trust_level: i32,
    pub imported_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

/// Repository-GPG key association
#[derive(Debug, Clone)]
pub struct RepositoryKey {
    pub repository_id: i64,
    pub key_id: i64,
    pub priority: i32,
    pub added_at: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_source_type_conversion() {
        assert_eq!(SourceType::from_str("native").unwrap(), SourceType::Native);
        assert_eq!(SourceType::from_str("github").unwrap(), SourceType::Github);
        assert_eq!(
            SourceType::from_str("git-github").unwrap(),
            SourceType::Github
        );
        assert_eq!(SourceType::from_str("tar").unwrap(), SourceType::Tar);
        assert_eq!(SourceType::Native.as_str(), "native");
        // Database normalizes github to "git-github" for consistency
        assert_eq!(SourceType::Github.as_str(), "git-github");
    }

    #[test]
    fn test_package_status_conversion() {
        assert_eq!(
            PackageStatus::from_str("installed").unwrap(),
            PackageStatus::Installed
        );
        assert_eq!(
            PackageStatus::from_str("removed").unwrap(),
            PackageStatus::Removed
        );
        assert_eq!(PackageStatus::Installed.as_str(), "installed");
    }

    #[test]
    fn test_install_mode_conversion() {
        assert_eq!(
            InstallMode::from_str("native").unwrap(),
            InstallMode::Native
        );
        assert_eq!(InstallMode::from_str("git").unwrap(), InstallMode::Git);
        assert_eq!(InstallMode::Archive.as_str(), "archive");
    }

    #[test]
    fn test_file_type_conversion() {
        assert_eq!(FileType::from_str("binary").unwrap(), FileType::Binary);
        assert_eq!(FileType::DesktopEntry.as_str(), "desktop-entry");
    }

    #[test]
    fn test_git_package_details() {
        let details = GitPackageDetails::new(1, "https://github.com/sharkdp/bat".to_string());
        assert_eq!(details.package_id, 1);
        assert_eq!(details.repository_url, "https://github.com/sharkdp/bat");
    }
}
