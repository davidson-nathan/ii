//! Package information structure
//!
//! This module defines the `PackageInfo` struct which is used to represent
//! package information across different backends (cross-distro, tarball, etc.).

use serde::{Deserialize, Serialize};

/// Package information structure
///
/// This is a shared structure used by multiple backends to represent
/// package information retrieved from repositories.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageInfo {
    /// Package name
    pub name: String,
    /// Package version
    pub version: String,
    /// Filename for download
    pub filename: String,
    /// SHA256 checksum (optional)
    pub sha256: Option<String>,
    /// Fingerprint of the key that verified the repository metadata.
    #[serde(default)]
    pub verified_key_fingerprint: Option<String>,
    /// Download URL
    pub url: String,
    /// Repository name this package came from
    pub repo_name: String,
    /// Package dependencies
    pub dependencies: Vec<String>,
    /// Installation directory (populated after installation)
    pub install_dir: Option<String>,
    /// Launcher path (populated after installation)
    pub launcher_path: Option<String>,
    /// Desktop entry path (populated after installation)
    pub desktop_entry_path: Option<String>,
}
