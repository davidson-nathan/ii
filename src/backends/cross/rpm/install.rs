//! RPM package installation module
//!
//! This module provides functionality for installing local .rpm files
//! and cross-format installation on different distributions.

use crate::backends::cross::distro;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::infra::download::Downloader;
use crate::infra::progress::Spinner;
use std::path::{Path, PathBuf};

/// Install an .rpm file (local or from URL)
///
/// This function handles both local .rpm files and URLs to .rpm files.
/// It intelligently routes to the appropriate installation method:
///
/// - **On Fedora/RHEL/openSUSE**: Native installation with dnf/zypper
/// - **On Arch Linux**: Cross-format conversion (RPM → PKGBUILD → pacman)
/// - **On Debian/Ubuntu**: Not supported yet (stub)
///
/// # Arguments
/// * `config` - Application configuration
/// * `package_path` - Path to local .rpm file or URL
///
/// # Returns
/// Ok(()) on success, Err on failure
///
/// # Examples
///
/// ```no_run
/// use ii::config::Config;
/// use ii::backends::cross::rpm::install::install_rpm_file;
///
/// # async fn example() -> ii::core::errors::Result<()> {
/// let config = Config::default();
/// install_rpm_file(&config, "/path/to/package.rpm").await?;
/// # Ok(())
/// # }
/// ```
pub async fn install_rpm_file(config: &Config, package_path: &str) -> Result<()> {
    let spinner =
        Spinner::start_with_options("Preparing .rpm installation...", config.spinner_options());

    // Check if this is a URL or local file
    let download_temp =
        if package_path.starts_with("http://") || package_path.starts_with("https://") {
            // Download to temp location
            let temp_dir = tempfile::Builder::new()
                .prefix("ii-rpm-download-")
                .tempdir()
                .map_err(IiError::IoError)?;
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

    // Validate that the file exists
    if !local_path.exists() {
        return Err(IiError::InvalidPackagePath(format!(
            "RPM file not found: {}",
            local_path.display()
        )));
    }

    // Get the package name for logging
    let package_name = match extract_package_name(&local_path) {
        Ok(name) => name,
        Err(_) => "unknown".to_string(),
    };

    spinner.set_message(format!("Installing '{}' from RPM package...", package_name));

    // Route to appropriate backend based on current distribution
    let result = distro::install_with_distro_backend(distro::CrossInstallParams {
        config,
        repo: None,        // No repo (local file)
        package_url: None, // No URL (local file)
        package_path: Some(&local_path),
        package_name: &package_name,
        package_version: "1.0", // Version (not used for local install)
        format: "rpm",
        is_native_format: false, // Not native (we'll let the backend decide)
    });

    // Clean up temp directory if we created one
    if let Some((temp_dir, _)) = download_temp {
        let _ = temp_dir.close();
    }

    if result.is_ok() {
        spinner.success(format!("Successfully installed '{}'", package_name));
    }

    result
}

/// Install an .rpm file on the current distribution
///
/// This is a lower-level function that directly routes to the distribution
/// backend without URL download handling.
///
/// # Arguments
/// * `config` - Application configuration
/// * `package_path` - Path to local .rpm file
///
/// # Returns
/// Ok(()) on success, Err on failure
pub async fn install_rpm_file_native(config: &Config, package_path: &Path) -> Result<()> {
    let package_name = extract_package_name(package_path)?;

    tracing::info!(
        "Installing RPM package '{}' on current distribution",
        package_name
    );

    distro::install_with_distro_backend(distro::CrossInstallParams {
        config,
        repo: None,
        package_url: None,
        package_path: Some(package_path),
        package_name: &package_name,
        package_version: "1.0",
        format: "rpm",
        is_native_format: false,
    })
}

/// Extract package name from an .rpm file
///
/// This function extracts the package name from RPM metadata.
///
/// # Arguments
/// * `rpm_path` - Path to the .rpm file
///
/// # Returns
/// The package name if found
fn extract_package_name(rpm_path: &Path) -> Result<String> {
    use std::process::Command;

    let output = Command::new("rpm")
        .arg("-qp")
        .arg("--queryformat")
        .arg("%{NAME}")
        .arg(rpm_path)
        .output()
        .map_err(|e| {
            crate::core::errors::IiError::CommandFailed(format!("rpm command failed: {}", e))
        })?;

    if output.status.success() {
        let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !name.is_empty() {
            return Ok(name);
        }
    }

    Err(crate::core::errors::IiError::CommandFailed(
        "Failed to extract package name from RPM".to_string(),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_module_exists() {
        // This test just verifies the module compiles
        // The function signatures are checked by the compiler
    }
}
