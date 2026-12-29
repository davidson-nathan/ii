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
    if crate::security::Security::is_root() {
        return PathBuf::from("/etc/ii/keyrings");
    }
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
    downloader
        .download_with_progress(url, &raw_key_path)
        .await?;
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

/// Verify a signed file and return the signing key fingerprint.
pub fn verify_signature_with_fingerprint(signed_file: &Path, key_path: &Path) -> Result<String> {
    verify_gpgv(key_path, &[signed_file])
}

/// Verify an inline signature.
pub fn verify_signature(signed_file: &Path, key_path: &Path) -> Result<()> {
    verify_signature_with_fingerprint(signed_file, key_path).map(|_| ())
}

/// Verify a detached signature and return the signing key fingerprint.
pub fn verify_detached_signature_with_fingerprint(
    data_file: &Path,
    signature_file: &Path,
    key_path: &Path,
) -> Result<String> {
    verify_gpgv(key_path, &[signature_file, data_file])
}

/// Verify a detached signature.
pub fn verify_detached_signature(
    data_file: &Path,
    signature_file: &Path,
    key_path: &Path,
) -> Result<()> {
    verify_detached_signature_with_fingerprint(data_file, signature_file, key_path).map(|_| ())
}

fn verify_gpgv(key_path: &Path, files: &[&Path]) -> Result<String> {
    // Do not suppress time checks. Reject expired and revoked signatures even
    // when gpgv also emits VALIDSIG for the cryptographic signature.
    let key_path = key_path.canonicalize()?;
    let output = std::process::Command::new("gpgv")
        .arg("--status-fd")
        .arg("1")
        .arg("--keyring")
        .arg(&key_path)
        .args(files)
        .output()?;
    let status = String::from_utf8_lossy(&output.stdout);
    let mut fingerprint = None;
    let mut rejected = false;
    for line in status.lines() {
        let Some(record) = line.strip_prefix("[GNUPG:] ") else {
            continue;
        };
        let mut fields = record.split_whitespace();
        match fields.next() {
            Some("VALIDSIG") => {
                let value = fields.next().unwrap_or_default();
                if value.len() >= 40 && value.chars().all(|c| c.is_ascii_hexdigit()) {
                    fingerprint = Some(value.to_ascii_uppercase());
                }
            }
            Some(
                "BADSIG" | "ERRSIG" | "EXPSIG" | "EXPKEYSIG" | "REVKEYSIG" | "KEYEXPIRED"
                | "SIGEXPIRED" | "NO_PUBKEY",
            ) => rejected = true,
            _ => (),
        }
    }
    if !output.status.success() || rejected || fingerprint.is_none() {
        return Err(IiError::IntegrityError(format!(
            "signature verification failed for {}",
            files[0].display()
        )));
    }
    let fingerprint = fingerprint.expect("fingerprint checked above");
    check_blocklist(&key_path, fingerprint)
}

pub(crate) fn check_blocklist(key_path: &Path, fingerprint: String) -> Result<String> {
    let blocklist = key_path
        .parent()
        .unwrap_or(Path::new("."))
        .join("blocked-fingerprints");
    match fs::read_to_string(&blocklist) {
        Ok(contents)
            if contents
                .lines()
                .any(|line| line.trim().eq_ignore_ascii_case(&fingerprint)) =>
        {
            Err(IiError::IntegrityError(format!(
                "signing key {fingerprint} is blocked"
            )))
        }
        Ok(_) => Ok(fingerprint),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(fingerprint),
        Err(error) => Err(error.into()),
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
