//! RPM .repo file parser
//!
//! This module provides functionality for parsing .repo files used by
//! RPM-based distributions (Fedora, RHEL, CentOS, etc.) to define
//! repository configurations.

use crate::core::errors::{IiError, Result};

/// Represents a single repository entry from a .repo file
#[derive(Debug, Clone)]
pub struct RepoFileEntry {
    /// Repository identifier (from [section] header)
    pub name: String,
    /// Repository name/description
    pub display_name: Option<String>,
    /// Base URL for the repository
    pub baseurl: String,
    /// Optional GPG key URL
    pub gpgkey: Option<String>,
    /// Whether the repository is enabled
    pub enabled: bool,
    /// Whether GPG checking is enabled
    pub gpgcheck: bool,
    /// Optional metadata expiration (in seconds)
    pub metadata_expire: Option<String>,
}

/// Parse a .repo file content and extract repository entries
///
/// # Arguments
/// * `content` - The content of the .repo file
///
/// # Returns
/// A vector of RepoFileEntry structs representing each repository section
///
/// # Example
/// ```no_run
/// use ii::repo::rpm_repo_parser::parse_repo_file;
///
/// let content = r#"
/// [mullvad]
/// name=Mullvad VPN repository
/// baseurl=https://repository.mullvad.net/rpm/stable/$basearch/
/// enabled=1
/// gpgcheck=1
/// gpgkey=https://repository.mullvad.net/rpm/mullvad-keyring.asc
/// "#;
///
/// let entries = parse_repo_file(content).unwrap();
/// assert_eq!(entries.len(), 1);
/// assert_eq!(entries[0].name, "mullvad");
/// ```
pub fn parse_repo_file(content: &str) -> Result<Vec<RepoFileEntry>> {
    let mut entries = Vec::new();
    let mut current_entry: Option<RepoFileEntry> = None;

    for line in content.lines() {
        let line = line.trim();

        // Skip empty lines and comments
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        // Check for section header [name]
        if let Some(section_name) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            // Save previous entry if exists
            if let Some(entry) = current_entry.take() {
                entries.push(entry);
            }

            // Start new entry
            current_entry = Some(RepoFileEntry {
                name: section_name.to_string(),
                display_name: None,
                baseurl: String::new(),
                gpgkey: None,
                enabled: true, // Default to enabled
                gpgcheck: true, // Default to gpgcheck=1
                metadata_expire: None,
            });
            continue;
        }

        // Parse key=value pairs
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim().to_lowercase();
            let value = value.trim().to_string();

            if let Some(ref mut entry) = current_entry {
                match key.as_str() {
                    "name" => {
                        entry.display_name = Some(value);
                    }
                    "baseurl" => {
                        entry.baseurl = expand_variables(&value);
                    }
                    "gpgkey" => {
                        entry.gpgkey = Some(value);
                    }
                    "enabled" => {
                        entry.enabled = value == "1" || value.to_lowercase() == "true";
                    }
                    "gpgcheck" => {
                        entry.gpgcheck = value == "1" || value.to_lowercase() == "true";
                    }
                    "metadata_expire" => {
                        entry.metadata_expire = Some(value);
                    }
                    _ => {
                        // Ignore unknown keys
                        tracing::trace!("Unknown .repo file key: {}", key);
                    }
                }
            }
        }
    }

    // Don't forget the last entry
    if let Some(entry) = current_entry {
        entries.push(entry);
    }

    if entries.is_empty() {
        return Err(IiError::RepoParseError(
            "No repository entries found in .repo file".to_string(),
        ));
    }

    Ok(entries)
}

/// Expand common RPM variables in URLs
///
/// # Arguments
/// * `url` - The URL potentially containing variables
///
/// # Returns
/// The URL with variables expanded to their current values
fn expand_variables(url: &str) -> String {
    let mut result = url.to_string();

    // Expand $basearch
    if result.contains("$basearch") {
        let arch = std::env::consts::ARCH;
        let rpm_arch = match arch {
            "x86_64" => "x86_64",
            "aarch64" => "aarch64",
            "arm" => "armhfp",
            "powerpc64" => "ppc64le",
            "s390x" => "s390x",
            _ => arch,
        };
        result = result.replace("$basearch", rpm_arch);
    }

    // Expand $releasever (use a default since we can't detect it reliably)
    if result.contains("$releasever") {
        // Use a common default - users may need to specify manually
        result = result.replace("$releasever", "38");
    }

    // Expand $YAMLD_BUILD (used by some repos)
    if result.contains("$YAMLD_BUILD") {
        result = result.replace("$YAMLD_BUILD", "1");
    }

    result
}

