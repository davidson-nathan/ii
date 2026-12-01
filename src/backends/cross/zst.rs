//! ZST package format handler
//!
//! This module provides functionality for handling .pkg.tar.zst packages,
//! which are the native format for Arch Linux.

use crate::backends::cross::distro;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::infra::download::Downloader;
use crate::infra::progress::Spinner;
use std::path::{Path, PathBuf};

/// Install a .pkg.tar.zst file (local or from URL)
///
/// This function handles both local .pkg.tar.zst files and URLs to .pkg.tar.zst files.
/// It intelligently routes to the appropriate installation method:
///
/// - **On Arch Linux**: Native installation with pacman -U
/// - **On other distributions**: Extract-managed installation without maintainer scripts
///
/// # Arguments
/// * `config` - Application configuration
/// * `package_path` - Path to local .pkg.tar.zst file or URL
///
/// # Returns
/// Ok(()) on success, Err on failure
///
/// # Examples
///
/// ```no_run
/// use ii::config::Config;
/// use ii::backends::cross::zst::install_zst_file;
///
/// # async fn example() -> ii::core::errors::Result<()> {
/// let config = Config::default();
/// install_zst_file(&config, "/path/to/package.pkg.tar.zst").await?;
/// # Ok(())
/// # }
/// ```
pub async fn install_zst_file(config: &Config, package_path: &str) -> Result<()> {
    let spinner = Spinner::start_with_options(
        "Preparing .pkg.tar.zst installation...",
        config.spinner_options(),
    );

    // Check if this is a URL or local file
    let download_temp =
        if package_path.starts_with("http://") || package_path.starts_with("https://") {
            // Download to temp location
            let temp_dir = tempfile::Builder::new()
                .prefix("ii-zst-download-")
                .tempdir()
                .map_err(IiError::IoError)?;
            let filename = Path::new(package_path)
                .file_name()
                .ok_or_else(|| IiError::InvalidPackagePath(package_path.to_string()))?;
            let local_path = temp_dir.path().join(filename);

            tracing::info!("Downloading .pkg.tar.zst file from: {}", package_path);
            spinner.set_message("Downloading .pkg.tar.zst package...");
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
            "ZST file not found: {}",
            local_path.display()
        )));
    }

    // Validate that it's actually a .pkg.tar.zst file
    let filename = local_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown");
    if !filename.ends_with(".pkg.tar.zst") && !filename.contains(".pkg.tar.") {
        return Err(IiError::InvalidPackagePath(format!(
            "File does not appear to be an Arch package: {}",
            filename
        )));
    }

    // Get the package name for logging
    let package_name = extract_package_name(&local_path).unwrap_or_else(|| {
        filename
            .replace(".pkg.tar.zst", "")
            .replace(".pkg.tar.xz", "")
            .replace(".pkg.tar.gz", "")
            .to_string()
    });

    spinner.set_message(format!(
        "Installing '{}' from Arch package...",
        package_name
    ));

    // Route to appropriate backend based on current distribution
    let result = distro::install_with_distro_backend(distro::CrossInstallParams {
        config,
        repo: None,        // No repo (local file)
        package_url: None, // No URL (local file)
        package_path: Some(&local_path),
        package_name: &package_name,
        package_version: "1.0", // Version (not used for local install)
        format: "zst",
        is_native_format: false, // Not native (we'll let the backend decide)
        prompt_behavior: crate::cli::prompts::PromptBehavior::default(),
        package_meta: None,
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

/// Install a .pkg.tar.zst file on the current distribution
///
/// This is a lower-level function that directly routes to the distribution
/// backend without URL download handling.
///
/// # Arguments
/// * `config` - Application configuration
/// * `package_path` - Path to local .pkg.tar.zst file
///
/// # Returns
/// Ok(()) on success, Err on failure
pub async fn install_zst_file_native(config: &Config, package_path: &Path) -> Result<()> {
    let package_name = extract_package_name(package_path).unwrap_or_else(|| {
        package_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .replace(".pkg.tar.zst", "")
            .to_string()
    });

    tracing::info!(
        "Installing ZST package '{}' on current distribution",
        package_name
    );

    distro::install_with_distro_backend(distro::CrossInstallParams {
        config,
        repo: None,
        package_url: None,
        package_path: Some(package_path),
        package_name: &package_name,
        package_version: "1.0",
        format: "zst",
        is_native_format: false,
        prompt_behavior: crate::cli::prompts::PromptBehavior::default(),
        package_meta: None,
    })
}

/// Extract package name from a .pkg.tar.zst file
///
/// This function extracts the package name from the filename.
///
/// # Arguments
/// * `zst_path` - Path to the .pkg.tar.zst file
///
/// # Returns
/// The package name if found, None otherwise
fn extract_package_name(zst_path: &Path) -> Option<String> {
    let filename = zst_path.file_name()?.to_str()?;

    // Remove common Arch package extensions
    let name = filename
        .replace(".pkg.tar.zst", "")
        .replace(".pkg.tar.xz", "")
        .replace(".pkg.tar.gz", "")
        .replace(".pkg.tar.bz2", "")
        .replace(".pkg.tar", "");

    // Extract package name from pattern: pkgname-version-rel-arch.pkg.tar.zst
    // We want just the pkgname part
    let parts: Vec<&str> = name.rsplitn(4, '-').collect();
    if parts.len() >= 4 {
        // This looks like a standard package name with version-rel-arch
        // Return the part before the version
        Some(parts[3].to_string())
    } else {
        // Just return the cleaned filename
        Some(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_package_name() {
        use std::path::PathBuf;

        let test_cases = vec![
            ("vim-9.0.1234-1-x86_64.pkg.tar.zst", "vim"),
            ("curl-7.80.0-1-x86_64.pkg.tar.xz", "curl"),
            ("git-2.37.0-1-any.pkg.tar.zst", "git"),
            ("myapp-1.0-1-x86_64.pkg.tar.gz", "myapp"),
        ];

        for (filename, expected) in test_cases {
            let path = PathBuf::from(filename);
            let result = extract_package_name(&path);
            assert_eq!(result.unwrap(), expected, "Failed for: {}", filename);
        }
    }
}
