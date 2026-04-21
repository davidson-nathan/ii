//! Native package repository management.
//!
//! This module provides repository management functionality for native packages,
//! with distribution-specific implementations that respect each distro's philosophy.
//!
//! ## Management Strategies
//!
//! | Distro | Strategy | Details |
//! |--------|----------|---------|
//! | Arch/Manjaro | Read-only | Official repos only, no add/remove |
//! | Debian/Ubuntu | Apt Wrapper | Uses add-apt-repository |
//! | Fedora/RHEL | DNF Wrapper | Uses dnf config-manager |
//! | openSUSE | Zypper Wrapper | Uses zypper |
//!
//! Cross-distro repos are fully managed by ii through `app/cross/repos.rs`.

use crate::backends::native::detect::{Distro, RepoManagement};
use crate::core::errors::{IiError, Result};

use std::process::Command;

// ============================================================================
// Legacy NativeRepoManager (backward compatible)
// ============================================================================

/// Repository manager for native packages.
///
/// This struct provides a unified interface for managing repositories
/// across different Linux distributions.
pub struct NativeRepoManager {
    distro: Distro,
}

impl NativeRepoManager {
    /// Create a new repository manager for the current distribution.
    pub fn new() -> Result<Self> {
        Ok(Self {
            distro: Distro::detect()?,
        })
    }

    /// Create a new repository manager for a specific distribution.
    pub fn for_distro(distro: Distro) -> Self {
        Self { distro }
    }

    /// Check if the distribution supports repository management.
    pub fn supports_repo_management(&self) -> bool {
        !matches!(
            self.distro.repo_management(),
            RepoManagement::ArchOfficialOnly | RepoManagement::CrossDistroManaged
        )
    }

    /// Get the repo management strategy for the current distribution.
    pub fn repo_management(&self) -> RepoManagement {
        self.distro.repo_management()
    }

    /// Get the repository command for the current distribution.
    pub fn repo_command(&self) -> Option<&'static str> {
        match self.distro.repo_management() {
            RepoManagement::AptWrapper => Some("add-apt-repository"),
            RepoManagement::DnfWrapper => Some("dnf"),
            RepoManagement::ZypperWrapper => Some("zypper"),
            _ => None,
        }
    }

    /// Check if the distribution requires sudo for repository operations.
    pub fn requires_sudo(&self) -> bool {
        true
    }

    /// Get the package manager name for the current distribution.
    pub fn package_manager_name(&self) -> &'static str {
        match self.distro {
            Distro::Arch | Distro::Manjaro | Distro::EndeavourOS => "pacman",
            Distro::Debian | Distro::Ubuntu | Distro::LinuxMint | Distro::Pop => "apt",
            Distro::Fedora | Distro::RHEL | Distro::CentOS | Distro::Rocky | Distro::Alma => {
                "dnf"
            }
            Distro::OpenSUSE | Distro::SUSE | Distro::SLED | Distro::SLES => "zypper",
            _ => "unknown",
        }
    }

    /// Check if the distribution is Arch-based.
    pub fn is_arch_based(&self) -> bool {
        matches!(
            self.distro,
            Distro::Arch | Distro::Manjaro | Distro::EndeavourOS
        )
    }

    /// Check if the distribution is Debian-based.
    pub fn is_debian_based(&self) -> bool {
        matches!(
            self.distro,
            Distro::Debian | Distro::Ubuntu | Distro::LinuxMint | Distro::Pop
        )
    }

    /// Check if the distribution is Fedora/RHEL-based.
    pub fn is_fedora_based(&self) -> bool {
        matches!(
            self.distro,
            Distro::Fedora | Distro::RHEL | Distro::CentOS | Distro::Rocky | Distro::Alma
        )
    }

    /// Add a native repository.
    pub fn add_repo(&self, spec: &str, extra_options: &[String]) -> Result<()> {
        add_native_repo(&self.distro, spec, extra_options)
    }

    /// Remove a native repository.
    pub fn remove_repo(&self, name: &str) -> Result<()> {
        remove_native_repo(&self.distro, name)
    }

    /// List native repositories.
    pub fn list_repos(&self) -> Result<Vec<NativeRepoInfo>> {
        list_native_repos(&self.distro)
    }
}

impl Default for NativeRepoManager {
    fn default() -> Self {
        Self::new()
            .expect("Failed to detect distribution for NativeRepoManager")
    }
}

// ============================================================================
// Public API
// ============================================================================

/// Repository info for native repos
#[derive(Debug, Clone)]
pub struct NativeRepoInfo {
    pub name: String,
    pub url: Option<String>,
    pub enabled: bool,
    pub repo_type: String,
}