/// Get the base URL from a .repo file URL
///
/// This is a convenience function that downloads and parses a .repo file
/// and returns the base URL of the first repository entry.
///
/// # Arguments
/// * `repo_url` - URL to the .repo file
///
/// # Returns
/// A tuple of (base_url, gpg_key_url) from the first entry
pub async fn extract_repo_info_from_url(repo_url: &str) -> Result<(String, Option<String>)> {
    let client = reqwest::Client::new();
    let response = client
        .get(repo_url)
        .send()
        .await
        .map_err(|e| IiError::DownloadFailed(format!("Failed to download .repo file: {}", e)))?;

    if !response.status().is_success() {
        return Err(IiError::DownloadFailed(format!(
            "HTTP {} when fetching .repo file",
            response.status()
        )));
    }

    let content = response
        .text()
        .await
        .map_err(|e| IiError::DownloadFailed(format!("Failed to read .repo file: {}", e)))?;

    let entries = parse_repo_file(&content)?;

    // Return the first entry's info
    let entry = entries
        .first()
        .ok_or_else(|| IiError::RepoParseError("No entries in .repo file".to_string()))?;

    if entry.baseurl.is_empty() {
        return Err(IiError::RepoParseError(
            "No baseurl found in .repo file".to_string(),
        ));
    }

    Ok((entry.baseurl.clone(), entry.gpgkey.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_repo_file() {
        let content = r#"
[mullvad]
name=Mullvad VPN repository
baseurl=https://repository.mullvad.net/rpm/stable/$basearch/
enabled=1
gpgcheck=1
gpgkey=https://repository.mullvad.net/rpm/mullvad-keyring.asc
"#;

        let entries = parse_repo_file(content).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "mullvad");
        assert_eq!(
            entries[0].display_name.as_ref().unwrap(),
            "Mullvad VPN repository"
        );
        assert!(!entries[0].baseurl.contains("$basearch"));
        assert!(entries[0].baseurl.contains("https://repository.mullvad.net/rpm/stable/"));
        assert_eq!(entries[0].enabled, true);
        assert_eq!(entries[0].gpgcheck, true);
        assert_eq!(
            entries[0].gpgkey.as_ref().unwrap(),
            "https://repository.mullvad.net/rpm/mullvad-keyring.asc"
        );
    }

    #[test]
    fn test_parse_multiple_entries() {
        let content = r#"
[repo1]
name=Repository 1
baseurl=https://example.com/repo1/
enabled=1

[repo2]
name=Repository 2
baseurl=https://example.com/repo2/
enabled=0
gpgkey=https://example.com/repo2/key.asc
"#;

        let entries = parse_repo_file(content).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "repo1");
        assert_eq!(entries[1].name, "repo2");
        assert_eq!(entries[0].enabled, true);
        assert_eq!(entries[1].enabled, false);
        assert!(entries[0].gpgkey.is_none());
        assert!(entries[1].gpgkey.is_some());
    }

    #[test]
    fn test_parse_with_comments() {
        let content = r#"
# This is a comment
[mullvad]
name=Mullvad VPN repository
baseurl=https://repository.mullvad.net/rpm/stable/$basearch/
# Another comment
enabled=1
gpgcheck=1
gpgkey=https://repository.mullvad.net/rpm/mullvad-keyring.asc
"#;

        let entries = parse_repo_file(content).unwrap();
        assert_eq!(entries.len(), 1);
    }

    #[test]
    fn test_expand_variables() {
        let url = "https://example.com/$basearch/os/";
        let expanded = expand_variables(url);
        assert!(expanded.contains(std::env::consts::ARCH));
        assert!(!expanded.contains("$basearch"));
    }

    #[test]
    fn test_parse_empty_file() {
        let content = "";
        let result = parse_repo_file(content);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_no_baseurl() {
        let content = r#"
[mullvad]
name=Mullvad VPN repository
enabled=1
"#;

        let entries = parse_repo_file(content).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].baseurl, "");
    }
}
