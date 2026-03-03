use flate2::read::GzDecoder;
use regex::Regex;
use reqwest;
use reqwest::header;
use std::io::Read;
use std::time::Duration;

use crate::config::RepoConfig;
use crate::core::errors::{IiError, Result};

use super::manager::PackageInfo;
use super::{SkipReason, SkippedPackage};

pub mod install;

// Constants for DEB key detection
const USER_AGENT: &str = "apt/2.4.9 (Linux) ii-package-manager";
const TIMEOUT_SECS: u64 = 10;
const KEY_DETECTION_TIMEOUT_SECS: u64 = 3; // Shorter timeout for key detection

/// Build a configured HTTP client for DEB operations
fn build_client() -> reqwest::Client {
    let mut headers = header::HeaderMap::new();
    headers.insert(
        header::USER_AGENT,
        header::HeaderValue::from_static(USER_AGENT),
    );

    reqwest::Client::builder()
        .default_headers(headers)
        .timeout(Duration::from_secs(TIMEOUT_SECS))
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

/// Build a configured HTTP client with shorter timeout for key detection
fn build_key_detection_client() -> reqwest::Client {
    let mut headers = header::HeaderMap::new();
    headers.insert(
        header::USER_AGENT,
        header::HeaderValue::from_static(USER_AGENT),
    );

    reqwest::Client::builder()
        .default_headers(headers)
        .timeout(Duration::from_secs(KEY_DETECTION_TIMEOUT_SECS))
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

/// Get the parent URL by removing the last path component
/// e.g., "https://example.com/repo/projects/" -> "https://example.com/repo/"
fn get_parent_url(url: &str) -> Option<String> {
    let url = url.trim_end_matches('/');
    if url.is_empty() {
        return None;
    }

    // Find the last slash that's not the protocol separator
    if let Some(pos) = url.rfind('/') {
        if pos > 8 {
            // After "https://"
            return Some(format!("{}/", &url[..pos]));
        }
    }
    None
}

/// Helper to extract potential key files from an HTML directory listing
fn scan_for_keys_in_html(html: &str) -> Vec<String> {
    let mut candidates = Vec::new();

    // Look for href links to files that might be keys
    // Matches .asc, .key, .gpg extensions or files containing common key patterns
    let re = match Regex::new(
        r#"href=["']([^"']+\.(?:asc|key|gpg)|repo-signing-key[^"']*|repository-key[^"']*|archive-key[^"']*|RPM-GPG-KEY[^"']*|GPG-KEY[^"']*|[^"']*gpgkey[^"']*)["']"#,
    ) {
        Ok(re) => re,
        Err(_) => return Vec::new(),
    };

    for cap in re.captures_iter(html) {
        if let Some(m) = cap.get(1) {
            candidates.push(m.as_str().to_string());
        }
    }

    candidates.sort();
    candidates.dedup();
    candidates
}

/// Check if a URL is a valid DEB repository by looking for InRelease or Release.gpg
async fn is_valid_deb_repo(client: &reqwest::Client, url: &str, dist: &str) -> bool {
    let base_url = url.trim_end_matches('/');

    // Try InRelease first (embedded signature)
    let inrelease_url = format!("{}/dists/{}/InRelease", base_url, dist);
    tracing::debug!("Checking for InRelease at: {}", inrelease_url);

    match client.get(&inrelease_url).send().await {
        Ok(response) if response.status().is_success() => {
            tracing::info!("Found InRelease file at: {}", inrelease_url);
            return true;
        }
        Ok(response) => {
            tracing::trace!(
                "InRelease not found at {} (HTTP {})",
                inrelease_url,
                response.status()
            );
        }
        Err(e) => {
            tracing::trace!(
                "Failed to check InRelease at {} (Error: {})",
                inrelease_url,
                e
            );
        }
    }

    // Try Release.gpg (detached signature)
    let release_gpg_url = format!("{}/dists/{}/Release.gpg", base_url, dist);
    tracing::debug!("Checking for Release.gpg at: {}", release_gpg_url);

    match client.get(&release_gpg_url).send().await {
        Ok(response) if response.status().is_success() => {
            tracing::info!("Found Release.gpg file at: {}", release_gpg_url);
            return true;
        }
        Ok(response) => {
            tracing::trace!(
                "Release.gpg not found at {} (HTTP {})",
                release_gpg_url,
                response.status()
            );
        }
        Err(e) => {
            tracing::trace!(
                "Failed to check Release.gpg at {} (Error: {})",
                release_gpg_url,
                e
            );
        }
    }

    // Also try checking for just Release file (some repos have unsigned metadata)
    let release_url = format!("{}/dists/{}/Release", base_url, dist);
    match client.get(&release_url).send().await {
        Ok(response) if response.status().is_success() => {
            tracing::info!("Found Release file at: {}", release_url);
            return true;
        }
        _ => {}
    }

    tracing::debug!("No valid DEB repository metadata found for URL: {}", url);
    false
}

/// Try to find a GPG key URL for a DEB repository by checking common locations
///
/// # Arguments
/// * `base_url` - The base URL of the repository
/// * `dist` - The distribution name (e.g., "jammy", "stable")
///
/// # Returns
/// Some(key_url) if a key is found, None otherwise
pub async fn try_find_deb_key(base_url: &str, dist: &str) -> Option<String> {
    tracing::info!(
        "Starting GPG key detection for DEB repository: {}",
        base_url
    );
    let client = build_key_detection_client();

    // Standard locations and names for DEB keys
    // PRIORITIZED: Most common paths first for faster detection
    let standard_names = vec![
        // Most common patterns (based on real-world usage)
        "doc/repo-signing-key.gpg", // Google Cloud APT repos, many cloud providers
        "doc/repository-key.asc",   // Common documentation subdirectory pattern
        "repository-key.asc",       // Direct root - very common
        "RPM-GPG-KEY",              // DNF/YUM compatible repos
        "gpgkey",                   // Common key filename
        // All other paths (kept for compatibility)
        "archive-key.asc",
        "gpg-key",
        "debian-key.gpg",
        "keyring.gpg",
        "Release.key",
        "Release.gpg",
        "debian-archive-keyring.gpg",
        "repo-signing-key.gpg",
        "signing-key.gpg",
        "public.key",
        "gpg-pubkey",
        "doc/archive-key.asc",
        "doc/gpg-key",
        "keyrings/repository-key.asc",
        "keyrings/archive-key.asc",
        "keyrings/repo-key.gpg",
        "keys/repository-key.asc",
        "keys/repo-signing-key.gpg",
        "gpg/repository-key.asc",
        "gpg/repo-signing-key.gpg",
        "gpg-key",
        "GPG-KEY",
        "repomd.xml.key",
    ];

    // Collect URLs to search (Base + Parents) - REDUCED TO 4 LEVELS
    let mut search_urls = Vec::new();
    search_urls.push(base_url.trim_end_matches('/').to_string());

    let mut current = base_url.to_string();
    for _ in 0..4 {
        // Reduced from 5 to 4
        if let Some(parent) = get_parent_url(&current) {
            let p = parent.trim_end_matches('/').to_string();
            if !search_urls.contains(&p) {
                // EARLY EXIT: Check if this parent is a valid DEB repo
                // If we find a valid repo, stop adding more parents
                if is_valid_deb_repo(&client, &p, dist).await {
                    tracing::info!(
                        "Found valid DEB repo at parent level {}, stopping parent traversal",
                        search_urls.len()
                    );
                    search_urls.push(p.clone());
                    break;
                }
                search_urls.push(p.clone());
            }
            current = parent;
        } else {
            break;
        }
    }

    tracing::debug!(
        "Will search for keys at {} URLs: {:?}",
        search_urls.len(),
        search_urls
    );

    // Phase 1: Fast check for standard keys
    tracing::info!(
        "Phase 1: Checking {} standard key names",
        standard_names.len()
    );
    for url in &search_urls {
        for name in &standard_names {
            let key_url = if url.ends_with('/') {
                format!("{}{}", url, name)
            } else {
                format!("{}/{}", url, name)
            };

            tracing::debug!("Checking for key at: {}", key_url);

            // Use GET with shorter timeout (some mirrors/CDNs block HEAD)
            if let Ok(resp) = client.get(&key_url).send().await {
                if resp.status().is_success() {
                    tracing::info!("Found standard GPG key: {}", key_url);
                    return Some(key_url);
                } else {
                    tracing::trace!("Key not found at {} (HTTP {})", key_url, resp.status());
                }
            } else {
                tracing::trace!("Failed to check key at {}", key_url);
            }
        }
    }

    // Phase 2: Dynamic Discovery (Scraping) - ONLY if standard paths fail
    tracing::info!("Phase 2: Standard keys not found, attempting directory scraping...");

    for url in &search_urls {
        tracing::trace!("Scraping {} for key files", url);

        match client.get(url).send().await {
            Ok(resp) if resp.status().is_success() => {
                // Ensure we are looking at HTML (directory listing)
                if let Some(ct) = resp.headers().get(header::CONTENT_TYPE) {
                    let ct_str = ct.to_str().unwrap_or("");
                    tracing::trace!("Content-Type for {}: {}", url, ct_str);
                    if !ct_str.contains("text/html") {
                        tracing::trace!("Skipping {} - not HTML content", url);
                        continue;
                    }
                }

                if let Ok(html) = resp.text().await {
                    let candidates = scan_for_keys_in_html(&html);
                    tracing::trace!("Found {} candidate key files in {}", candidates.len(), url);

                    for filename in candidates {
                        let key_url = if url.ends_with('/') {
                            format!("{}{}", url, filename)
                        } else {
                            format!("{}/{}", url, filename)
                        };
                        tracing::info!("Found candidate key via scraping: {}", key_url);

                        // Verify it exists and looks accessible
                        if let Ok(check) = client.get(&key_url).send().await {
                            if check.status().is_success() {
                                tracing::info!("Successfully verified key at: {}", key_url);
                                return Some(key_url);
                            } else {
                                tracing::trace!(
                                    "Candidate key verification failed at {} (HTTP {})",
                                    key_url,
                                    check.status()
                                );
                            }
                        }
                    }
                } else {
                    tracing::trace!("Failed to read HTML content from {}", url);
                }
            }
            Ok(resp) => {
                tracing::trace!("Failed to scrape {} (HTTP {})", url, resp.status());
            }
            Err(e) => {
                tracing::trace!("Failed to scrape {} (Error: {})", url, e);
            }
        }
    }

    tracing::warn!("GPG key detection failed for: {}", base_url);
    None
}

/// Check if a DEB repository has a signed Release or InRelease file
///
/// # Arguments
/// * `base_url` - The base URL of the repository
/// * `dist` - The distribution name (e.g., "jammy", "stable")
///
/// # Returns
/// true if the repository is signed, false otherwise
pub async fn has_deb_signature(base_url: &str, dist: &str) -> bool {
    let client = reqwest::Client::new();

    // Try InRelease first (embedded signature)
    let inrelease_url = if base_url.ends_with('/') {
        format!("{}dists/{}/InRelease", base_url.trim_end_matches('/'), dist)
    } else {
        format!("{}/dists/{}/InRelease", base_url, dist)
    };

    match client.head(&inrelease_url).send().await {
        Ok(response) if response.status().is_success() => {
            tracing::debug!("Found InRelease file at: {}", inrelease_url);
            return true;
        }
        _ => {}
    }

    // Try Release.gpg (detached signature)
    let release_gpg_url = if base_url.ends_with('/') {
        format!(
            "{}dists/{}/Release.gpg",
            base_url.trim_end_matches('/'),
            dist
        )
    } else {
        format!("{}/dists/{}/Release.gpg", base_url, dist)
    };

    match client.head(&release_gpg_url).send().await {
        Ok(response) if response.status().is_success() => {
            tracing::debug!("Found Release.gpg file at: {}", release_gpg_url);
            true
        }
        _ => false,
    }
}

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
        repo_name: &str,
        package: &str,
    ) -> Result<Option<PackageInfo>> {
        // Suppress GPG warnings during search operations to avoid noise
        // when searching through multiple repos for a package
        let metadata = self.fetch_metadata_with_options(repo, true).await?;

        // Parse Packages.gz content
        if let Some(mut pkg) = self.parse_packages(&metadata, package, &repo.url) {
            pkg.repo_name = repo_name.to_string();
            return Ok(Some(pkg));
        }

        Ok(None)
    }

    /// List all packages in the repository
    pub async fn list_packages(
        &self,
        repo: &RepoConfig,
        repo_name: &str,
    ) -> Result<(Vec<PackageInfo>, Vec<SkippedPackage>)> {
        // Also suppress GPG warnings during list operations
        let metadata = self.fetch_metadata_with_options(repo, true).await?;
        let (mut packages, skipped) = self.parse_all_packages(&metadata, &repo.url)?;
        // Set repo_name for all packages
        for pkg in &mut packages {
            pkg.repo_name = repo_name.to_string();
        }
        Ok((packages, skipped))
    }

    /// Fetch and verify repository metadata (with full warnings)
    pub async fn fetch_metadata(&self, repo: &RepoConfig) -> Result<String> {
        self.fetch_metadata_with_options(repo, false).await
    }

    /// Fetch and verify repository metadata with options
    ///
    /// # Arguments
    /// * `repo` - The repository configuration
    /// * `suppress_warnings` - If true, suppress GPG verification warnings (useful for search operations)
    pub async fn fetch_metadata_with_options(
        &self,
        repo: &RepoConfig,
        suppress_warnings: bool,
    ) -> Result<String> {
        let (dist, component) = match &repo.repo_type {
            crate::config::RepoType::Deb {
                dist,
                component,
                key_url: _,
            } => (dist, component),
            _ => return Err(IiError::RepoParseError("Not a DEB repository".to_string())),
        };

        // Paths setup
        let base_url = repo.url.trim_end_matches('/');
        let arch = detect_arch();
        // The path inside Release file is usually "component/binary-arch/Packages.gz" (checking standard debian repo layout)
        // e.g. "main/binary-amd64/Packages.gz" or "main/binary-amd64/Packages"
        let packages_rel_path = format!("{}/{}/Packages.gz", component, arch);

        // We will download metadata to a temporary directory for verification
        let temp_dir = tempfile::Builder::new()
            .prefix("ii-metadata-")
            .tempdir()
            .map_err(IiError::IoError)?;
        let temp_path = temp_dir.path();

        let client = build_client();
        let mut verified_meta_checksum: Option<String> = None;
        let mut verification_active = false;

        // --- GPG VERIFICATION ---
        // Check if we have a key for this repo
        if crate::infra::gpg::key_exists(&repo.name) {
            if !suppress_warnings {
                tracing::info!("Verifying signatures for repo '{}'...", repo.name);
            }
            verification_active = true;
            let key_path = crate::infra::gpg::get_key_path(&repo.name).ok_or_else(|| {
                IiError::RepoNotFound(format!("GPG key for repo '{}'", repo.name))
            })?;

            // Try InRelease (Signed inline)
            let inrelease_url = format!("{}/dists/{}/InRelease", base_url, dist);
            let inrelease_path = temp_path.join("InRelease");

            let mut inrelease_ok = false;

            // Download InRelease
            tracing::debug!("Attempting InRelease verification from: {}", inrelease_url);
            if let Ok(resp) = client.get(&inrelease_url).send().await {
                if resp.status().is_success() {
                    if let Ok(content) = resp.bytes().await {
                        if std::fs::write(&inrelease_path, &content).is_ok() {
                            if crate::infra::gpg::verify_signature(&inrelease_path, &key_path)
                                .unwrap_or(false)
                            {
                                if !suppress_warnings {
                                    tracing::info!("InRelease signature verified successfully.");
                                }
                                let content_str = String::from_utf8_lossy(&content);
                                verified_meta_checksum = Self::parse_release_file_checksum(
                                    &content_str,
                                    &packages_rel_path,
                                );
                                inrelease_ok = true;
                            } else if suppress_warnings {
                                tracing::debug!("InRelease signature verification FAILED.");
                            } else {
                                tracing::warn!("InRelease signature verification FAILED.");
                            }
                        }
                    }
                }
            }

            // If InRelease failed, try legacy Release + Release.gpg
            if !inrelease_ok {
                tracing::debug!("InRelease failed, trying Release + Release.gpg");
                let release_url = format!("{}/dists/{}/Release", base_url, dist);
                let release_gpg_url = format!("{}/dists/{}/Release.gpg", base_url, dist);
                let release_path = temp_path.join("Release");
                let release_gpg_path = temp_path.join("Release.gpg");

                // Download Release
                let release_content = match client.get(&release_url).send().await {
                    Ok(resp) if resp.status().is_success() => {
                        let content = resp.bytes().await.map_err(IiError::HttpError)?;
                        std::fs::write(&release_path, &content).map_err(IiError::IoError)?;
                        content
                    }
                    _ => {
                        return Err(IiError::MetadataDownloadFailed(
                            "Could not download Release file (and InRelease missing/invalid)"
                                .to_string(),
                        ));
                    }
                };

                // Download Release.gpg
                match client.get(&release_gpg_url).send().await {
                    Ok(resp) if resp.status().is_success() => {
                        let content = resp.bytes().await.map_err(IiError::HttpError)?;
                        std::fs::write(&release_gpg_path, &content).map_err(IiError::IoError)?;

                        // Verify
                        if crate::infra::gpg::verify_detached_signature(
                            &release_path,
                            &release_gpg_path,
                            &key_path,
                        )
                        .unwrap_or(false)
                        {
                            if !suppress_warnings {
                                tracing::info!("Release.gpg signature verified successfully.");
                            }
                            let content_str = String::from_utf8_lossy(&release_content);
                            verified_meta_checksum =
                                Self::parse_release_file_checksum(&content_str, &packages_rel_path);
                        } else if suppress_warnings {
                            tracing::debug!(
                                "Release.gpg signature verification FAILED for repo {}",
                                repo.name
                            );
                            return Err(IiError::MetadataDownloadFailed(
                                "Signature verification failed (suppressed)".to_string(),
                            ));
                        } else {
                            return Err(IiError::IntegrityError(format!(
                                "Signature verification failed for repo {}",
                                repo.name
                            )));
                        }
                    }
                    _ => {
                        return Err(IiError::MetadataDownloadFailed(
                            "Could not download Release.gpg for verification".to_string(),
                        ));
                    }
                }
            }
        } else if !suppress_warnings {
            tracing::warn!(
                "No GPG key found for repo '{}'. SKIPPING VERIFICATION.",
                repo.name
            );
        } else {
            tracing::debug!(
                "No GPG key found for repo '{}'. SKIPPING VERIFICATION.",
                repo.name
            );
        }

        // --- FETCH PACKAGES ---
        // Construct the Packages URL - Try .gz (Standard)
        // We focus on Packages.gz as it's the standard entry in Release usually.
        let _url_path = format!("dists/{}/{}/Packages.gz", dist, packages_rel_path);
        // Note: packages_rel_path is e.g. "main/binary-amd64/Packages.gz"
        // base_url/dists/dist/main/binary-amd64/Packages.gz
        let real_gz_url = format!("{}/dists/{}/{}", base_url, dist, packages_rel_path);

        tracing::debug!("Fetching Packages metadata from: {}", real_gz_url);

        let response = client
            .get(&real_gz_url)
            .send()
            .await
            .map_err(|e| IiError::MetadataDownloadFailed(e.to_string()))?;

        if !response.status().is_success() {
            return Err(IiError::MetadataDownloadFailed(format!(
                "Failed to fetch Packages.gz: HTTP {}",
                response.status()
            )));
        }

        let bytes = response
            .bytes()
            .await
            .map_err(|e| IiError::MetadataDownloadFailed(e.to_string()))?;

        // --- VERIFY CHECKSUM ---
        if verification_active {
            if let Some(expected_sha) = verified_meta_checksum {
                use sha2::{Digest, Sha256};
                let mut hasher = Sha256::new();
                hasher.update(&bytes);
                let result = hasher.finalize();
                let actual_sha = hex::encode(result);

                if actual_sha != expected_sha {
                    return Err(IiError::IntegrityError(format!(
                        "Checksum mismatch for Packages.gz!\nExpected: {}\nActual:   {}",
                        expected_sha, actual_sha
                    )));
                }
                if !suppress_warnings {
                    tracing::info!("Packages.gz checksum verified against signed metadata.");
                }
            } else {
                return Err(IiError::IntegrityError("Could not find checksum for Packages.gz in signed Release file. Repository structure might be unusual.".to_string()));
            }
        }

        // Decompress gzip
        let mut decoder = GzDecoder::new(&bytes[..]);
        let mut decompressed = String::new();
        decoder.read_to_string(&mut decompressed).map_err(|e| {
            tracing::error!("Failed to decompress DEB metadata: {}", e);
            IiError::MetadataDownloadFailed(e.to_string())
        })?;

        Ok(decompressed)
    }

    /// Helper to extract checksum from Release file content
    fn parse_release_file_checksum(release_content: &str, target_path: &str) -> Option<String> {
        let mut current_section = "";

        for line in release_content.lines() {
            let line = line.trim_end(); // Remove only trailing newlines/spaces

            if line.starts_with("SHA256:") {
                current_section = "SHA256";
                continue;
            } else if line.starts_with("MD5Sum:") || line.starts_with("SHA1:") {
                current_section = "OTHER";
                continue;
            }

            // Lines starting with space are part of the current section
            if (line.starts_with(' ') || line.starts_with('\t')) && current_section == "SHA256" {
                let parts: Vec<&str> = line.split_whitespace().collect();
                // Format: checksum size filename
                if parts.len() >= 3 {
                    let checksum = parts[0];
                    let filename = parts[2];
                    if filename == target_path {
                        return Some(checksum.to_string());
                    }
                }
            }
        }
        None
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
                            repo_name: String::new(), // Will be set by caller
                            dependencies: Vec::new(),
                            install_dir: None,
                            launcher_path: None,
                            desktop_entry_path: None,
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

/// Synchronous wrapper for DebParser::find_package
pub fn deb_find_package_sync(
    repo: &RepoConfig,
    repo_name: &str,
    package: &str,
) -> Result<Option<PackageInfo>> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| {
            crate::core::errors::IiError::Unknown("No tokio runtime available".to_string())
        })?
        .block_on(async {
            let parser = DebParser;
            parser.find_package(repo, repo_name, package).await
        })
}

