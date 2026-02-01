use flate2::read::GzDecoder;
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use reqwest;
use std::io::Read;
use zstd;

use crate::config::RepoConfig;
use crate::error::{IiError, Result};

use super::manager::PackageInfo;
use super::{SkipReason, SkippedPackage};

/// Try to find a GPG key URL for an RPM repository by checking common locations
///
/// # Arguments
/// * `base_url` - The base URL of the repository
///
/// # Returns
/// Some(key_url) if a key is found, None otherwise
pub async fn try_find_rpm_key(base_url: &str) -> Option<String> {
    let client = reqwest::Client::new();
    
    // Common key file names and paths
    let key_paths = vec![
        "RPM-GPG-KEY",
        "RPM-GPG-KEY-$basearch",
        "gpgkey",
        "gpg-key",
        "GPG-KEY",
        "repomd.xml.key",
        "repodata/repomd.xml.key",
        "RPM-GPG-KEY-$releasever",
        "RPM-GPG-KEY-$releasever-$basearch",
    ];
    
    // Expand variables in key paths
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x86_64",
        "aarch64" => "aarch64",
        "arm" => "armhfp",
        "powerpc64" => "ppc64le",
        "s390x" => "s390x",
        _ => std::env::consts::ARCH,
    };
    
    let releasever = "38"; // Default release version
    
    for key_path in &key_paths {
        // Expand variables
        let expanded_path = key_path
            .replace("$basearch", arch)
            .replace("$releasever", releasever);
        
        let key_url = if base_url.ends_with('/') {
            format!("{}{}", base_url, expanded_path)
        } else {
            format!("{}/{}", base_url, expanded_path)
        };
        
        tracing::debug!("Trying key URL: {}", key_url);
        
        // Try to fetch the key (just check if it exists)
        match client.head(&key_url).send().await {
            Ok(response) if response.status().is_success() => {
                tracing::info!("Found GPG key at: {}", key_url);
                return Some(key_url);
            }
            _ => continue,
        }
    }
    
    None
}

/// Check if repomd.xml has a signature file (repomd.xml.asc)
///
/// # Arguments
/// * `base_url` - The base URL of the repository
///
/// # Returns
/// true if a signature file exists, false otherwise
pub async fn has_repomd_signature(base_url: &str) -> bool {
    let client = reqwest::Client::new();
    let sig_url = if base_url.ends_with('/') {
        format!("{}repodata/repomd.xml.asc", base_url)
    } else {
        format!("{}/repodata/repomd.xml.asc", base_url)
    };
    
    match client.head(&sig_url).send().await {
        Ok(response) => response.status().is_success(),
        Err(_) => false,
    }
}

/// RPM package metadata parser
#[derive(Debug, Clone)]
pub struct RpmParser;

impl RpmParser {
    /// Find a specific package in the repository
    pub async fn find_package(
        &self,
        repo: &RepoConfig,
        package: &str,
    ) -> Result<Option<PackageInfo>> {
        let metadata = self.fetch_metadata(repo).await?;

        // Parse primary.xml content
        if let Some(pkg) = self.parse_primary_xml(&metadata, package, &repo.url) {
            return Ok(Some(pkg));
        }

        Ok(None)
    }

    /// List all packages in the repository
    pub async fn list_packages(
        &self,
        repo: &RepoConfig,
    ) -> Result<(Vec<PackageInfo>, Vec<SkippedPackage>)> {
        let metadata = self.fetch_metadata(repo).await?;
        self.parse_all_packages(&metadata, &repo.url)
    }