/// Add a native repository using the appropriate distro-specific method.
///
/// # Arguments
/// * `distro` - The detected distribution
/// * `spec` - Repository specification (URL, PPA name, etc.)
/// * `extra_options` - Additional options for the repo command
pub fn add_native_repo(distro: &Distro, spec: &str, extra_options: &[String]) -> Result<()> {
    match distro.repo_management() {
        RepoManagement::ArchOfficialOnly => {
            Err(IiError::UnsupportedOperation(
                "Arch Linux only supports official repos managed through /etc/pacman.conf.\n\
                 Custom repos are not allowed. Use AUR for user packages.\n\
                 For cross-distro repos, use: ii repo add <type> <name> <url>".to_string(),
            ))
        }
        RepoManagement::AptWrapper => debian::add_repo(spec, extra_options),
        RepoManagement::DnfWrapper => fedora::add_repo(spec),
        RepoManagement::ZypperWrapper => suse::add_repo(spec),
        RepoManagement::CrossDistroManaged => {
            Err(IiError::UnsupportedOperation(
                "Native repo management is not supported for this distribution.\n\
                 Use cross-distro repos instead: ii repo add <type> <name> <url>".to_string(),
            ))
        }
    }
}

/// Remove a native repository using the appropriate distro-specific method.
///
/// # Arguments
/// * `distro` - The detected distribution
/// * `name` - Repository name
pub fn remove_native_repo(distro: &Distro, name: &str) -> Result<()> {
    match distro.repo_management() {
        RepoManagement::ArchOfficialOnly => {
            Err(IiError::UnsupportedOperation(
                "Arch Linux official repos cannot be removed.\n\
                 Edit /etc/pacman.conf to disable repos.".to_string(),
            ))
        }
        RepoManagement::AptWrapper => debian::remove_repo(name),
        RepoManagement::DnfWrapper => fedora::remove_repo(name),
        RepoManagement::ZypperWrapper => suse::remove_repo(name),
        RepoManagement::CrossDistroManaged => {
            Err(IiError::UnsupportedOperation(
                "Native repo management is not supported for this distribution.".to_string(),
            ))
        }
    }
}

/// List native repositories for the current distribution.
///
/// # Arguments
/// * `distro` - The detected distribution
pub fn list_native_repos(distro: &Distro) -> Result<Vec<NativeRepoInfo>> {
    match distro.repo_management() {
        RepoManagement::ArchOfficialOnly => arch::list_repos(),
        RepoManagement::AptWrapper => debian::list_repos(),
        RepoManagement::DnfWrapper => fedora::list_repos(),
        RepoManagement::ZypperWrapper => suse::list_repos(),
        RepoManagement::CrossDistroManaged => Ok(Vec::new()),
    }
}

/// Get a description of the repo management strategy for a distro.
pub fn repo_management_description(distro: &Distro) -> &'static str {
    match distro.repo_management() {
        RepoManagement::ArchOfficialOnly => "Arch Official (read-only)",
        RepoManagement::AptWrapper => "APT Wrapper (add-apt-repository)",
        RepoManagement::DnfWrapper => "DNF Wrapper (dnf config-manager)",
        RepoManagement::ZypperWrapper => "Zypper Wrapper",
        RepoManagement::CrossDistroManaged => "Cross-Distro (managed by ii)",
    }
}

// ============================================================================
// Arch Linux: Official repos only, read-only
// ============================================================================

mod arch {
    use super::*;

    /// List official repos from /etc/pacman.conf
    pub fn list_repos() -> Result<Vec<NativeRepoInfo>> {
        let pacman_conf = std::fs::read_to_string("/etc/pacman.conf")
            .map_err(IiError::IoError)?;

        let mut repos = Vec::new();
        let mut in_repo_section = false;
        let mut current_name = String::new();

        for line in pacman_conf.lines() {
            let trimmed = line.trim();

            // Detect section headers like [core], [extra], etc.
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                // Save previous repo if any
                if !current_name.is_empty() && in_repo_section {
                    repos.push(NativeRepoInfo {
                        name: current_name.clone(),
                        url: None,
                        enabled: true,
                        repo_type: "zst".to_string(),
                    });
                }

                current_name = trimmed[1..trimmed.len() - 1].to_string();
                in_repo_section = !current_name.starts_with("options")
                    && !current_name.starts_with("mutlib")
                    && !current_name.is_empty();

                // Skip options and empty sections
                if current_name == "options" || current_name.is_empty() {
                    in_repo_section = false;
                    current_name = String::new();
                }
                continue;
            }

            // Skip comments and disabled repos
            if trimmed.starts_with('#') || trimmed.is_empty() {
                continue;
            }
        }

