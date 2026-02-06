//! .deb file installer module
//!
//! This module provides functionality for installing local .deb files
//! and extracting repository information from them.

use crate::config::{Config, RepoConfig, RepoType};
use crate::core::errors::{IiError, Result};
use crate::infra::download::Downloader;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// Install a .deb file
///
/// This function handles both local .deb files and URLs to .deb files.
/// It extracts repository information from the .deb file if present.
pub async fn install_deb_file(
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
        
        tracing::info!("Downloading .deb file from: {}", package_path);
        let mut downloader = Downloader::new();
        downloader.download(package_path, &local_path).await?;
        local_path
    } else {
        // Use local file
        PathBuf::from(package_path)
    };

    // Extract repository info from .deb file
    if let Some(repo_info) = extract_repo_info_from_deb(&local_path).await? {
        // Check if repo already exists
        let repos = config.list_repos()?;
        let repo_exists = repos.iter().any(|r| r.url == repo_info.url);
        
        if !repo_exists {
            tracing::info!("Found repository in .deb file: {}", repo_info.name);
            tracing::info!("Adding repository: {}", repo_info.url);
            
            // Create and save the repository configuration
            let repo_type = RepoType::Deb {
                dist: repo_info.dist.unwrap_or_else(|| "stable".to_string()),
                component: repo_info.component.unwrap_or_else(|| "main".to_string()),
                key_url: repo_info.key_url,
            };
            
            let repo = RepoConfig::new(repo_info.name.clone(), repo_type, repo_info.url.clone())?;
            config.save_repo(&repo)?;
            
            println!("Added repository: {} ({})", repo.name, repo_info.url);
        }
    }

    // Install the .deb file using the native package manager
    install_deb_native(&local_path).await?;

    Ok(())
}

/// Repository information extracted from a .deb file
#[derive(Debug, Clone)]
pub struct DebRepoInfo {
    pub name: String,
    pub url: String,
    pub dist: Option<String>,
    pub component: Option<String>,
    pub key_url: Option<String>,
}

/// Extract repository information from a .deb file
///
/// This function extracts control.tar.gz from the .deb file and parses
/// the control file and postinst script to find repository information.
async fn extract_repo_info_from_deb(deb_path: &Path) -> Result<Option<DebRepoInfo>> {
    // .deb files are ar archives containing:
    // - debian-binary (control file format version)
    // - control.tar.gz (control files)
    // - data.tar.* (actual package data)
    
    // For now, we'll use a simpler approach: try to extract and parse control.tar.gz
    // This requires the 'ar' command to be available
    
    let output = std::process::Command::new("ar")
        .arg("t")
        .arg(deb_path)
        .output()
        .map_err(|e| {
            tracing::warn!("Failed to list .deb contents: {}", e);
            IiError::CommandFailed(format!("ar command failed: {}", e))
        })?;

    if !output.status.success() {
        tracing::warn!("Failed to list .deb contents, skipping repo extraction");
        return Ok(None);
    }

    let contents = String::from_utf8_lossy(&output.stdout);
    
    // Look for control.tar.gz or control.tar.xz
    let control_file = contents
        .lines()
        .find(|line| line.starts_with("control.tar."))
        .ok_or_else(|| IiError::InvalidDebFile("No control.tar found".to_string()))?;

    // Extract control archive to temp directory
    let temp_dir = TempDir::new()?;
    let control_archive = temp_dir.path().join("control.tar");
    
    let output = std::process::Command::new("ar")
        .arg("x")
        .arg(deb_path)
        .arg(control_file)
        .current_dir(temp_dir.path())
        .output()
        .map_err(|e| {
            tracing::warn!("Failed to extract control.tar: {}", e);
            IiError::CommandFailed(format!("ar command failed: {}", e))
        })?;

    if !output.status.success() {
        tracing::warn!("Failed to extract control.tar, skipping repo extraction");
        return Ok(None);
    }

    // Extract control archive
    let extract_dir = temp_dir.path().join("extract");
    std::fs::create_dir_all(&extract_dir)?;
    
    let output = std::process::Command::new("tar")
        .arg("xf")
        .arg(&control_archive)
        .current_dir(&extract_dir)
        .output()
        .map_err(|e| {
            tracing::warn!("Failed to extract control archive: {}", e);
            IiError::CommandFailed(format!("tar command failed: {}", e))
        })?;

    if !output.status.success() {
        tracing::warn!("Failed to extract control archive, skipping repo extraction");
        return Ok(None);
    }

    // Parse control file
    let control_path = extract_dir.join("./control");
    if let Ok(control_content) = std::fs::read_to_string(&control_path) {
        if let Some(repo_info) = parse_control_file(&control_content) {
            return Ok(Some(repo_info));
        }
    }

    // Check postinst script for repo addition commands
    let postinst_path = extract_dir.join("./postinst");
    if let Ok(postinst_content) = std::fs::read_to_string(&postinst_path) {
        if let Some(repo_info) = parse_postinst_script(&postinst_content) {
            return Ok(Some(repo_info));
        }
    }

    Ok(None)
}

/// Parse control file for repository information
fn parse_control_file(content: &str) -> Option<DebRepoInfo> {
    // Look for Homepage field which might indicate the repo URL
    let mut name = None;
    let mut homepage = None;

    for line in content.lines() {
        if let Some(value) = line.strip_prefix("Package: ") {
            name = Some(value.trim().to_string());
        } else if let Some(value) = line.strip_prefix("Homepage: ") {
            homepage = Some(value.trim().to_string());
        }
    }

    // If we have both, try to construct a repo URL
    if let (Some(pkg_name), Some(home)) = (name, homepage) {
        // Many packages use homepage like https://example.com/
        // and repo might be at https://example.com/apt or /debian
        return Some(DebRepoInfo {
            name: pkg_name,
            url: home,
            dist: None,
            component: None,
            key_url: None,
        });
    }

    None
}

