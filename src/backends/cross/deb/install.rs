//! DEB package installation module
//!
//! This module provides functionality for installing local .deb files
//! and cross-format installation on different distributions.

use crate::backends::cross::distro;
use crate::cli::output::Output;
use crate::cli::prompts::PromptBehavior;
use crate::cli::render::non_native::{phase, OpPhase};
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::infra::download::Downloader;
use crate::infra::progress::Spinner;
use std::path::{Path, PathBuf};

/// Install a .deb file (local or from URL)
///
/// This function handles both local .deb files and URLs to .deb files.
/// It intelligently routes to the appropriate installation method:
///
/// - **On Debian/Ubuntu**: Native installation with apt/dpkg
/// - **On Arch Linux**: Cross-format conversion (DEB → PKGBUILD → pacman)
/// - **On Fedora/RHEL**: Not supported yet (stub)
///
/// # Arguments
/// * `config` - Application configuration
/// * `package_path` - Path to local .deb file or URL
///
/// # Returns
/// Ok(()) on success, Err on failure
///
/// # Examples
///
/// ```no_run
/// use ii::config::Config;
/// use ii::backends::cross::deb::install::install_deb_file;
///
/// # async fn example() -> ii::core::errors::Result<()> {
/// let config = Config::default();
/// install_deb_file(&config, "/path/to/package.deb").await?;
/// # Ok(())
/// # }
/// ```
pub async fn install_deb_file(config: &Config, package_path: &str) -> Result<()> {
    install_deb_file_with_identity(config, package_path, None, None, PromptBehavior::default())
        .await
}

/// Install a .deb with an optional known package identity from the caller.
pub async fn install_deb_file_with_identity(
    config: &Config,
    package_path: &str,
    preferred_name: Option<&str>,
    preferred_version: Option<&str>,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let out = Output::new();
    let spinner_opts = config.spinner_options();

    // Check if this is a URL or local file
    let download_temp =
        if package_path.starts_with("http://") || package_path.starts_with("https://") {
            phase(&out, OpPhase::Downloading, Some("DEB package"));
            let spinner = Spinner::start_with_options("Downloading DEB package...", spinner_opts);

            let temp_dir = tempfile::Builder::new()
                .prefix("ii-deb-download-")
                .tempdir()
                .map_err(IiError::IoError)?;
            let filename = Path::new(package_path)
                .file_name()
                .ok_or_else(|| IiError::InvalidPackagePath(package_path.to_string()))?;
            let local_path = temp_dir.path().join(filename);

            tracing::info!("Downloading .deb file from: {}", package_path);
            let download_result = {
                let mut downloader = Downloader::new();
                let checksum = config.verification.expected(package_path, None)?;
                crate::infra::verification::download(
                    &mut downloader,
                    package_path,
                    &local_path,
                    checksum.as_deref(),
                )
                .await
            };
            if let Err(e) = download_result {
                spinner.fail("Download failed");
                return Err(e);
            }
            spinner.clear();
            Some((temp_dir, local_path))
        } else {
            None
        };

    let local_path = download_temp
        .as_ref()
        .map(|(_, path)| path.clone())
        .unwrap_or_else(|| PathBuf::from(package_path));

    // Validate that the file exists
    if !local_path.exists() {
        return Err(IiError::InvalidPackagePath(format!(
            "DEB file not found: {}",
            local_path.display()
        )));
    }

    phase(&out, OpPhase::Verifying, Some("package metadata"));
    // Prefer the caller's package name (repo/spec); fall back to DEB metadata.
    let package_name = preferred_name
        .map(str::trim)
        .filter(|n| !n.is_empty() && *n != "unknown")
        .map(|s| s.to_string())
        .or_else(|| extract_package_name(&local_path).ok())
        .unwrap_or_else(|| "unknown".to_string());

    let package_version = preferred_version
        .map(str::trim)
        .filter(|v| !v.is_empty() && *v != "pending")
        .unwrap_or("1.0");

    out.info(format!(
        "Package: {} {} (DEB)",
        package_name, package_version
    ));

    // No long-lived "Installing..." spinner: prompts and makepkg need a clean TTY.
    let result = distro::install_with_distro_backend(distro::CrossInstallParams {
        config,
        repo: None,
        package_url: None,
        package_path: Some(&local_path),
        package_name: &package_name,
        package_version,
        format: "deb",
        is_native_format: false,
        prompt_behavior,
        package_meta: None,
    });

    // Clean up temp directory if we created one
    if let Some((temp_dir, _)) = download_temp {
        let _ = temp_dir.close();
    }

    if result.is_ok() {
        out.success(format!(
            "Installed {} {} (deb)",
            package_name, package_version
        ));
    }

    result
}

