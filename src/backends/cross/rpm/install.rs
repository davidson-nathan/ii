//! .rpm file installer module
//!
//! This module provides functionality for installing local .rpm files
//! and extracting repository information from them.

use crate::config::{Config, RepoConfig, RepoType};
use crate::core::errors::{IiError, Result};
use crate::infra::download::Downloader;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// Install an .rpm file
///
/// This function handles both local .rpm files and URLs to .rpm files.
/// It extracts repository information from the .rpm file if present.
pub async fn install_rpm_file(
    config: &Config,
    package_path: &str,
) -> Result<()> {
    let local_path = if package_path.starts_with("http://") || package_path.starts_with("https://") {
        // Download to temp location
        let temp_dir = TempDir::new()?;
        let filename = Path::new(package_path)
            .file_name()
            .ok_or_else(|| IiError::InvalidPackagePath(package_path.to_string()))?;
        let local_path = temp_dir.path().join(filename);
        
        tracing::info!("Downloading .rpm file from: {}", package_path);
        let mut downloader = Downloader::new();
        downloader.download(package_path, &local_path).await?;
        local_path
    } else {
        // Use local file
        PathBuf::from(package_path)
    };

    // Extract repository info from .rpm file
    if let Some(repo_info) = extract_repo_info_from_rpm(&local_path).await? {
        // Check if repo already exists
        let repos = config.list_repos()?;
        let repo_exists = repos.iter().any(|r| r.url == repo_info.url);
        
        if !repo_exists {
            tracing::info!("Found repository in .rpm file: {}", repo_info.name);
            tracing::info!("Adding repository: {}", repo_info.url);
            
            // Create and save the repository configuration
            let repo_type = RepoType::Rpm {
                key_url: repo_info.key_url,
            };
            
            let repo = RepoConfig::new(repo_info.name.clone(), repo_type, repo_info.url.clone())?;
            config.save_repo(&repo)?;
            
            println!("Added repository: {} ({})", repo.name, repo_info.url);
        }
    }

    // Install the .rpm file using the native package manager
    install_rpm_native(&local_path).await?;

    Ok(())
}

/// Repository information extracted from an .rpm file
#[derive(Debug, Clone)]
pub struct RpmRepoInfo {
    pub name: String,
    pub url: String,
    pub key_url: Option<String>,
}

/// Extract repository information from an .rpm file
///
/// This function extracts metadata from the .rpm header and scripts
/// to find repository information.
async fn extract_repo_info_from_rpm(rpm_path: &Path) -> Result<Option<RpmRepoInfo>> {
    // Use rpm command to query package metadata
    let output = std::process::Command::new("rpm")
        .arg("-qpi")
        .arg(rpm_path)
        .output()
        .map_err(|e| {
            tracing::warn!("Failed to query .rpm metadata: {}", e);
            IiError::CommandFailed(format!("rpm command failed: {}", e))
        })?;

    if !output.status.success() {
        tracing::warn!("Failed to query .rpm metadata, skipping repo extraction");
        return Ok(None);
    }

    let metadata = String::from_utf8_lossy(&output.stdout);
    
    // Parse metadata for repository information
    if let Some(repo_info) = parse_rpm_metadata(&metadata) {
        return Ok(Some(repo_info));
    }

    // Try to extract and parse scripts
    let output = std::process::Command::new("rpm")
        .arg("-qp")
        .arg("--scripts")
        .arg(rpm_path)
        .output()
        .map_err(|e| {
            tracing::warn!("Failed to extract .rpm scripts: {}", e);
            IiError::CommandFailed(format!("rpm command failed: {}", e))
        })?;

    if output.status.success() {
        let scripts = String::from_utf8_lossy(&output.stdout);
        if let Some(repo_info) = parse_rpm_scripts(&scripts) {
            return Ok(Some(repo_info));
        }
    }

    Ok(None)
}

/// Parse RPM metadata for repository information
fn parse_rpm_metadata(metadata: &str) -> Option<RpmRepoInfo> {
    let mut name = None;
    let mut url = None;
    let mut vendor = None;

    for line in metadata.lines() {
        if let Some(value) = line.strip_prefix("Name        : ") {
            name = Some(value.trim().to_string());
        } else if let Some(value) = line.strip_prefix("URL         : ") {
            url = Some(value.trim().to_string());
        } else if let Some(value) = line.strip_prefix("Vendor      : ") {
            vendor = Some(value.trim().to_string());
        }
    }

    // If we have URL, try to construct repo info
    if let Some(pkg_name) = name {
        if let Some(homepage) = url {
            return Some(RpmRepoInfo {
                name: pkg_name,
                url: homepage,
                key_url: None,
            });
        } else if let Some(vendor_name) = vendor {
            // Try to construct URL from vendor name
            let guess_url = format!("https://{}", vendor_name.to_lowercase().replace(' ', "."));
            return Some(RpmRepoInfo {
                name: pkg_name,
                url: guess_url,
                key_url: None,
            });
        }
    }

    None
}

