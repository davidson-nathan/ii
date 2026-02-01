use flate2::read::GzDecoder;
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use reqwest;
use std::io::Read;

use crate::config::RepoConfig;
use crate::error::{IiError, Result};

use super::manager::PackageInfo;
use super::{SkipReason, SkippedPackage};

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

        let primary_url = self.extract_primary_location(&repomd_content)?;

        // Fetch primary.xml.gz
        tracing::debug!("Fetching primary.xml.gz from: {}", primary_url);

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

        // Decompress gzip
        let mut decoder = GzDecoder::new(&bytes[..]);
        let mut decompressed = String::new();
        decoder
            .read_to_string(&mut decompressed)
            .map_err(|e| IiError::MetadataDownloadFailed(e.to_string()))?;

        Ok(decompressed)
    }

    /// Extract primary.xml location from repomd.xml
    fn extract_primary_location(&self, repomd: &str) -> Result<String> {
        let mut reader = Reader::from_str(repomd);
        reader.trim_text(true);

        let mut in_primary = false;
        let mut location = String::new();

        loop {
            match reader.read_event() {
                Ok(Event::Start(ref e)) => {
                    if e.name().into_inner() == b"data" {
                        if let Some(_attr) = e.attributes().find(|a| {
                            a.as_ref().unwrap().key.into_inner() == b"name"
                                && a.as_ref().unwrap().value.as_ref() == b"primary"
                        }) {
                            in_primary = true;
                        }
                    }
                    if in_primary && e.name().into_inner() == b"location" {
                        if let Some(attr) = e
                            .attributes()
                            .find(|a| a.as_ref().unwrap().key.into_inner() == b"href")
                        {
                            location =
                                String::from_utf8_lossy(&attr.as_ref().unwrap().value).to_string();
                        }
                    }
                }
                Ok(Event::End(ref e)) => {
                    if e.name().into_inner() == b"data" {
                        in_primary = false;
                    }
                }
                Ok(Event::Eof) => break,
                Err(e) => return Err(IiError::XmlParseError(e)),
                _ => {}
            }
        }

        if location.is_empty() {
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
