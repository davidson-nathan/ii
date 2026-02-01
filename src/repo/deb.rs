use flate2::read::GzDecoder;
use reqwest;
use std::io::Read;

use crate::config::RepoConfig;
use crate::error::{IiError, Result};

use super::manager::PackageInfo;
use super::{SkipReason, SkippedPackage};

/// Detect the system architecture for DEB repository paths
fn detect_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "binary-amd64",
        "aarch64" => "binary-arm64",
        "arm" => "binary-armhf",
        "powerpc64" => "binary-ppc64el",
        _ => "binary-all",
    }
}

/// DEB package metadata parser
#[derive(Debug, Clone)]
pub struct DebParser;

impl DebParser {
    /// Find a specific package in the repository
    pub async fn find_package(
        &self,
        repo: &RepoConfig,
        package: &str,
    ) -> Result<Option<PackageInfo>> {
        let metadata = self.fetch_metadata(repo).await?;

        // Parse Packages.gz content
        if let Some(pkg) = self.parse_packages(&metadata, package, &repo.url) {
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
        let (dist, component) = match &repo.repo_type {
            crate::config::RepoType::Deb { dist, component } => (dist, component),
            _ => return Err(IiError::RepoParseError("Not a DEB repository".to_string())),
        };

        let packages_url = format!(
            "{}/dists/{}/{}/{}/Packages.gz",
            repo.url,
            dist,
            component,
            detect_arch()
        );

        tracing::debug!("Fetching DEB metadata from: {}", packages_url);

        let client = reqwest::Client::new();
        let response = client
            .get(&packages_url)
            .send()
            .await
            .map_err(|e| IiError::MetadataDownloadFailed(e.to_string()))?;

        if !response.status().is_success() {
            return Err(IiError::MetadataDownloadFailed(format!(
                "HTTP {}",
                response.status()
            )));
        }

        let bytes = response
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

    /// Parse Packages file and find a specific package
    fn parse_packages(&self, content: &str, target: &str, base_url: &str) -> Option<PackageInfo> {
        let (packages, _skipped) = self.parse_all_packages(content, base_url).ok()?;

        packages
            .into_iter()
            .find(|p| p.name.to_lowercase() == target.to_lowercase())
    }

    /// Parse all packages from Packages content
    fn parse_all_packages(
        &self,
        content: &str,
        base_url: &str,
    ) -> Result<(Vec<PackageInfo>, Vec<SkippedPackage>)> {
        let mut packages = Vec::new();
        let mut current_package: Option<PackageInfo> = None;
        let mut skipped_packages: Vec<SkippedPackage> = Vec::new();
        let mut skip_current_package = false;

        for line in content.lines() {
            if line.is_empty() {
                if skip_current_package {
                    // Don't add the current package if it was marked for skipping
                    skip_current_package = false;
                    current_package = None;
                    continue;
                }
                if let Some(pkg) = current_package.take() {
                    packages.push(pkg);
                }
                continue;
            }

            if let Some((key, value)) = line.split_once(':') {
                let key = key.trim();
                let value = value.trim();

                match key {
                    "Package" => {
                        if skip_current_package {
                            // Don't add the current package if it was marked for skipping
                            skip_current_package = false;
                            current_package = None;
                        }
                        if let Some(prev) = current_package.take() {
                            packages.push(prev);
                        }
                        current_package = Some(PackageInfo {
                            name: value.to_string(),
                            version: String::new(),
                            filename: String::new(),
                            sha256: None,
                            url: String::new(),
                            repo_name: String::new(),
                            dependencies: Vec::new(),
                        });
                    }
                    "Version" => {
                        if let Some(ref mut pkg) = current_package {
                            pkg.version = value.to_string();
                        }
                    }
                    "Filename" => {
                        if let Some(ref mut pkg) = current_package {
                            // Validate filename doesn't contain path traversal
                            if value.contains("..") || value.starts_with('/') {
                                let pkg_name = pkg.name.clone();
                                let filename = value.to_string();
                                tracing::warn!(
                                    "Skipping package '{}' with suspicious filename: '{}'. This could indicate a malicious repository.",
                                    pkg_name, filename
                                );
                                skipped_packages.push(SkippedPackage::with_details(
                                    pkg_name,
                                    SkipReason::PathTraversal,
                                    format!("suspicious filename: {}", filename),
                                ));
                                skip_current_package = true;
                                continue;
                            }
                            pkg.filename = value.to_string();
                            pkg.url = format!("{}/{}", base_url, value);
                        }
                    }
                    "SHA256" => {
                        if let Some(ref mut pkg) = current_package {
                            pkg.sha256 = Some(value.to_string());
                        }
                    }
                    "Depends" => {
                        if let Some(ref mut pkg) = current_package {
                            pkg.dependencies = parse_deb_depends(value);
                        }
                    }
                    _ => {}
                }
            }
        }

        // Don't forget the last package
        if skip_current_package {
            // Don't add the last package if it was marked for skipping
            current_package = None;
        }
        if let Some(pkg) = current_package {
            packages.push(pkg);
        }

        Ok((packages, skipped_packages))
    }
}

/// Parse DEB version string
pub fn parse_deb_version(version: &str) -> (String, u32) {
    let parts: Vec<&str> = version.split('-').collect();
    if parts.len() >= 2 {
        (parts[0].to_string(), parts[1].parse().unwrap_or(0))
    } else {
        (version.to_string(), 0)
    }
}

/// Parse DEB dependencies string
/// Format: "package1 (>= 1.0), package2, package3 (= 2.0)"
pub fn parse_deb_depends(depends_str: &str) -> Vec<String> {
    depends_str
        .split(',')
        .map(|dep| dep.trim())
        .filter(|dep| !dep.is_empty())
        .map(|dep| {
            // Remove version constraints like " (>= 1.0)"
            dep.split('(').next().unwrap_or(dep).trim().to_string()
        })
        .filter(|dep| !dep.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_deb_version() {
        let (ver, rel) = parse_deb_version("1.2.3-4");
        assert_eq!(ver, "1.2.3");
        assert_eq!(rel, 4);

        let (ver, rel) = parse_deb_version("1.2.3");
        assert_eq!(ver, "1.2.3");
        assert_eq!(rel, 0);
    }

    #[test]
    fn test_parse_packages_content() {
        let content = r#"Package: vim
Version: 8.2.1234-1
Filename: pool/main/v/vim/vim_8.2.1234-1_amd64.deb
SHA256: abc123

Package: curl
Version: 7.68.0-1
Filename: pool/main/c/curl/curl_7.68.0-1_amd64.deb
SHA256: def456
"#;

        let parser = DebParser;
        let (packages, skipped) = parser.parse_all_packages(content, "").unwrap();

        assert_eq!(packages.len(), 2);
        assert_eq!(packages[0].name, "vim");
        assert_eq!(packages[0].version, "8.2.1234-1");
        assert_eq!(packages[1].name, "curl");
        assert_eq!(skipped.len(), 0);
    }

    #[test]
    fn test_parse_deb_depends() {
        let deps = parse_deb_depends("libc6 (>= 2.15), libssl1.1 (>= 1.1.0), zlib1g");
        assert_eq!(deps.len(), 3);
        assert_eq!(deps[0], "libc6");
        assert_eq!(deps[1], "libssl1.1");
        assert_eq!(deps[2], "zlib1g");

        let deps = parse_deb_depends("package1");
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0], "package1");

        let deps = parse_deb_depends("");
        assert_eq!(deps.len(), 0);
    }
}
