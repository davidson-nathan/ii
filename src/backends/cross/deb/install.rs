//! DEB package installation module
//!
//! This module provides functionality for installing local .deb files
//! and cross-format installation on different distributions.

use crate::backends::cross::distro;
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
    let spinner =
        Spinner::start_with_options("Preparing .deb installation...", config.spinner_options());

    // Check if this is a URL or local file
    let download_temp =
        if package_path.starts_with("http://") || package_path.starts_with("https://") {
            // Download to temp location
            let temp_dir = tempfile::Builder::new()
                .prefix("ii-deb-download-")
                .tempdir()
                .map_err(IiError::IoError)?;
            let filename = Path::new(package_path)
                .file_name()
                .ok_or_else(|| IiError::InvalidPackagePath(package_path.to_string()))?;
            let local_path = temp_dir.path().join(filename);

            tracing::info!("Downloading .deb file from: {}", package_path);
            spinner.set_message("Downloading .deb package...");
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
            "DEB file not found: {}",
            local_path.display()
        )));
    }

    // Get the package name for logging
    let package_name = match extract_package_name(&local_path) {
        Ok(name) => name,
        Err(_) => "unknown".to_string(),
    };

    spinner.set_message(format!("Installing '{}' from DEB package...", package_name));

    // Route to appropriate backend based on current distribution
    let result = distro::install_with_distro_backend(distro::CrossInstallParams {
        config,
        repo: None,        // No repo (local file)
        package_url: None, // No URL (local file)
        package_path: Some(&local_path),
        package_name: &package_name,
        package_version: "1.0", // Version (not used for local install)
        format: "deb",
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