/// Install a .deb file on the current distribution
///
/// This is a lower-level function that directly routes to the distribution
/// backend without URL download handling.
///
/// # Arguments
/// * `config` - Application configuration
/// * `package_path` - Path to local .deb file
///
/// # Returns
/// Ok(()) on success, Err on failure
pub async fn install_deb_file_native(config: &Config, package_path: &Path) -> Result<()> {
    let package_name = extract_package_name(package_path)?;

    tracing::info!(
        "Installing DEB package '{}' on current distribution",
        package_name
    );

    distro::install_with_distro_backend(distro::CrossInstallParams {
        config,
        repo: None,
        package_url: None,
        package_path: Some(package_path),
        package_name: &package_name,
        package_version: "1.0",
        format: "deb",
        is_native_format: false,
        prompt_behavior: PromptBehavior::default(),
        package_meta: None,
    })
}

/// Extract package name from a .deb file
///
/// This function extracts and parses the control file from a DEB package
/// to determine the package name.
///
/// # Arguments
/// * `deb_path` - Path to the .deb file
///
/// # Returns
/// The package name if found
fn extract_package_name(deb_path: &Path) -> Result<String> {
    use std::process::Command;

    // List contents to find control archive
    let output = Command::new("ar")
        .arg("t")
        .arg(deb_path)
        .output()
        .map_err(|e| {
            crate::core::errors::IiError::CommandFailed(format!("ar command failed: {}", e))
        })?;

    if !output.status.success() {
        return Err(crate::core::errors::IiError::CommandFailed(
            "Failed to list .deb contents".to_string(),
        ));
    }

    let contents = String::from_utf8_lossy(&output.stdout);
    let control_file = contents
        .lines()
        .find(|line| line.starts_with("control.tar."))
        .ok_or_else(|| {
            crate::core::errors::IiError::InvalidDebFile("No control.tar found".to_string())
        })?;

    // Extract control archive to temp directory
    let temp_dir = tempfile::Builder::new()
        .prefix("ii-deb-extract-")
        .tempdir()
        .map_err(crate::core::errors::IiError::IoError)?;

    // ar extracts the member with its original name (e.g. control.tar.gz)
    let ar_output = Command::new("ar")
        .arg("x")
        .arg(deb_path)
        .arg(control_file)
        .current_dir(temp_dir.path())
        .output();

    if let Ok(out) = &ar_output {
        if !out.status.success() {
            return Err(crate::core::errors::IiError::CommandFailed(
                "Failed to extract control archive from .deb".to_string(),
            ));
        }
    }

    // The extracted file keeps its original name (e.g. control.tar.gz)
    let control_archive = temp_dir.path().join(control_file);

    // Extract control archive to get the ./control metadata file
    let extract_dir = temp_dir.path().join("extract");
    std::fs::create_dir_all(&extract_dir).map_err(crate::core::errors::IiError::IoError)?;
    let tar_output = Command::new("tar")
        .arg("xf")
        .arg(&control_archive)
        .current_dir(&extract_dir)
        .output();

    if let Ok(out) = &tar_output {
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            return Err(crate::core::errors::IiError::CommandFailed(format!(
                "Failed to extract control archive: {}",
                stderr.trim()
            )));
        }
    }

    // Read control file and parse package name
    let control_path = extract_dir.join("./control");
    let content =
        std::fs::read_to_string(&control_path).map_err(crate::core::errors::IiError::IoError)?;

    for line in content.lines() {
        if let Some(name) = line.strip_prefix("Package: ") {
            return Ok(name.trim().to_string());
        }
    }

    Err(crate::core::errors::IiError::InvalidDebFile(
        "No Package field in control file".to_string(),
    ))
}

#[cfg(test)]
mod tests {}