/// Synchronous wrapper for DebParser::list_packages
pub fn deb_list_packages_sync(
    repo: &RepoConfig,
    repo_name: &str,
) -> Result<(Vec<PackageInfo>, Vec<SkippedPackage>)> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| {
            crate::core::errors::IiError::Unknown("No tokio runtime available".to_string())
        })?
        .block_on(async {
            let parser = DebParser;
            parser.list_packages(repo, repo_name).await
        })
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
    fn test_parse_packages_supports_case_insensitive_lookup() {
        let content = r#"Package: Vim
Version: 8.2.1234-1
Filename: pool/main/v/vim/vim_8.2.1234-1_amd64.deb
SHA256: abc123
"#;

        let parser = DebParser;
        let pkg = parser.parse_packages(content, "vim", "").unwrap();

        assert_eq!(pkg.name, "Vim");
    }

    #[test]
    fn test_parse_packages_returns_none_for_missing_package() {
        let content = r#"Package: vim
Version: 8.2.1234-1
Filename: pool/main/v/vim/vim_8.2.1234-1_amd64.deb
SHA256: abc123
"#;

        let parser = DebParser;
        assert!(parser.parse_packages(content, "curl", "").is_none());
    }

    #[test]
    fn test_parse_packages_handles_missing_sha256() {
        let content = r#"Package: vim
Version: 8.2.1234-1
Filename: pool/main/v/vim/vim_8.2.1234-1_amd64.deb
"#;

        let parser = DebParser;
        let (packages, skipped) = parser.parse_all_packages(content, "").unwrap();

        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].sha256, None);
        assert!(skipped.is_empty());
    }

    #[test]
    fn test_scan_for_keys_in_html_finds_common_deb_key_names() {
        let html = r#"
            <a href="repository-key.asc">repo key</a>
            <a href="keys/repo-signing-key.gpg">signing key</a>
            <a href="notes.txt">notes</a>
        "#;

        let candidates = scan_for_keys_in_html(html);

        assert!(candidates.contains(&"repository-key.asc".to_string()));
        assert!(candidates.contains(&"keys/repo-signing-key.gpg".to_string()));
        assert_eq!(candidates.len(), 2);
    }

    #[test]
    fn test_get_parent_url_trims_last_path_component() {
        assert_eq!(
            get_parent_url("https://example.com/repo/projects/"),
            Some("https://example.com/repo/".to_string())
        );
        assert_eq!(get_parent_url("https://example.com/"), None);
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