/// Parse RPM scripts for repository addition commands
fn parse_rpm_scripts(scripts: &str) -> Option<RpmRepoInfo> {
    let mut repo_url = None;
    let mut key_url = None;
    let mut name = None;

    for line in scripts.lines() {
        let line = line.trim();
        
        // Look for yum-config-manager or dnf config-manager commands
        if line.contains("yum-config-manager") || line.contains("dnf config-manager") {
            // Parse: yum-config-manager --add-repo=http://...
            if let Some(url_start) = line.find("http://") {
                let url_part = &line[url_start..];
                if let Some(url_end) = url_part.find(|c| c == ' ' || c == '"' || c == '\'') {
                    repo_url = Some(url_part[..url_end].to_string());
                }
            } else if let Some(url_start) = line.find("https://") {
                let url_part = &line[url_start..];
                if let Some(url_end) = url_part.find(|c| c == ' ' || c == '"' || c == '\'') {
                    repo_url = Some(url_part[..url_end].to_string());
                }
            }
        }
        
        // Look for rpm --import commands for key download
        if line.contains("rpm --import") {
            let words: Vec<&str> = line.split_whitespace().collect();
            for word in words {
                if word.starts_with("http://") || word.starts_with("https://") {
                    if word.ends_with(".asc") || word.ends_with(".gpg") || word.ends_with(".key") {
                        key_url = Some(word.trim_matches(|c| c == '"' || c == '\'' || c == ')' || c == ';' || c == '\\').to_string());
                    }
                }
            }
        }
        
        // Look for repo file creation
        if line.contains("/etc/yum.repos.d/") {
            // Try to extract repo name from file path
            if let Some(file_start) = line.find("/etc/yum.repos.d/") {
                let file_part = &line[file_start + 19..];
                if let Some(file_end) = file_part.find(|c| c == ' ' || c == '"' || c == '\'') {
                    let filename = &file_part[..file_end];
                    if let Some(repo_name) = filename.strip_suffix(".repo") {
                        name = Some(repo_name.to_string());
                    }
                }
            }
        }
    }

    if let Some(url) = repo_url {
        return Some(RpmRepoInfo {
            name: name.unwrap_or_else(|| "unknown".to_string()),
            url,
            key_url,
        });
    }

    None
}

/// Install an .rpm file using the native package manager
async fn install_rpm_native(rpm_path: &Path) -> Result<()> {
    tracing::info!("Installing .rpm file: {:?}", rpm_path);
    
    let distro = crate::backends::native::detect::Distro::detect()?;
    
    let result = match distro {
        crate::backends::native::detect::Distro::Fedora
        | crate::backends::native::detect::Distro::RHEL
        | crate::backends::native::detect::Distro::CentOS
        | crate::backends::native::detect::Distro::Rocky
        | crate::backends::native::detect::Distro::Alma => {
            // Use dnf/yum to install
            std::process::Command::new("sudo")
                .arg("dnf")
                .arg("install")
                .arg("-y")
                .arg(rpm_path)
                .status()
                .map_err(|e| IiError::CommandFailed(format!("dnf command failed: {}", e)))?
        }
        crate::backends::native::detect::Distro::OpenSUSE => {
            // Use zypper to install
            std::process::Command::new("sudo")
                .arg("zypper")
                .arg("install")
                .arg("-y")
                .arg(rpm_path)
                .status()
                .map_err(|e| IiError::CommandFailed(format!("zypper command failed: {}", e)))?
        }
        crate::backends::native::detect::Distro::Debian
        | crate::backends::native::detect::Distro::Ubuntu
        | crate::backends::native::detect::Distro::LinuxMint
        | crate::backends::native::detect::Distro::Pop => {
            // Use alien to convert .rpm to .deb first
            tracing::info!("Converting .rpm to .deb using alien");
            std::process::Command::new("sudo")
                .arg("alien")
                .arg("--to-deb")
                .arg(rpm_path)
                .status()
                .map_err(|e| IiError::CommandFailed(format!("alien command failed: {}", e)))?;
            
            // Find the generated .deb file
            let deb_path = rpm_path.with_extension("deb");
            if deb_path.exists() {
                std::process::Command::new("sudo")
                    .arg("apt")
                    .arg("install")
                    .arg("-y")
                    .arg(&deb_path)
                    .status()
                    .map_err(|e| IiError::CommandFailed(format!("apt command failed: {}", e)))?;
            }
            return Ok(());
        }
        crate::backends::native::detect::Distro::Arch
        | crate::backends::native::detect::Distro::Manjaro
        | crate::backends::native::detect::Distro::EndeavourOS => {
            // Use debtap to convert .rpm to Arch package
            tracing::info!("Converting .rpm to Arch package using debtap");
            std::process::Command::new("sudo")
                .arg("debtap")
                .arg(rpm_path)
                .status()
                .map_err(|e| IiError::CommandFailed(format!("debtap command failed: {}", e)))?;
            
            // Find the generated .pkg.tar.zst file
            let pkg_path = rpm_path.with_extension("pkg.tar.zst");
            if pkg_path.exists() {
                std::process::Command::new("sudo")
                    .arg("pacman")
                    .arg("-U")
                    .arg("--noconfirm")
                    .arg(&pkg_path)
                    .status()
                    .map_err(|e| IiError::CommandFailed(format!("pacman command failed: {}", e)))?;
            }
            return Ok(());
        }
        _ => {
            return Err(IiError::UnsupportedOperation(
                "Installing .rpm files is not supported on this distribution".to_string(),
            ));
        }
    };

    if result.success() {
        Ok(())
    } else {
        Err(IiError::CommandFailed(
            "package manager installation failed".to_string(),
        ))
    }
}