    /// Fetch and decompress repository metadata
    pub async fn fetch_metadata(&self, repo: &RepoConfig) -> Result<String> {
        // Verify this is an RPM repository (ignore key_url field)
        match &repo.repo_type {
            crate::config::RepoType::Rpm { key_url: _ } => {
                // This is an RPM repository, continue
            }
            _ => return Err(IiError::RepoParseError("Not an RPM repository".to_string())),
        }

        let repomd_url = format!("{}/repodata/repomd.xml", repo.url);

        tracing::debug!("Fetching RPM repomd.xml from: {}", repomd_url);

        let client = reqwest::Client::new();
        let repomd_response = client
            .get(&repomd_url)
            .send()
            .await
            .map_err(|e| IiError::MetadataDownloadFailed(e.to_string()))?;

        if !repomd_response.status().is_success() {
            return Err(IiError::MetadataDownloadFailed(format!(
                "HTTP {}",
                repomd_response.status()
            )));
        }

        // Parse repomd.xml to find primary.xml location
        let repomd_content = repomd_response
            .text()
            .await
            .map_err(|e| IiError::MetadataDownloadFailed(e.to_string()))?;

        let primary_location = self.extract_primary_location(&repomd_content)?;
        
        // Build full URL for primary metadata (location may be relative or absolute)
        let primary_url = if primary_location.starts_with("http://") || primary_location.starts_with("https://") {
            primary_location
        } else {
            format!("{}/{}", repo.url, primary_location)
        };

        // Fetch primary metadata
        tracing::debug!("Fetching primary metadata from: {}", primary_url);

        let primary_response = client
            .get(&primary_url)
            .send()
            .await
            .map_err(|e| IiError::MetadataDownloadFailed(e.to_string()))?;

        if !primary_response.status().is_success() {
            return Err(IiError::MetadataDownloadFailed(format!(
                "HTTP {}",
                primary_response.status()
            )));
        }

        let bytes = primary_response
            .bytes()
            .await
            .map_err(|e| IiError::MetadataDownloadFailed(e.to_string()))?;

        // Decompress based on file extension
        let decompressed = if primary_url.ends_with(".zst") || primary_url.ends_with(".zst") {
            // Decompress zstd
            let mut decoder = zstd::stream::read::Decoder::new(&bytes[..])
                .map_err(|e| IiError::MetadataDownloadFailed(format!("zstd decompression failed: {}", e)))?;
            let mut result = String::new();
            decoder
                .read_to_string(&mut result)
                .map_err(|e| IiError::MetadataDownloadFailed(e.to_string()))?;
            result
        } else {
            // Decompress gzip (default)
            let mut decoder = GzDecoder::new(&bytes[..]);
            let mut result = String::new();
            decoder
                .read_to_string(&mut result)
                .map_err(|e| IiError::MetadataDownloadFailed(e.to_string()))?;
            result
        };

        Ok(decompressed)
    }

    /// Extract primary.xml location from repomd.xml
    fn extract_primary_location(&self, repomd: &str) -> Result<String> {
        let mut reader = Reader::from_str(repomd);
        reader.trim_text(true);
        // Configure to not check namespaces
        reader.check_end_names(false);

        let mut in_primary = false;
        let mut location = String::new();

        tracing::debug!("Parsing repomd.xml to find primary metadata location");

        loop {
            match reader.read_event() {
                Ok(Event::Start(ref e)) => {
                    // Get the local name (without namespace prefix)
                    let name_local = e.name().into_inner();
                    let name_str = String::from_utf8_lossy(&name_local).to_lowercase();

                    tracing::trace!("Processing start element: {}", name_str);

                    if name_str == "data" {
                        // Check if this is the primary data element
                        // Look for type="primary" attribute
                        for attr in e.attributes().flatten() {
                            let key_local = attr.key.into_inner();
                            let key_str = String::from_utf8_lossy(&key_local).to_lowercase();
                            let value_str = String::from_utf8_lossy(&attr.value).to_lowercase();

                            tracing::trace!("Found attribute: {}=\"{}\"", key_str, value_str);

                            if key_str == "type" && value_str == "primary" {
                                in_primary = true;
                                tracing::debug!("Found primary data element");
                                break;
                            }
                        }
                    }

                    if in_primary && name_str == "location" {
                        // Extract the href attribute
                        for attr in e.attributes().flatten() {
                            let key_local = attr.key.into_inner();
                            let key_str = String::from_utf8_lossy(&key_local).to_lowercase();

                            if key_str == "href" {
                                location = String::from_utf8_lossy(&attr.value).to_string();
                                tracing::debug!("Found primary location: {}", location);
                                break;
                            }
                        }
                    }
                }
                Ok(Event::End(ref e)) => {
                    let name_local = e.name().into_inner();
                    let name_str = String::from_utf8_lossy(&name_local).to_lowercase();

                    if name_str == "data" {
                        in_primary = false;
                    }
                }
                Ok(Event::Eof) => break,
                Err(e) => {
                    tracing::error!("XML parsing error: {}", e);
                    return Err(IiError::XmlParseError(e));
                }
                _ => {}
            }
        }

        if location.is_empty() {
            tracing::error!("Could not find primary.xml location in repomd.xml");
            return Err(IiError::RepoParseError(
                "Could not find primary.xml location in repomd.xml".to_string(),
            ));
        }

        Ok(location)
    }