/// Parse postinst script for repository addition commands
fn parse_postinst_script(content: &str) -> Option<DebRepoInfo> {
    // Look for common patterns:
    // - echo "deb http://..." /etc/apt/sources.list.d/...
    // - apt-add-repository ...
    // - wget -qO- https://.../archive.key | apt-key add -
    
    let mut repo_url = None;
    let mut key_url = None;
    let mut name = None;
    let mut dist = None;
    let mut component = None;

    for line in content.lines() {
        let line = line.trim();
        
        // Look for echo "deb http://..."
        if let Some(rest) = line.strip_prefix("echo \"deb ") {
            if let Some(url_end) = rest.find('"') {
                let url_part = &rest[..url_end];
                let parts: Vec<&str> = url_part.split_whitespace().collect();
                if parts.len() >= 2 {
                    repo_url = Some(parts[0].to_string());
                    // Try to extract dist and component from URL
                    if parts.len() >= 3 {
                        dist = Some(parts[1].to_string());
                        component = Some(parts[2].to_string());
                    }
                    // Try to extract name from URL
                    name = parts.get(1).map(|s| s.to_string());
                }
            }
        }
        
        // Look for wget/curl for key download
        if line.contains("wget") || line.contains("curl") {
            // Look for URLs ending in .asc, .gpg, .key
            let words: Vec<&str> = line.split_whitespace().collect();
            for word in words {
                if word.starts_with("http://") || word.starts_with("https://") {
                    if word.ends_with(".asc") || word.ends_with(".gpg") || word.ends_with(".key") {
                        key_url = Some(word.trim_matches(|c| c == '"' || c == '\'' || c == ')' || c == ';' || c == '\\').to_string());
                    }
                }
            }
        }
    }

    if let Some(url) = repo_url {
        return Some(DebRepoInfo {
            name: name.unwrap_or_else(|| "unknown".to_string()),
            url,
            dist,
            component,
            key_url,
        });
    }

    None
}

/// Install a .deb file using the native package manager
async fn install_deb_native(deb_path: &Path) -> Result<()> {
    tracing::info!("Installing .deb file: {:?}", deb_path);
    
    let distro = crate::backends::native::detect::Distro::detect()?;
    
    let result = match distro {
        crate::backends::native::detect::Distro::Debian
        | crate::backends::native::detect::Distro::Ubuntu
        | crate::backends::native::detect::Distro::LinuxMint
        | crate::backends::native::detect::Distro::Pop => {
            // Use apt/dpkg to install
            std::process::Command::new("sudo")
                .arg("apt")
                .arg("install")
                .arg("-y")
                .arg(deb_path)
                .status()
                .map_err(|e| IiError::CommandFailed(format!("apt command failed: {}", e)))?
        }
        crate::backends::native::detect::Distro::Fedora
        | crate::backends::native::detect::Distro::RHEL
        | crate::backends::native::detect::Distro::CentOS
        | crate::backends::native::detect::Distro::Rocky
        | crate::backends::native::detect::Distro::Alma => {
            // Use alien to convert .deb to .rpm first
            tracing::info!("Converting .deb to .rpm using alien");
            std::process::Command::new("sudo")
                .arg("alien")
                .arg("--to-rpm")
                .arg(deb_path)
                .status()
                .map_err(|e| IiError::CommandFailed(format!("alien command failed: {}", e)))?;
            
            // Find the generated .rpm file
            let rpm_path = deb_path.with_extension("rpm");
            if rpm_path.exists() {
                std::process::Command::new("sudo")
                    .arg("dnf")
                    .arg("install")
                    .arg("-y")
                    .arg(&rpm_path)
                    .status()
                    .map_err(|e| IiError::CommandFailed(format!("dnf command failed: {}", e)))?;
            }
            return Ok(());
        }
        crate::backends::native::detect::Distro::Arch
        | crate::backends::native::detect::Distro::Manjaro
        | crate::backends::native::detect::Distro::EndeavourOS => {
            // Use debtap to convert .deb to Arch package
            tracing::info!("Converting .deb to Arch package using debtap");
            std::process::Command::new("sudo")
                .arg("debtap")
                .arg(deb_path)
                .status()
                .map_err(|e| IiError::CommandFailed(format!("debtap command failed: {}", e)))?;
            
            // Find the generated .pkg.tar.zst file
            let pkg_path = deb_path.with_extension("pkg.tar.zst");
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
        crate::backends::native::detect::Distro::OpenSUSE => {
            // Use alien to convert .deb to .rpm first
            std::process::Command::new("sudo")
                .arg("alien")
                .arg("--to-rpm")
                .arg(deb_path)
                .status()
                .map_err(|e| IiError::CommandFailed(format!("alien command failed: {}", e)))?;
            
            let rpm_path = deb_path.with_extension("rpm");
            if rpm_path.exists() {
                std::process::Command::new("sudo")
                    .arg("zypper")
                    .arg("install")
                    .arg("-y")
                    .arg(&rpm_path)
                    .status()
                    .map_err(|e| IiError::CommandFailed(format!("zypper command failed: {}", e)))?;
            }
            return Ok(());
        }
        _ => {
            return Err(IiError::UnsupportedOperation(
                "Installing .deb files is not supported on this distribution".to_string(),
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
