//! .rpm file installer module
//!
//! This module provides functionality for installing local .rpm files
//! and extracting repository information from them.

use crate::config::{Config, RepoConfig, RepoType};
use crate::core::errors::{IiError, Result};
use crate::infra::command::{find_package_file, run_command_with_status};
use crate::infra::download::Downloader;
use crate::infra::progress::Spinner;
use crate::infra::temp::create_temp_dir;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Install an .rpm file
///
/// This function handles both local .rpm files and URLs to .rpm files.
/// It extracts repository information from the .rpm file if present.
pub async fn install_rpm_file(config: &Config, package_path: &str) -> Result<()> {
    let spinner =
        Spinner::start_with_options("Preparing .rpm installation...", config.spinner_options());
    let download_temp =
        if package_path.starts_with("http://") || package_path.starts_with("https://") {
            // Download to temp location
            let temp_dir = create_temp_dir()?;
            let filename = Path::new(package_path)
                .file_name()
                .ok_or_else(|| IiError::InvalidPackagePath(package_path.to_string()))?;
            let local_path = temp_dir.path().join(filename);

            tracing::info!("Downloading .rpm file from: {}", package_path);
            spinner.set_message("Downloading .rpm package...");
            let mut downloader = Downloader::new();
            downloader.download(package_path, &local_path).await?;
            Some((temp_dir, local_path))
        } else {
            // Use local file
            None
        };
    let local_path = download_temp
        .as_ref()
        .map(|(_, path)| path.clone())
        .unwrap_or_else(|| PathBuf::from(package_path));

    // Extract repository info from .rpm file
    spinner.set_message("Inspecting package metadata...");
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

            tracing::info!("Added repository: {} ({})", repo.name, repo_info.url);
        }
    }

    // Install the .rpm file using the native package manager
    spinner.set_message("Installing package...");
    install_rpm_native(&local_path).await?;
    spinner.success(".rpm installation completed");

    // Extract package name for customizations
    let package_name =
        extract_package_name_from_rpm(&local_path).unwrap_or_else(|| "unknown".to_string());

    // Apply app customizations (custom name, desktop, hooks)
    spinner.set_message("Applying customizations...");
    apply_rpm_customizations(config, &package_name, None)?;
    spinner.success("Customizations applied");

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
                if let Some(url_end) = url_part.find([' ', '"', '\'']) {
                    repo_url = Some(url_part[..url_end].to_string());
                }
            } else if let Some(url_start) = line.find("https://") {
                let url_part = &line[url_start..];
                if let Some(url_end) = url_part.find([' ', '"', '\'']) {
                    repo_url = Some(url_part[..url_end].to_string());
                }
            }
        }

        // Look for rpm --import commands for key download
        if line.contains("rpm --import") {
            let words: Vec<&str> = line.split_whitespace().collect();
            for word in words {
                if (word.starts_with("http://") || word.starts_with("https://"))
                    && (word.ends_with(".asc") || word.ends_with(".gpg") || word.ends_with(".key"))
                {
                    key_url = Some(
                        word.trim_matches(|c| {
                            c == '"' || c == '\'' || c == ')' || c == ';' || c == '\\'
                        })
                        .to_string(),
                    );
                }
            }
        }

        // Look for repo file creation
        if line.contains("/etc/yum.repos.d/") {
            // Try to extract repo name from file path
            if let Some(file_start) = line.find("/etc/yum.repos.d/") {
                let file_part = &line[file_start + 19..];
                if let Some(file_end) = file_part.find([' ', '"', '\'']) {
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
            let convert_dir = create_temp_dir()?;
            run_command_with_status(
                Command::new("sudo")
                    .arg("alien")
                    .arg("--to-deb")
                    .arg(rpm_path)
                    .current_dir(convert_dir.path()),
                "alien --to-deb",
            )?;

            let deb_path = find_package_file(convert_dir.path(), "deb")?;
            return run_command_with_status(
                Command::new("sudo")
                    .arg("apt")
                    .arg("install")
                    .arg("-y")
                    .arg(&deb_path),
                "apt install converted .deb",
            );
        }
        crate::backends::native::detect::Distro::Arch
        | crate::backends::native::detect::Distro::Manjaro
        | crate::backends::native::detect::Distro::EndeavourOS => {
            // Use debtap to convert .rpm to Arch package
            tracing::info!("Converting .rpm to Arch package using debtap");
            let convert_dir = create_temp_dir()?;
            run_command_with_status(
                Command::new("sudo")
                    .arg("debtap")
                    .arg("-q")
                    .arg(rpm_path)
                    .current_dir(convert_dir.path()),
                "debtap",
            )?;

            let pkg_path = find_package_file(convert_dir.path(), "pkg.tar")?;
            return run_command_with_status(
                Command::new("sudo")
                    .arg("pacman")
                    .arg("-U")
                    .arg("--noconfirm")
                    .arg(&pkg_path),
                "pacman -U converted package",
            );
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

/// Apply app customizations for RPM packages (scaffold)
///
/// This function is a scaffold for applying customizations to RPM packages.
/// Currently not implemented, but the structure is in place for future implementation.
///
/// # Arguments
/// * `config` - The configuration
/// * `package_name` - The package name
/// * `install_dir` - The installation directory (if applicable)
///
/// # Note
/// This is a scaffold function. RPM packages are installed using the native
/// package manager (dnf/yum/zypper), so customizations like custom desktop files
/// and hooks would need to be applied differently than for tarball packages.
pub fn apply_rpm_customizations(
    config: &Config,
    package_name: &str,
    install_dir: Option<&Path>,
) -> Result<()> {
    crate::backends::cross::apply_package_customizations(config, "RPM", package_name, install_dir)
}

/// Extract package name from .rpm file metadata
fn extract_package_name_from_rpm(rpm_path: &Path) -> Option<String> {
    // Use rpm command to query package name
    let output = std::process::Command::new("rpm")
        .arg("-qp")
        .arg("--queryformat")
        .arg("%{NAME}")
        .arg(rpm_path)
        .output()
        .ok()?;

    if output.status.success() {
        let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !name.is_empty() {
            return Some(name);
        }
    }

    None
}
