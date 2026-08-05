//! GPG key management for DEB repositories
//!
//! This module provides functionality for downloading and managing GPG keys
//! used to verify signatures of DEB repositories.

use crate::core::errors::{IiError, Result};
use crate::core::IoResultExt;
use crate::infra::download::Downloader;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Get the default user keyring directory for storing GPG keys.
/// Prefer [`download_key_to`] with `config.keyrings_dir` so system mode
/// writes under `/etc/ii/keyrings` instead of root's home.
pub fn get_keyring_dir() -> PathBuf {
    let config_dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("~/.config"))
        .join("ii");

    config_dir.join("keyrings")
}

/// Ensure the given keyring directory exists
pub fn ensure_keyring_dir_at(keyring_dir: &Path) -> Result<PathBuf> {
    fs::create_dir_all(keyring_dir).map_err(IiError::IoError)?;
    Ok(keyring_dir.to_path_buf())
}

/// Ensure the default user keyring directory exists
pub fn ensure_keyring_dir() -> Result<PathBuf> {
    ensure_keyring_dir_at(&get_keyring_dir())
}

/// Download a GPG key into the default user keyring directory.
///
/// Prefer [`download_key_to`] with the active config's `keyrings_dir`.
pub async fn download_key(url: &str, name: &str) -> Result<PathBuf> {
    download_key_to(url, name, &get_keyring_dir()).await
}

/// Download a GPG key from a URL into a specific keyring directory.
///
/// # Arguments
/// * `url` - The URL to download the GPG key from
/// * `name` - The name to use for the saved key file (without extension)
/// * `keyrings_dir` - Target directory (e.g. `config.keyrings_dir`)
///
/// # Returns
/// The path to the downloaded key file
pub async fn download_key_to(url: &str, name: &str, keyrings_dir: &Path) -> Result<PathBuf> {
    let keyring_dir = ensure_keyring_dir_at(keyrings_dir)?;

    // Create a safe filename from repository name
    let safe_name = sanitize_filename(name);
    let key_path = keyring_dir.join(format!("{}.gpg", safe_name));
    let raw_key_path = keyring_dir.join(format!("{}.raw", safe_name));

    tracing::info!("Downloading GPG key from {} to {:?}", url, key_path);

    // Download key using Downloader
    let mut downloader = Downloader::new();
    downloader.download(url, &raw_key_path).await?;
    normalize_key_for_gpgv(&raw_key_path, &key_path)?;
    let _ = fs::remove_file(&raw_key_path);

    tracing::info!("GPG key downloaded successfully");

    Ok(key_path)
}

