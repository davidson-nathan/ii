//! GPG key management for DEB repositories
//!
//! This module provides functionality for downloading and managing GPG keys
//! used to verify signatures of DEB repositories.

use crate::infra::download::Downloader;
use crate::core::errors::{IiError, Result};
use std::fs;
use std::path::PathBuf;

/// Get the keyring directory for storing GPG keys
pub fn get_keyring_dir() -> PathBuf {
    // Use the same config directory as the rest of ii
    let config_dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("~/.config"))
        .join("ii");

    config_dir.join("keyrings")
}

/// Ensure the keyring directory exists
pub fn ensure_keyring_dir() -> Result<PathBuf> {
    let keyring_dir = get_keyring_dir();
    fs::create_dir_all(&keyring_dir).map_err(|e| IiError::IoError(e))?;
    Ok(keyring_dir)
}

/// Download a GPG key from a URL and save it to the keyring directory
///
/// # Arguments
/// * `url` - The URL to download the GPG key from
/// * `name` - The name to use for the saved key file (without extension)
///
/// # Returns
/// The path to the downloaded key file
///
/// # Example
/// ```no_run
/// use ii::gpg::download_key;
/// # use ii::error::IiError;
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # tokio::runtime::Runtime::new().unwrap().block_on(async {
/// let key_path = download_key(
///     "https://example.com/key.gpg",
///     "my-repo"
/// ).await?;
/// println!("Key saved to: {:?}", key_path);
/// # Ok(())
/// # })
/// # }
/// ```
pub async fn download_key(url: &str, name: &str) -> Result<PathBuf> {
    // Ensure keyring directory exists
    let keyring_dir = ensure_keyring_dir()?;

    // Create a safe filename from repository name
    let safe_name = sanitize_filename(name);
    let key_path = keyring_dir.join(format!("{}.gpg", safe_name));

    tracing::info!("Downloading GPG key from {} to {:?}", url, key_path);

    // Download key using Downloader
    let mut downloader = Downloader::new();
    downloader.download(url, &key_path).await?;

    tracing::info!("GPG key downloaded successfully");

    Ok(key_path)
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
        fs::remove_file(&key_path).map_err(|e| IiError::IoError(e))?;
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

    for entry in fs::read_dir(&keyring_dir).map_err(|e| IiError::IoError(e))? {
        let entry = entry.map_err(|e| IiError::IoError(e))?;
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
    let sanitized = name.replace('/', "").replace('\\', "");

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
        .map_err(|e| IiError::IoError(e))?;

    if output.status.success() {
        Ok(true)
    } else {
        tracing::warn!("GPG verification failed for {:?}: {}", signed_file, String::from_utf8_lossy(&output.stderr));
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
    key_path: &std::path::Path
) -> Result<bool> {
    // Usage: gpgv --keyring <key> <sig_file> <data_file>
    let output = std::process::Command::new("gpgv")
        .arg("--keyring")
        .arg(key_path.as_os_str())
        .arg("--ignore-time-conflict")
        .arg(signature_file.as_os_str())
        .arg(data_file.as_os_str())
        .output()
        .map_err(|e| IiError::IoError(e))?;

    if output.status.success() {
        Ok(true)
    } else {
        tracing::warn!("GPG detached verification failed for {:?}: {}", data_file, String::from_utf8_lossy(&output.stderr));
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
