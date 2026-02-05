//! Repository management module
//!
//! This module provides functionality for managing package repositories
//! including DEB, RPM, and tarball repositories.

pub mod deb;
pub mod deb_installer;
pub mod manager;
pub mod rpm;
pub mod rpm_installer;
pub mod rpm_repo_parser;
pub mod tarball;

pub use deb::{has_deb_signature, try_find_deb_key, DebParser};
pub use deb_installer::install_deb_file;
pub use manager::{PackageInfo, RepoManager};
pub use rpm::{has_repomd_signature, try_find_rpm_key, RpmParser};
pub use rpm_installer::install_rpm_file;
pub use rpm_repo_parser::{parse_repo_file, RepoFileEntry};
pub use tarball::{TarballHandler, VersionStrategy};

use crate::error::Result;

/// Synchronous wrapper for try_find_deb_key
pub fn try_find_deb_key_sync(base_url: &str, dist: &str) -> Option<String> {
    tokio::runtime::Handle::try_current()
        .ok()
        .and_then(|handle| handle.block_on(try_find_deb_key(base_url, dist)))
}

/// Synchronous wrapper for has_deb_signature
pub fn has_deb_signature_sync(base_url: &str, dist: &str) -> bool {
    tokio::runtime::Handle::try_current()
        .ok()
        .map(|handle| handle.block_on(has_deb_signature(base_url, dist)))
        .unwrap_or(false)
}

/// Synchronous wrapper for try_find_rpm_key
pub fn try_find_rpm_key_sync(base_url: &str) -> Option<String> {
    tokio::runtime::Handle::try_current()
        .ok()
        .and_then(|handle| handle.block_on(try_find_rpm_key(base_url)))
}

/// Synchronous wrapper for has_repomd_signature
pub fn has_repomd_signature_sync(base_url: &str) -> bool {
    match tokio::runtime::Handle::try_current() {
        Ok(handle) => {
            tracing::debug!("has_repomd_signature_sync: Found tokio runtime handle, executing async function");
            handle.block_on(has_repomd_signature(base_url))
        }
        Err(_) => {
            tracing::warn!("has_repomd_signature_sync: No tokio runtime handle available, returning false");
            false
        }
    }
}

/// Synchronous wrapper for extract_repo_info_from_url
pub fn extract_repo_info_from_url_sync(url: &str) -> Result<(String, Option<String>)> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| crate::error::IiError::Unknown("No tokio runtime available".to_string()))?
        .block_on(rpm_repo_parser::extract_repo_info_from_url(url))
}

/// Reason why a package was skipped during parsing
#[derive(Debug, Clone, PartialEq)]
pub enum SkipReason {
    /// Filename contains path traversal patterns (.. or leading /)
    PathTraversal,
    /// Package name is invalid or contains suspicious characters
    InvalidName,
    /// Other security-related skip reason
    SecurityConcern(String),
}

impl std::fmt::Display for SkipReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SkipReason::PathTraversal => write!(f, "path traversal"),
            SkipReason::InvalidName => write!(f, "invalid name"),
            SkipReason::SecurityConcern(reason) => write!(f, "security concern: {}", reason),
        }
    }
}

/// Information about a package that was skipped during repository parsing
#[derive(Debug, Clone)]
pub struct SkippedPackage {
    /// Name of the skipped package
    pub name: String,
    /// Reason why the package was skipped
    pub reason: SkipReason,
    /// Optional additional details about the skip
    pub details: Option<String>,
}

impl SkippedPackage {
    /// Create a new skipped package entry
    pub fn new(name: String, reason: SkipReason) -> Self {
        Self {
            name,
            reason,
            details: None,
        }
    }

    /// Create a new skipped package entry with details
    pub fn with_details(name: String, reason: SkipReason, details: String) -> Self {
        Self {
            name,
            reason,
            details: Some(details),
        }
    }
}