fn normalize_key_for_gpgv(
    raw_key_path: &std::path::Path,
    key_path: &std::path::Path,
) -> Result<()> {
    let raw_bytes = fs::read(raw_key_path).to_io_result()?;
    let is_armored = raw_bytes.starts_with(b"-----BEGIN PGP PUBLIC KEY BLOCK-----");

    if is_armored {
        let output = std::process::Command::new("gpg")
            .arg("--dearmor")
            .arg("--yes")
            .arg("--output")
            .arg(key_path.as_os_str())
            .arg(raw_key_path.as_os_str())
            .output()
            .to_io_result()?;

        if !output.status.success() {
            return Err(IiError::CommandFailed(format!(
                "failed to dearmor GPG key: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        return Ok(());
    }

    let mut file = fs::File::create(key_path).to_io_result()?;
    file.write_all(&raw_bytes).to_io_result()?;
    Ok(())
}

/// Get the path to a GPG key for a repository
///
/// # Arguments
/// * `name` - The repository name
///
/// # Returns
/// The path to the key file if it exists, None otherwise
pub fn get_key_path(name: &str) -> Option<PathBuf> {
    let keyring_dir = get_keyring_dir();
    let safe_name = sanitize_filename(name);
    let key_path = keyring_dir.join(format!("{}.gpg", safe_name));

    if key_path.exists() {
        Some(key_path)
    } else {
        None
    }
}

/// Check if a GPG key exists for a repository
///
/// # Arguments
/// * `name` - The repository name
///
/// # Returns
/// true if the key exists, false otherwise
pub fn key_exists(name: &str) -> bool {
    get_key_path(name).is_some()
}

/// Remove a GPG key for a repository
///
/// # Arguments
/// * `name` - The repository name
///
/// # Returns
/// Ok(()) if the key was removed or didn't exist, Err otherwise
pub fn remove_key(name: &str) -> Result<()> {
    if let Some(key_path) = get_key_path(name) {
        fs::remove_file(&key_path).map_err(IiError::IoError)?;
        tracing::info!("Removed GPG key for repository: {}", name);
    }
    Ok(())
}

/// List all GPG keys in the keyring directory
///
/// # Returns
/// A vector of repository names that have keys
pub fn list_keys() -> Result<Vec<String>> {
    let keyring_dir = get_keyring_dir();

    if !keyring_dir.exists() {
        return Ok(vec![]);
    }

    let mut keys = Vec::new();

    for entry in fs::read_dir(&keyring_dir).map_err(IiError::IoError)? {
        let entry = entry.map_err(IiError::IoError)?;
        let path = entry.path();

        // Only process .gpg files
        if path.extension().and_then(|s| s.to_str()) == Some("gpg") {
            if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
                keys.push(name.to_string());
            }
        }
    }

    keys.sort();
    Ok(keys)
}

/// Sanitize a filename to prevent path traversal and other security issues
///
/// # Arguments
/// * `name` - The input filename
///
/// # Returns
/// A sanitized filename safe for use as a file path
fn sanitize_filename(name: &str) -> String {
    // Remove any directory separators
    let sanitized = name.replace(['/', '\\'], "");

    // Remove any path traversal attempts
    let sanitized = sanitized.replace("..", "");

    // Remove any leading dots
    let sanitized = sanitized.trim_start_matches('.');

    // If the result is empty, use a default name
    if sanitized.is_empty() {
        "unknown".to_string()
    } else {
        sanitized.to_string()
    }
}

/// Verify a file signature using GPG (gpgv)
///
/// # Arguments
/// * `signed_file` - Path to the signed file (e.g. InRelease)
/// * `key_path` - Path to the public key to use for verification
///
/// # Returns
/// Ok(true) if valid, Ok(false) if invalid, Err if gpgv execution fails
pub fn verify_signature(signed_file: &std::path::Path, key_path: &std::path::Path) -> Result<bool> {
    // Usage: gpgv --keyring <key> <signed_file>
    let output = std::process::Command::new("gpgv")
        .arg("--keyring")
        .arg(key_path.as_os_str())
        .arg("--ignore-time-conflict") // Avoid issues with clock skew
        .arg(signed_file.as_os_str())
        .output()
        .map_err(IiError::IoError)?;

    if output.status.success() {
        Ok(true)
    } else {
        tracing::debug!(
            "GPG verification stderr for {:?}: {}",
            signed_file,
            String::from_utf8_lossy(&output.stderr)
        );
        tracing::warn!("GPG verification failed for {:?}", signed_file);
        Ok(false)
    }
}

/// Verify a detached signature using GPG (gpgv)
///
/// # Arguments
/// * `data_file` - Path to the data file (e.g. Release)
/// * `signature_file` - Path to the signature file (e.g. Release.gpg)
/// * `key_path` - Path to the public key to use for verification
///
/// # Returns
/// Ok(true) if valid, Ok(false) if invalid, Err if gpgv execution fails
pub fn verify_detached_signature(
    data_file: &std::path::Path,
    signature_file: &std::path::Path,
    key_path: &std::path::Path,
) -> Result<bool> {
    // Usage: gpgv --keyring <key> <sig_file> <data_file>
    let output = std::process::Command::new("gpgv")
        .arg("--keyring")
        .arg(key_path.as_os_str())
        .arg("--ignore-time-conflict")
        .arg(signature_file.as_os_str())
        .arg(data_file.as_os_str())
        .output()
        .map_err(IiError::IoError)?;

    if output.status.success() {
        Ok(true)
    } else {
        tracing::debug!(
            "GPG detached verification stderr for {:?}: {}",
            data_file,
            String::from_utf8_lossy(&output.stderr)
        );
        tracing::warn!("GPG detached verification failed for {:?}", data_file);
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_filename() {
        assert_eq!(sanitize_filename("my-repo"), "my-repo");
        assert_eq!(sanitize_filename("my/repo"), "myrepo");
        assert_eq!(sanitize_filename("my\\repo"), "myrepo");
        assert_eq!(sanitize_filename("../etc/passwd"), "etcpasswd");
        assert_eq!(sanitize_filename("...test"), "test");
        assert_eq!(sanitize_filename("..."), "unknown");
        assert_eq!(sanitize_filename(""), "unknown");
    }

    #[test]
    fn test_get_keyring_dir() {
        let dir = get_keyring_dir();
        assert!(dir.ends_with("ii/keyrings"));
    }
}