        // Don't forget the last repo
        if !current_name.is_empty() && in_repo_section {
            repos.push(NativeRepoInfo {
                name: current_name.clone(),
                url: None,
                enabled: true,
                repo_type: "zst".to_string(),
            });
        }

        Ok(repos)
    }
}

// ============================================================================
// Debian/Ubuntu: Wrapper for apt-add-repository
// ============================================================================

mod debian {
    use super::*;

    /// Add a repo using add-apt-repository
    ///
    /// The user is responsible for running ii with sudo when needed.
    pub fn add_repo(spec: &str, _extra_options: &[String]) -> Result<()> {
        let status = Command::new("add-apt-repository")
            .arg("-y")
            .arg(spec)
            .status()
            .map_err(|e| IiError::IoError(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("add-apt-repository not found: {}. Install software-properties-common.", e),
            )))?;

        if !status.success() {
            return Err(IiError::PackageOperationFailed(
                format!("Failed to add repository '{}': add-apt-repository exited with {}", spec, status),
            ));
        }

        Ok(())
    }

    /// Remove a repo using add-apt-repository
    ///
    /// The user is responsible for running ii with sudo when needed.
    pub fn remove_repo(spec: &str) -> Result<()> {
        let status = Command::new("add-apt-repository")
            .arg("-y")
            .arg("--remove")
            .arg(spec)
            .status()
            .map_err(|e| IiError::IoError(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("add-apt-repository not found: {}. Install software-properties-common.", e),
            )))?;

        if !status.success() {
            return Err(IiError::PackageOperationFailed(
                format!("Failed to remove repository '{}': add-apt-repository exited with {}", spec, status),
            ));
        }

        Ok(())
    }

    /// List repos from /etc/apt/sources.list and sources.list.d/
    pub fn list_repos() -> Result<Vec<NativeRepoInfo>> {
        let mut repos = Vec::new();

        // Parse /etc/apt/sources.list
        if let Ok(content) = std::fs::read_to_string("/etc/apt/sources.list") {
            parse_apt_sources(&content, &mut repos);
        }

        // Parse /etc/apt/sources.list.d/*.list
        if let Ok(entries) = std::fs::read_dir("/etc/apt/sources.list.d") {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) == Some("list") {
                    if let Ok(content) = std::fs::read_to_string(&path) {
                        parse_apt_sources(&content, &mut repos);
                    }
                }
            }
        }

        Ok(repos)
    }

    /// Parse APT sources file content
    fn parse_apt_sources(content: &str, repos: &mut Vec<NativeRepoInfo>) {
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }

            // Parse deb/deb-src lines: deb [options] url dist component
            if trimmed.starts_with("deb ") || trimmed.starts_with("deb-src ") {
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                if parts.len() >= 3 {
                    let name = if parts.len() >= 4 {
                        format!("{}-{}", parts[2].replace('/', "-"), parts[3])
                    } else {
                        parts[2].to_string()
                    };

                    repos.push(NativeRepoInfo {
                        name,
                        url: Some(parts[1].to_string()),
                        enabled: true,
                        repo_type: if trimmed.starts_with("deb-src ") {
                            "deb-src".to_string()
                        } else {
                            "deb".to_string()
                        },
                    });
                }
            }
        }
    }
}

// ============================================================================
// Fedora/RHEL: Wrapper for dnf config-manager
// ============================================================================

mod fedora {
    use super::*;

    /// Add a repo using dnf config-manager
    ///
    /// The user is responsible for running ii with sudo when needed.
    pub fn add_repo(url: &str) -> Result<()> {
        let status = Command::new("dnf")
            .arg("config-manager")
            .arg("--add-repo")
            .arg(url)
            .status()
            .map_err(|e| IiError::IoError(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("dnf not found: {}", e),
            )))?;

        if !status.success() {
            return Err(IiError::PackageOperationFailed(
                format!("Failed to add repository '{}': dnf config-manager exited with {}", url, status),
            ));
        }