    /// Parse primary.xml and find a specific package
    fn parse_primary_xml(
        &self,
        content: &str,
        target: &str,
        base_url: &str,
    ) -> Option<PackageInfo> {
        let (packages, _skipped) = self.parse_all_packages(content, base_url).ok()?;
        packages
            .into_iter()
            .find(|p| p.name.to_lowercase() == target.to_lowercase())
    }

    /// Parse all packages from primary.xml content
    fn parse_all_packages(
        &self,
        content: &str,
        base_url: &str,
    ) -> Result<(Vec<PackageInfo>, Vec<SkippedPackage>)> {
        let mut reader = Reader::from_str(content);
        reader.trim_text(true);

        let mut packages = Vec::new();
        let mut current_package: Option<PackageInfo> = None;
        let mut in_package = false;
        let mut skipped_packages: Vec<SkippedPackage> = Vec::new();

        loop {
            match reader.read_event() {
                Ok(Event::Start(ref e)) => {
                    if e.name().into_inner() == b"package" {
                        in_package = true;
                        current_package = Some(PackageInfo {
                            name: String::new(),
                            version: String::new(),
                            filename: String::new(),
                            sha256: None,
                            url: String::new(),
                            repo_name: String::new(),
                            dependencies: Vec::new(),
                        });
                    }
                    if in_package && e.name().into_inner() == b"name" {
                        if let Ok(Event::Text(text)) = reader.read_event() {
                            if let Some(ref mut pkg) = current_package {
                                pkg.name = text.unescape().unwrap_or_default().to_string();
                            }
                        }
                    }
                    if in_package && e.name().into_inner() == b"version" {
                        if let Some(attr) = e
                            .attributes()
                            .find(|a| a.as_ref().unwrap().key.into_inner() == b"ver")
                        {
                            if let Some(ref mut pkg) = current_package {
                                pkg.version =
                                    String::from_utf8_lossy(&attr.as_ref().unwrap().value)
                                        .to_string();
                            }
                        }
                    }
                    if in_package && e.name().into_inner() == b"location" {
                        if let Some(attr) = e
                            .attributes()
                            .find(|a| a.as_ref().unwrap().key.into_inner() == b"href")
                        {
                            if let Some(ref mut pkg) = current_package {
                                let filename =
                                    String::from_utf8_lossy(&attr.as_ref().unwrap().value)
                                        .to_string();
                                // Validate filename doesn't contain path traversal
                                if filename.contains("..") || filename.starts_with('/') {
                                    let pkg_name = pkg.name.clone();
                                    tracing::warn!(
                                        "Skipping package '{}' with suspicious filename: '{}'. This could indicate a malicious repository.",
                                        pkg_name, filename
                                    );
                                    skipped_packages.push(SkippedPackage::with_details(
                                        pkg_name,
                                        SkipReason::PathTraversal,
                                        format!("suspicious filename: {}", filename),
                                    ));
                                    current_package = None;
                                    in_package = false;
                                    continue;
                                }
                                pkg.filename = filename;
                                pkg.url = format!("{}/{}", base_url, pkg.filename);
                            }
                        }
                    }
                    if in_package && e.name().into_inner() == b"checksum" {
                        if let Some(attr) = e
                            .attributes()
                            .find(|a| a.as_ref().unwrap().key.into_inner() == b"type")
                        {
                            if attr.as_ref().unwrap().value.as_ref() == b"sha256" {
                                if let Ok(Event::Text(text)) = reader.read_event() {
                                    if let Some(ref mut pkg) = current_package {
                                        pkg.sha256 =
                                            Some(text.unescape().unwrap_or_default().to_string());
                                    }
                                }
                            }
                        }
                    }
                    if in_package && e.name().into_inner() == b"rpm:requires" {
                        if let Ok(Event::Text(text)) = reader.read_event() {
                            if let Some(ref mut pkg) = current_package {
                                let dep_name = text.unescape().unwrap_or_default().to_string();
                                // Filter out version constraints and keep only package names
                                let dep = dep_name
                                    .split_whitespace()
                                    .next()
                                    .unwrap_or(&dep_name)
                                    .to_string();
                                // Skip rpmlib dependencies and other system dependencies
                                if !dep.starts_with("rpmlib(")
                                    && !dep.starts_with("rtld(")
                                    && !dep.starts_with("config(")
                                {
                                    pkg.dependencies.push(dep);
                                }
                            }
                        }
                    }
                }
                Ok(Event::End(ref e)) => {
                    if e.name().into_inner() == b"package" {
                        if let Some(pkg) = current_package.take() {
                            packages.push(pkg);
                        }
                        in_package = false;
                    }
                }
                Ok(Event::Eof) => break,
                Err(e) => return Err(IiError::XmlParseError(e)),
                _ => {}
            }
        }

        Ok((packages, skipped_packages))
    }
}

