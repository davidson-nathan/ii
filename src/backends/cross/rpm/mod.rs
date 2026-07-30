use flate2::read::GzDecoder;
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use regex::Regex;
use reqwest;
use reqwest::header;
use std::io::Read;
use std::time::Duration;
use zstd;

use crate::config::RepoConfig;
use crate::core::errors::{IiError, Result};

use super::{SkipReason, SkippedPackage};
use crate::core::models::package_info::PackageInfo;

pub mod install;
pub mod parser;

// Constants for DNF emulation
const USER_AGENT: &str = "dnf/4.14.0 (Linux) ii-package-manager";
const TIMEOUT_SECS: u64 = 10;

/// Substitute variables in URL ($basearch, $releasever)
fn substitute_url_vars(url: &str) -> String {
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x86_64",
        "aarch64" => "aarch64",
        "arm" => "armhfp",
        "powerpc64" => "ppc64le",
        "s390x" => "s390x",
        "x86" => "i386",
        _ => std::env::consts::ARCH,
    };
    let releasever = "38"; // Default release version fallback

    url.replace("$basearch", arch)
        .replace("$releasever", releasever)
}

/// Build a configured HTTP client that mimics DNF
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

/// Get the parent URL by removing the last path component
/// e.g., "https://example.com/repo/stable/x86_64/" -> "https://example.com/repo/stable/"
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
    // Regex for href="filename" or href='filename'
    // Matches .asc, .key, .gpg extensions or files starting with RPM-GPG-KEY or containing gpgkey
    let re = match Regex::new(
        r#"href=["']([^"']+\.(?:asc|key|gpg)|RPM-GPG-KEY[^"']+|[^"']*gpgkey[^"']*)["']"#,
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

/// Check if a URL is a valid RPM repository by looking for repomd.xml
async fn is_valid_rpm_repo(client: &reqwest::Client, url: &str) -> bool {
    // Try the URL as-is first
    let repomd_url = format!("{}/repodata/repomd.xml", url.trim_end_matches('/'));

    tracing::debug!("Checking for repomd.xml at: {}", repomd_url);

    // We use GET instead of HEAD because some mirrors/CDNs block HEAD
    match client.get(&repomd_url).send().await {
        Ok(response) if response.status().is_success() => {
            tracing::info!("Found repomd.xml at: {}", repomd_url);
            return true;
        }
        Ok(response) => {
            tracing::trace!(
                "repomd.xml not found at {} (HTTP {})",
                repomd_url,
                response.status()
            );
        }
        Err(e) => {
            tracing::trace!(
                "Failed to check repomd.xml at {} (Error: {})",
                repomd_url,
                e
            );
        }
    }

    // Try parent URL
    if let Some(parent) = get_parent_url(url) {
        let parent_repomd_url = format!("{}/repodata/repomd.xml", parent.trim_end_matches('/'));
        tracing::debug!(
            "Checking for repomd.xml at parent URL: {}",
            parent_repomd_url
        );
        match client.get(&parent_repomd_url).send().await {
            Ok(response) if response.status().is_success() => {
                tracing::info!("Found repomd.xml at: {}", parent_repomd_url);
                return true;
            }
            Ok(response) => {
                tracing::trace!(
                    "repomd.xml not found at parent {} (HTTP {})",
                    parent_repomd_url,
                    response.status()
                );
            }
            Err(e) => {
                tracing::trace!(
                    "Failed to check repomd.xml at parent {} (Error: {})",
                    parent_repomd_url,
                    e
                );
            }
        }
    }

    tracing::debug!("No repomd.xml found for URL: {}", url);
    false
}

/// Try to find a GPG key URL for an RPM repository by checking common locations
///
/// # Arguments
/// * `base_url` - The base URL of the repository
///
/// # Returns
/// Some(key_url) if a key is found, None otherwise
pub async fn try_find_rpm_key(base_url: &str) -> Option<String> {
    tracing::info!(
        "Starting GPG key detection for RPM repository: {}",
        base_url
    );
    let client = build_client();

    // First, check if this is a valid RPM repo by looking for repomd.xml
    tracing::debug!("Validating RPM repository by checking for repomd.xml...");
    if !is_valid_rpm_repo(&client, base_url).await {
        tracing::warn!(
            "URL does not appear to be a valid RPM repository: {}",
            base_url
        );
        return None;
    }
    tracing::info!("Valid RPM repository confirmed");

    // Standard locations and names
    let standard_names = vec![
        "mullvad-keyring.asc",     // Mullvad-specific
        "repodata/repomd.xml.key", // DNF standard location
        "RPM-GPG-KEY",
        "RPM-GPG-KEY-$basearch",
        "gpgkey",
        "gpg-key",
        "GPG-KEY",
        "repomd.xml.key",
        "RPM-GPG-KEY-$releasever",
        "RPM-GPG-KEY-$releasever-$basearch",
        "keyring.asc",
        "archive-key.asc",
        "repository-key.asc",
        "public.gpg.key",
    ];

    // Collect URLs to search (Base + Parents)
    let mut search_urls = Vec::new();
    search_urls.push(base_url.trim_end_matches('/').to_string());

    let mut current = base_url.to_string();
    for _ in 0..5 {
        if let Some(parent) = get_parent_url(&current) {
            let p = parent.trim_end_matches('/').to_string();
            if !search_urls.contains(&p) {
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
            let path = substitute_url_vars(name);
            let key_url = format!("{}/{}", url, path);

            tracing::info!("Checking for key at: {}", key_url);

            // We use GET instead of HEAD because some mirrors/CDNs block HEAD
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

    // Phase 2: Dynamic Discovery (Scraping)
    // If standard keys fail, download the directory index and look for ANY .asc/.key file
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
                        let key_url = format!("{}/{}", url, filename);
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

/// Check if repomd.xml has a signature file (repomd.xml.asc)
///
/// # Arguments
/// * `base_url` - The base URL of the repository
///
/// # Returns
/// true if a signature file exists, false otherwise
pub async fn has_repomd_signature(base_url: &str) -> bool {
    let client = build_client();

    // Collect all URLs to try (base URL and parent URLs)
    let mut urls_to_try: Vec<String> = Vec::new();
    urls_to_try.push(base_url.trim_end_matches('/').to_string());

    // Add parent URLs (up to 3 levels)
    let mut current_url = base_url.to_string();
    for _ in 0..3 {
        if let Some(parent) = get_parent_url(&current_url) {
            let parent_clean = parent.trim_end_matches('/').to_string();
            if !urls_to_try.contains(&parent_clean) {
                urls_to_try.push(parent_clean.clone());
            }
            current_url = parent;
        } else {
            break;
        }
    }

    tracing::info!(
        "Checking for repomd.xml.asc signature at {} URLs: {:?}",
        urls_to_try.len(),
        urls_to_try
    );

    // Try each URL
    for url in &urls_to_try {
        let sig_url = format!("{}/repodata/repomd.xml.asc", url);

        tracing::info!("Checking for signature at: {}", sig_url);

        match client.get(&sig_url).send().await {
            Ok(response) if response.status().is_success() => {
                tracing::info!("Found signature at: {}", sig_url);
                return true;
            }
            Ok(response) => {
                tracing::warn!(
                    "Signature check failed at {} (HTTP {})",
                    sig_url,
                    response.status()
                );
            }
            Err(e) => {
                tracing::warn!("Signature check failed at {} (Error: {})", sig_url, e);
            }
        }
    }

    tracing::warn!(
        "No repomd.xml.asc signature found for base_url: {}",
        base_url
    );
    false
}

/// RPM package metadata parser
#[derive(Debug, Clone)]
pub struct RpmParser;

impl RpmParser {
    /// Find a specific package in the repository
    pub async fn find_package(
        &self,
        repo: &RepoConfig,
        repo_name: &str,
        package: &str,
    ) -> Result<Option<PackageInfo>> {
        let metadata = self.fetch_metadata(repo).await?;

        // Parse primary.xml content
        if let Some(mut pkg) = self.parse_primary_xml(&metadata, package, &repo.url) {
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
        let metadata = self.fetch_metadata(repo).await?;
        let (mut packages, skipped) = self.parse_all_packages(&metadata, &repo.url)?;
        // Set repo_name for all packages
        for pkg in &mut packages {
            pkg.repo_name = repo_name.to_string();
        }
        Ok((packages, skipped))
    }

    /// Fetch and decompress repository metadata
    pub async fn fetch_metadata(&self, repo: &RepoConfig) -> Result<String> {
        // Verify this is an RPM repository and extract optional key URL
        let key_url = match &repo.repo_type {
            crate::config::RepoType::Rpm { key_url } => key_url.clone(),
            _ => return Err(IiError::RepoParseError("Not an RPM repository".to_string())),
        };

        // Gate unsigned metadata: require allow_unsigned=true when no GPG key is configured
        if key_url.is_none() {
            crate::backends::cross::gpg_policy::gate_unsigned_metadata(
                repo.allow_unsigned,
                &repo.name,
                false,
            )?;
        }

        let repomd_url = format!("{}/repodata/repomd.xml", substitute_url_vars(&repo.url));

        tracing::debug!("Fetching RPM repomd.xml from: {}", repomd_url);

        let client = build_client();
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
        let primary_url = if primary_location.starts_with("http://")
            || primary_location.starts_with("https://")
        {
            primary_location
        } else {
            // Expand $basearch/$releasever; handle trailing slash on repo.url
            let base = substitute_url_vars(&repo.url).trim_end_matches('/').to_string();
            let path = primary_location.trim_start_matches('/');
            format!("{}/{}", base, path)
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
        let decompressed = if primary_url.ends_with(".zst") {
            // Decompress zstd
            let mut decoder = zstd::stream::read::Decoder::new(&bytes[..]).map_err(|e| {
                IiError::MetadataDownloadFailed(format!("zstd decompression failed: {}", e))
            })?;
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
    ///
    /// Real repos (including Mullvad) use self-closing `<location href="..."/>`
    /// elements. quick-xml reports those as `Event::Empty`, not `Event::Start`.
    fn extract_primary_location(&self, repomd: &str) -> Result<String> {
        let mut reader = Reader::from_str(repomd);
        reader.config_mut().trim_text(true);
        reader.config_mut().check_end_names = false;

        let mut in_primary = false;
        let mut location = String::new();

        tracing::debug!("Parsing repomd.xml to find primary metadata location");

        loop {
            match reader.read_event() {
                // Self-closing tags (common for <location href="..."/>) are Event::Empty.
                Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                    // Local name without namespace prefix
                    let name_local = e.name().into_inner();
                    let name_str = String::from_utf8_lossy(name_local).to_lowercase();

                    if name_str == "data" {
                        // Look for type="primary" attribute
                        for attr in e.attributes().flatten() {
                            let key_local = attr.key.into_inner();
                            let key_str = String::from_utf8_lossy(key_local).to_lowercase();
                            let value_str = String::from_utf8_lossy(&attr.value).to_lowercase();

                            tracing::trace!("Found data element with {}={}", key_str, value_str);

                            if key_str == "type" && value_str == "primary" {
                                in_primary = true;
                                break;
                            }
                        }
                    }

                    if in_primary && name_str == "location" {
                        for attr in e.attributes().flatten() {
                            let key_local = attr.key.into_inner();
                            let key_str = String::from_utf8_lossy(key_local).to_lowercase();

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
                    let name_str = String::from_utf8_lossy(name_local).to_lowercase();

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
            tracing::debug!("Repomd.xml content: {}", repomd);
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
    ///
    /// Real primary.xml (createrepo_c) uses self-closing tags for
    /// `<version .../>` and `<location href="..."/>`; those are `Event::Empty`.
    fn parse_all_packages(
        &self,
        content: &str,
        base_url: &str,
    ) -> Result<(Vec<PackageInfo>, Vec<SkippedPackage>)> {
        let mut reader = Reader::from_str(content);
        reader.config_mut().trim_text(true);

        let mut packages = Vec::new();
        let mut current_package: Option<PackageInfo> = None;
        let mut in_package = false;
        let mut in_requires = false;
        let mut skipped_packages: Vec<SkippedPackage> = Vec::new();
        let clean_base = substitute_url_vars(base_url)
            .trim_end_matches('/')
            .to_string();

        loop {
            match reader.read_event() {
                Ok(Event::Start(ref e)) => {
                    let local = e.name().into_inner();

                    if local == b"package" {
                        in_package = true;
                        in_requires = false;
                        current_package = Some(PackageInfo {
                            name: String::new(),
                            version: String::new(),
                            filename: String::new(),
                            sha256: None,
                            url: String::new(),
                            repo_name: String::new(),
                            dependencies: Vec::new(),
                            install_dir: None,
                            launcher_path: None,
                            desktop_entry_path: None,
                        });
                        continue;
                    }

                    if !in_package {
                        continue;
                    }

                    // Attribute-only tags may be Start or Empty; handle Start here too.
                    Self::apply_version_attrs(e, &mut current_package);
                    if Self::apply_location_attrs(
                        e,
                        &mut current_package,
                        &mut in_package,
                        &mut in_requires,
                        &mut skipped_packages,
                        &clean_base,
                    ) {
                        continue;
                    }

                    if local == b"name" {
                        if let Ok(Event::Text(text)) = reader.read_event() {
                            if let Some(ref mut pkg) = current_package {
                                pkg.name = String::from_utf8_lossy(&text).to_string();
                            }
                        }
                        continue;
                    }

                    if local == b"checksum" {
                        let is_sha256 = e.attributes().filter_map(|a| a.ok()).any(|a| {
                            a.key.into_inner() == b"type"
                                && a.value.as_ref().eq_ignore_ascii_case(b"sha256")
                        });
                        if is_sha256 {
                            if let Ok(Event::Text(text)) = reader.read_event() {
                                if let Some(ref mut pkg) = current_package {
                                    pkg.sha256 = Some(String::from_utf8_lossy(&text).to_string());
                                }
                            }
                        }
                        continue;
                    }

                    // Modern createrepo: <rpm:requires><rpm:entry name="..."/></rpm:requires>
                    if local == b"requires" || local.ends_with(b":requires") {
                        in_requires = true;
                        continue;
                    }

                    if in_requires && (local == b"entry" || local.ends_with(b":entry")) {
                        Self::apply_require_entry(e, &mut current_package);
                    }
                }
                Ok(Event::Empty(ref e)) => {
                    if !in_package {
                        continue;
                    }
                    let local = e.name().into_inner();

                    Self::apply_version_attrs(e, &mut current_package);
                    if Self::apply_location_attrs(
                        e,
                        &mut current_package,
                        &mut in_package,
                        &mut in_requires,
                        &mut skipped_packages,
                        &clean_base,
                    ) {
                        continue;
                    }

                    if in_requires && (local == b"entry" || local.ends_with(b":entry")) {
                        Self::apply_require_entry(e, &mut current_package);
                    }
                }
                Ok(Event::End(ref e)) => {
                    let local = e.name().into_inner();
                    if local == b"requires" || local.ends_with(b":requires") {
                        in_requires = false;
                    }
                    if local == b"package" {
                        if let Some(pkg) = current_package.take() {
                            packages.push(pkg);
                        }
                        in_package = false;
                        in_requires = false;
                    }
                }
                Ok(Event::Eof) => break,
                Err(e) => return Err(IiError::XmlParseError(e)),
                _ => {}
            }
        }

        Ok((packages, skipped_packages))
    }

    fn apply_version_attrs(
        e: &quick_xml::events::BytesStart<'_>,
        current_package: &mut Option<PackageInfo>,
    ) {
        if e.name().into_inner() != b"version" {
            return;
        }
        if let Some(attr) = e
            .attributes()
            .filter_map(|a| a.ok())
            .find(|a| a.key.into_inner() == b"ver")
        {
            if let Some(ref mut pkg) = current_package {
                pkg.version = String::from_utf8_lossy(&attr.value).to_string();
            }
        }
    }

    /// Returns true when the event was a location element (caller may `continue`).
    fn apply_location_attrs(
        e: &quick_xml::events::BytesStart<'_>,
        current_package: &mut Option<PackageInfo>,
        in_package: &mut bool,
        in_requires: &mut bool,
        skipped_packages: &mut Vec<SkippedPackage>,
        clean_base: &str,
    ) -> bool {
        if e.name().into_inner() != b"location" {
            return false;
        }

        let Some(attr) = e
            .attributes()
            .filter_map(|a| a.ok())
            .find(|a| a.key.into_inner() == b"href")
        else {
            return true;
        };

        let Some(ref mut pkg) = current_package else {
            return true;
        };

        let filename = String::from_utf8_lossy(&attr.value).to_string();

        if filename.contains("..") || filename.starts_with('/') {
            let pkg_name = pkg.name.clone();
            tracing::warn!(
                "Skipping package '{}' with suspicious filename: '{}'. This could indicate a malicious repository.",
                pkg_name,
                filename
            );
            skipped_packages.push(SkippedPackage::with_details(
                pkg_name,
                SkipReason::PathTraversal,
                format!("suspicious filename: {}", filename),
            ));
            *current_package = None;
            *in_package = false;
            *in_requires = false;
            return true;
        }

        pkg.filename = filename.clone();
        pkg.url = format!("{}/{}", clean_base, filename);
        true
    }

    fn apply_require_entry(
        e: &quick_xml::events::BytesStart<'_>,
        current_package: &mut Option<PackageInfo>,
    ) {
        if let Some(attr) = e
            .attributes()
            .filter_map(|a| a.ok())
            .find(|a| a.key.into_inner() == b"name")
        {
            let dep = String::from_utf8_lossy(&attr.value).to_string();
            if dep.starts_with("rpmlib(")
                || dep.starts_with("rtld(")
                || dep.starts_with("config(")
                || dep.starts_with('/')
                || dep.contains(".so")
            {
                return;
            }
            if let Some(ref mut pkg) = current_package {
                if !pkg.dependencies.contains(&dep) {
                    pkg.dependencies.push(dep);
                }
            }
        }
    }
}

/// Synchronous wrapper for RpmParser::find_package
pub fn rpm_find_package_sync(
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
            let parser = RpmParser;
            parser.find_package(repo, repo_name, package).await
        })
}

/// Synchronous wrapper for RpmParser::list_packages
pub fn rpm_list_packages_sync(
    repo: &RepoConfig,
    repo_name: &str,
) -> Result<(Vec<PackageInfo>, Vec<SkippedPackage>)> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| {
            crate::core::errors::IiError::Unknown("No tokio runtime available".to_string())
        })?
        .block_on(async {
            let parser = RpmParser;
            parser.list_packages(repo, repo_name).await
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
        let (packages, skipped) = parser
            .parse_all_packages(content, "https://example.com/rpm")
            .unwrap();

        assert_eq!(packages.len(), 2);
        assert_eq!(packages[0].name, "vim");
        assert_eq!(packages[0].version, "8.2");
        assert_eq!(packages[0].filename, "Packages/vim-8.2.x86_64.rpm");
        assert_eq!(
            packages[0].url,
            "https://example.com/rpm/Packages/vim-8.2.x86_64.rpm"
        );
        assert_eq!(packages[1].name, "curl");
        assert_eq!(packages[1].version, "7.68");
        assert_eq!(skipped.len(), 0);
    }

    #[test]
    fn test_extract_primary_location_self_closing_mullvad_style() {
        // Real createrepo_c / Mullvad repomd uses self-closing <location .../>
        // and a default XML namespace. Event::Empty must be handled.
        let repomd = r#"<?xml version="1.0" encoding="UTF-8"?>
<repomd xmlns="http://linux.duke.edu/metadata/repo" xmlns:rpm="http://linux.duke.edu/metadata/rpm">
  <revision>1784811853</revision>
  <data type="primary">
    <checksum type="sha256">438908d835ca3d5044301920fa279060c79ffd13a132b9d20d5dbcc8f7d28277</checksum>
    <open-checksum type="sha256">be58709f97e1dad27db4434d903b81fab318591cf9fd836dbc9aa5ab0f07a5d0</open-checksum>
    <location href="repodata/438908d835ca3d5044301920fa279060c79ffd13a132b9d20d5dbcc8f7d28277-primary.xml.zst"/>
    <timestamp>1784811853</timestamp>
  </data>
  <data type="filelists">
    <location href="repodata/filelists.xml.zst"/>
  </data>
</repomd>"#;

        let parser = RpmParser;
        let loc = parser.extract_primary_location(repomd).unwrap();
        assert_eq!(
            loc,
            "repodata/438908d835ca3d5044301920fa279060c79ffd13a132b9d20d5dbcc8f7d28277-primary.xml.zst"
        );
    }

    #[test]
    fn test_parse_primary_xml_self_closing_version_location_and_rpm_requires() {
        // Matches createrepo_c output used by Mullvad and most modern RPM repos.
        let content = r#"<?xml version="1.0" encoding="UTF-8"?>
<metadata xmlns="http://linux.duke.edu/metadata/common" xmlns:rpm="http://linux.duke.edu/metadata/rpm" packages="1">
<package type="rpm">
  <name>mullvad-vpn</name>
  <arch>x86_64</arch>
  <version epoch="0" ver="2026.3" rel="1"/>
  <checksum type="sha256" pkgid="YES">2e89f7fa5d1a9918c0f88bc348d5fac790e79405dfa3a90c7edab195c3c16ac2</checksum>
  <location href="MullvadVPN-2026.3_x86_64.rpm"/>
  <format>
    <rpm:requires>
      <rpm:entry name="/bin/sh" pre="1"/>
      <rpm:entry name="dbus-libs"/>
      <rpm:entry name="libnotify"/>
    </rpm:requires>
  </format>
</package>
</metadata>
"#;

        let parser = RpmParser;
        let (packages, skipped) = parser
            .parse_all_packages(
                content,
                "https://repository.mullvad.net/rpm/stable/x86_64",
            )
            .unwrap();

        assert!(skipped.is_empty());
        assert_eq!(packages.len(), 1);
        let pkg = &packages[0];
        assert_eq!(pkg.name, "mullvad-vpn");
        assert_eq!(pkg.version, "2026.3");
        assert_eq!(pkg.filename, "MullvadVPN-2026.3_x86_64.rpm");
        assert_eq!(
            pkg.url,
            "https://repository.mullvad.net/rpm/stable/x86_64/MullvadVPN-2026.3_x86_64.rpm"
        );
        assert_eq!(
            pkg.sha256.as_deref(),
            Some("2e89f7fa5d1a9918c0f88bc348d5fac790e79405dfa3a90c7edab195c3c16ac2")
        );
        // Path-like requires (/bin/sh) filtered; package deps kept
        assert!(pkg.dependencies.contains(&"dbus-libs".to_string()));
        assert!(pkg.dependencies.contains(&"libnotify".to_string()));
        assert!(!pkg.dependencies.iter().any(|d| d.starts_with('/')));
    }

    #[test]
    fn test_parse_primary_xml_supports_case_insensitive_lookup() {
        let content = r#"<?xml version="1.0" encoding="utf-8"?>
<metadata packages="1">
  <package type="rpm">
    <name>VIM</name>
    <arch>x86_64</arch>
    <version ver="8.2"></version>
    <location href="Packages/vim-8.2.x86_64.rpm"/>
  </package>
</metadata>
"#;

        let parser = RpmParser;
        let pkg = parser.parse_primary_xml(content, "vim", "").unwrap();

        assert_eq!(pkg.name, "VIM");
    }

    #[test]
    fn test_parse_primary_xml_returns_none_for_missing_package() {
        let content = r#"<?xml version="1.0" encoding="utf-8"?>
<metadata packages="1">
  <package type="rpm">
    <name>vim</name>
    <arch>x86_64</arch>
    <version ver="8.2"></version>
    <location href="Packages/vim-8.2.x86_64.rpm"/>
  </package>
</metadata>
"#;

        let parser = RpmParser;
        assert!(parser.parse_primary_xml(content, "curl", "").is_none());
    }

    #[test]
    fn test_parse_primary_xml_ignores_epoch_in_version_field() {
        let content = r#"<?xml version="1.0" encoding="utf-8"?>
<metadata packages="1">
  <package type="rpm">
    <name>vim</name>
    <arch>x86_64</arch>
    <version epoch="2" ver="8.2" rel="1234"></version>
    <location href="Packages/vim-2:8.2-1234.x86_64.rpm"/>
  </package>
</metadata>
"#;

        let parser = RpmParser;
        let (packages, skipped) = parser.parse_all_packages(content, "").unwrap();

        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].version, "8.2");
        assert!(skipped.is_empty());
    }

    #[test]
    fn test_scan_for_keys_in_html_finds_common_rpm_key_names() {
        let html = r#"
            <a href="RPM-GPG-KEY-fedora">gpg key</a>
            <a href="keys/repository-key.asc">repo key</a>
            <a href="notes.txt">notes</a>
        "#;

        let candidates = scan_for_keys_in_html(html);

        assert!(candidates.contains(&"RPM-GPG-KEY-fedora".to_string()));
        assert!(candidates.contains(&"keys/repository-key.asc".to_string()));
        assert_eq!(candidates.len(), 2);
    }

    #[test]
    fn test_get_parent_url() {
        assert_eq!(
            get_parent_url("https://example.com/repo/stable/x86_64/"),
            Some("https://example.com/repo/stable/".to_string())
        );
        assert_eq!(
            get_parent_url("https://example.com/repo/stable"),
            Some("https://example.com/repo/".to_string())
        );
        assert_eq!(get_parent_url("https://example.com/"), None);
    }
}