        Ok(())
    }

    /// Enable a repo using dnf config-manager
    ///
    /// The user is responsible for running ii with sudo when needed.
    pub fn enable_repo(name: &str) -> Result<()> {
        let status = Command::new("dnf")
            .arg("config-manager")
            .arg("--set-enabled")
            .arg(name)
            .status()
            .map_err(|e| IiError::IoError(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("dnf not found: {}", e),
            )))?;

        if !status.success() {
            return Err(IiError::PackageOperationFailed(
                format!("Failed to enable repository '{}': dnf config-manager exited with {}", name, status),
            ));
        }

        Ok(())
    }

    /// Disable a repo using dnf config-manager
    ///
    /// The user is responsible for running ii with sudo when needed.
    pub fn disable_repo(name: &str) -> Result<()> {
        let status = Command::new("dnf")
            .arg("config-manager")
            .arg("--set-disabled")
            .arg(name)
            .status()
            .map_err(|e| IiError::IoError(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("dnf not found: {}", e),
            )))?;

        if !status.success() {
            return Err(IiError::PackageOperationFailed(
                format!("Failed to disable repository '{}': dnf config-manager exited with {}", name, status),
            ));
        }

        Ok(())
    }

    /// Remove a repo by deleting its .repo file
    ///
    /// The user is responsible for running ii with sudo when needed.
    pub fn remove_repo(name: &str) -> Result<()> {
        let path = format!("/etc/yum.repos.d/{}.repo", name);
        if std::path::Path::new(&path).exists() {
            std::fs::remove_file(&path).map_err(IiError::IoError)?;
        } else {
            return Err(IiError::RepoNotFound(name.to_string()));
        }
        Ok(())
    }

    /// List repos from /etc/yum.repos.d/
    pub fn list_repos() -> Result<Vec<NativeRepoInfo>> {
        let mut repos = Vec::new();
        let repos_dir = std::path::Path::new("/etc/yum.repos.d");

        if repos_dir.exists() {
            if let Ok(entries) = std::fs::read_dir(repos_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().and_then(|s| s.to_str()) == Some("repo") {
                        if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
                            repos.push(NativeRepoInfo {
                                name: name.to_string(),
                                url: None,
                                enabled: true,
                                repo_type: "rpm".to_string(),
                            });
                        }
                    }
                }
            }
        }

        Ok(repos)
    }
}

// ============================================================================
// openSUSE: Wrapper for zypper
// ============================================================================

mod suse {
    use super::*;

    /// Add a repo using zypper
    ///
    /// The user is responsible for running ii with sudo when needed.
    pub fn add_repo(url: &str) -> Result<()> {
        let status = Command::new("zypper")
            .arg("ar")
            .arg("-f")
            .arg(url)
            .status()
            .map_err(|e| IiError::IoError(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("zypper not found: {}", e),
            )))?;

        if !status.success() {
            return Err(IiError::PackageOperationFailed(
                format!("Failed to add repository '{}': zypper exited with {}", url, status),
            ));
        }

        Ok(())
    }

    /// Remove a repo using zypper
    ///
    /// The user is responsible for running ii with sudo when needed.
    pub fn remove_repo(name: &str) -> Result<()> {
        let status = Command::new("zypper")
            .arg("rr")
            .arg(name)
            .status()
            .map_err(|e| IiError::IoError(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("zypper not found: {}", e),
            )))?;

        if !status.success() {
            return Err(IiError::PackageOperationFailed(
                format!("Failed to remove repository '{}': zypper exited with {}", name, status),
            ));
        }

        Ok(())
    }

    /// List repos using zypper
    pub fn list_repos() -> Result<Vec<NativeRepoInfo>> {
        // Simple implementation: just return empty for now
        // Full implementation would parse zypper lr output
        Ok(Vec::new())
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_arch_cannot_add_repo() {
        let distro = Distro::Arch;
        let result = add_native_repo(&distro, "custom", &[]);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Arch Linux only supports official repos"));
    }

    #[test]
    fn test_arch_cannot_remove_repo() {
        let distro = Distro::Arch;
        let result = remove_native_repo(&distro, "core");
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Arch Linux official repos cannot be removed"));
    }

    #[test]
    fn test_debian_uses_apt_wrapper() {
        assert_eq!(Distro::Debian.repo_management(), RepoManagement::AptWrapper);
        assert_eq!(Distro::Ubuntu.repo_management(), RepoManagement::AptWrapper);
    }

    #[test]
    fn test_fedora_uses_dnf_wrapper() {
        assert_eq!(Distro::Fedora.repo_management(), RepoManagement::DnfWrapper);
        assert_eq!(Distro::RHEL.repo_management(), RepoManagement::DnfWrapper);
    }

    #[test]
    fn test_arch_uses_official_only() {
        assert_eq!(Distro::Arch.repo_management(), RepoManagement::ArchOfficialOnly);
        assert_eq!(Distro::Manjaro.repo_management(), RepoManagement::ArchOfficialOnly);
    }

    #[test]
    fn test_repo_management_description() {
        assert!(repo_management_description(&Distro::Arch).contains("Arch Official"));
        assert!(repo_management_description(&Distro::Debian).contains("APT"));
        assert!(repo_management_description(&Distro::Fedora).contains("DNF"));
    }
}