/// Synchronous wrapper for RpmParser::find_package
pub fn rpm_find_package_sync(repo: &RepoConfig, package: &str) -> Result<Option<PackageInfo>> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| crate::error::IiError::Unknown("No tokio runtime available".to_string()))?
        .block_on(async {
            let parser = RpmParser;
            parser.find_package(repo, package).await
        })
}

/// Synchronous wrapper for RpmParser::list_packages
pub fn rpm_list_packages_sync(repo: &RepoConfig) -> Result<(Vec<PackageInfo>, Vec<SkippedPackage>)> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| crate::error::IiError::Unknown("No tokio runtime available".to_string()))?
        .block_on(async {
            let parser = RpmParser;
            parser.list_packages(repo).await
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_primary_xml_content() {
        let content = r#"<?xml version="1.0" encoding="utf-8"?>
<metadata packages="2">
  <package type="rpm">
    <name>vim</name>
    <arch>x86_64</arch>
    <version ver="8.2"></version>
    <checksum type="sha256">abc123def456</checksum>
    <summary>Vim editor</summary>
    <location href="Packages/vim-8.2.x86_64.rpm"/>
  </package>
  <package type="rpm">
    <name>curl</name>
    <arch>x86_64</arch>
    <version ver="7.68"></version>
    <checksum type="sha256">def456abc123</checksum>
    <summary>Curl utility</summary>
    <location href="Packages/curl-7.68.x86_64.rpm"/>
  </package>
</metadata>
"#;

        let parser = RpmParser;
        let (packages, skipped) = parser.parse_all_packages(content, "").unwrap();

        assert_eq!(packages.len(), 2);
        assert_eq!(packages[0].name, "vim");
        assert_eq!(packages[0].version, "8.2");
        assert_eq!(packages[1].name, "curl");
        assert_eq!(packages[1].version, "7.68");
        assert_eq!(skipped.len(), 0);
    }
}
