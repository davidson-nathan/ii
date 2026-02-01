//! Repository management module
//!
//! This module provides functionality for managing package repositories
//! including DEB, RPM, and tarball repositories.

pub mod deb;
pub mod manager;
pub mod rpm;
pub mod tarball;

pub use deb::DebParser;
pub use manager::{PackageInfo, RepoManager};
pub use rpm::RpmParser;
pub use tarball::{TarballHandler, VersionStrategy};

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
