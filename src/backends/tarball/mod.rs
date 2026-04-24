use once_cell::sync::Lazy;
use reqwest;
use scraper::{Html, Selector};

use crate::config::RepoConfig;
use crate::core::errors::{IiError, Result};
use crate::core::models::package_info::PackageInfo;

/// Lazy-initialized regex for version extraction
static VERSION_REGEX: Lazy<regex::Regex> = Lazy::new(|| {
    regex::Regex::new(r"-(\d+\.\d+\.\d+(?:-[a-zA-Z0-9]+)?)")
        .expect("Failed to compile VERSION_REGEX")
});

/// Version checking strategy
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionStrategy {
    /// Check version from HTTP headers
    Headers,
    /// Scrape version from HTML page
    Scraping,
    /// Check version from latest link (HEAD request only, follows redirects)
    LatestLink,
}

/// Tarball handler for version checking and package info
#[derive(Debug, Clone)]
pub struct TarballHandler;

impl TarballHandler {
    /// Find a package in the tarball repository
    pub async fn find_package(
        &self,
        repo: &RepoConfig,
        repo_name: &str,
        package: &str,
    ) -> Result<Option<PackageInfo>> {
        // For tarball repos, match by repository name to avoid false positives.
        if !package_matches_repo_name(package, &repo.name) {
            return Ok(None);
        }

        let mut info = self.get_package_info(repo, repo_name).await?;
        info.repo_name = repo_name.to_string();
        Ok(Some(info))
    }

    /// List packages in the tarball repository
    pub async fn list_packages(
        &self,
        repo: &RepoConfig,
        repo_name: &str,
    ) -> Result<Vec<PackageInfo>> {
        let mut info = self.get_package_info(repo, repo_name).await?;
        info.repo_name = repo_name.to_string();
        Ok(vec![info])
    }

    /// Get package info for a tarball repository
    pub async fn get_package_info(
        &self,
        repo: &RepoConfig,
        repo_name: &str,
    ) -> Result<PackageInfo> {
        let (archive_type, _install_path) = match &repo.repo_type {
            crate::config::RepoType::Tarball {
                archive_type,
                install_path,
            } => (archive_type, install_path),
            _ => {
                return Err(IiError::RepoParseError(
                    "Not a tarball repository".to_string(),
                ))
            }
        };

        // Check the latest version from the repository URL
        // This uses the three-approach fallback strategy
        let version = self.check_latest_version(repo).await?;

        // Construct the download URL
        // For tarball repos, the URL can be:
        // 1. A direct download link (e.g., https://example.com/latest)
        // 2. A directory (e.g., https://example.com/downloads/)
        // We need to handle both cases

        // First, try to get the final URL after redirects (for direct links)
        let download_url = match self.get_final_download_url(&repo.url).await {
            Ok(url) => url,
            Err(_) => {
                // Fallback: construct URL from repo name, version, and archive type
                // This handles the directory case
                let base_url = repo.url.trim_end_matches('/');
                format!("{}/{}-{}.{}", base_url, repo.name, version, archive_type)
            }
        };

        // Extract filename from URL
        let filename = download_url
            .split('/')
            .next_back()
            .unwrap_or(&format!("{}-{}.{}", repo.name, version, archive_type))
            .to_string();

        Ok(PackageInfo {
            name: repo.name.clone(),
            version,
            filename,
            sha256: None,
            url: download_url,
            repo_name: repo_name.to_string(),
            dependencies: Vec::new(),
            install_dir: None,
            launcher_path: None,
            desktop_entry_path: None,
        })
    }

    /// Get the final download URL after following redirects
    /// This is used for tarball repos where the URL is a direct download link
    async fn get_final_download_url(&self, url: &str) -> Result<String> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .map_err(|e| IiError::DownloadFailed(format!("Failed to build HTTP client: {}", e)))?;

        let response = client
            .head(url)
            .header("User-Agent", "ii-package-manager/1.0")
            .send()
            .await
            .map_err(|e| IiError::DownloadFailed(e.to_string()))?;

        if !response.status().is_success() && response.status() != reqwest::StatusCode::FOUND {
            return Err(IiError::DownloadFailed(format!(
                "HTTP {} from URL",
                response.status()
            )));
        }

        // Get the final URL after redirects
        let final_url = response.url().as_str();

        // Check if the final URL looks like a direct download (has a file extension)
        if final_url.contains(".tar.") || final_url.contains(".zip") {
            Ok(final_url.to_string())
        } else {
            // Not a direct download link, return error so caller can construct URL
            Err(IiError::DownloadFailed(
                "URL does not point to a downloadable file".to_string(),
            ))
        }
    }

    /// Check the latest version from the repository
    pub async fn check_version(&self, url: &str, strategy: VersionStrategy) -> Result<String> {
        match strategy {
            VersionStrategy::Headers => self.check_version_headers(url).await,
            VersionStrategy::Scraping => self.check_version_scraping(url).await,
            VersionStrategy::LatestLink => self.check_version_latest_link(url).await,
        }
    }

    /// Check version from HTTP headers (redirect location or Content-Disposition)
    /// Uses HEAD requests only and follows redirects to extract version from final URL
    pub async fn check_version_headers(&self, url: &str) -> Result<String> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .map_err(|e| IiError::DownloadFailed(format!("Failed to build HTTP client: {}", e)))?;

        let response = client
            .head(url)
            .header("User-Agent", "ii-package-manager/1.0")
            .send()
            .await
            .map_err(|e| IiError::DownloadFailed(e.to_string()))?;

        // Get the final URL after redirects
        let final_url = response.url().as_str();

        // Try to extract version from the final URL
        if let Some(version) = extract_version_from_url(final_url) {
            return Ok(version);
        }

        // Also check Location header if present (for intermediate redirects)
        if let Some(location) = response.headers().get("location") {
            let location = location.to_str().map_err(|e| {
                IiError::DownloadFailed(format!("Invalid redirect location: {}", e))
            })?;

            if let Some(version) = extract_version_from_url(location) {
                return Ok(version);
            }
        }

        // Check Content-Disposition header for filename with version
        if let Some(content_disposition) = response.headers().get("content-disposition") {
            let content_disposition = content_disposition.to_str().map_err(|e| {
                IiError::DownloadFailed(format!("Invalid content-disposition header: {}", e))
            })?;

            // Extract filename from Content-Disposition header
            // Format: attachment; filename="code-stable-x64-1707999370.tar.gz"
            if let Some(filename) = extract_filename_from_content_disposition(content_disposition) {
                // Try to extract version from filename
                if let Some(version) = extract_version_from_url(&filename) {
                    return Ok(version);
                }

                // If no version pattern found, use the filename itself as version identifier
                // For VSCode, this might be a build number like "1707999370"
                if let Some(build_number) = extract_build_number_from_filename(&filename) {
                    return Ok(build_number);
                }
            }
        }

        Err(IiError::DownloadFailed(
            "Could not determine version from headers".to_string(),
        ))
    }

    /// Check version from latest link using HEAD request only
    /// This is optimized for `ii refresh` to check for updates without downloading
    /// Follows redirects and extracts version from the final URL
    pub async fn check_version_latest_link(&self, url: &str) -> Result<String> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .map_err(|e| IiError::DownloadFailed(format!("Failed to build HTTP client: {}", e)))?;

        let response = client
            .head(url)
            .header("User-Agent", "ii-package-manager/1.0")
            .send()
            .await
            .map_err(|e| IiError::DownloadFailed(e.to_string()))?;

        // Check response status
        if !response.status().is_success() && response.status() != reqwest::StatusCode::FOUND {
            return Err(IiError::DownloadFailed(format!(
                "HTTP {} from latest link",
                response.status()
            )));
        }

        // Get the final URL after redirects
        let final_url = response.url().as_str();

        // Try to extract version from the final URL
        if let Some(version) = extract_version_from_url(final_url) {
            return Ok(version);
        }

        // Also check Location header if present
        if let Some(location) = response.headers().get("location") {
            let location = location.to_str().map_err(|e| {
                IiError::DownloadFailed(format!("Invalid redirect location: {}", e))
            })?;

            if let Some(version) = extract_version_from_url(location) {
                return Ok(version);
            }
        }

        // Check Content-Disposition header for filename with version
        if let Some(content_disposition) = response.headers().get("content-disposition") {
            let content_disposition = content_disposition.to_str().map_err(|e| {
                IiError::DownloadFailed(format!("Invalid content-disposition header: {}", e))
            })?;

            // Extract filename from Content-Disposition header
            if let Some(filename) = extract_filename_from_content_disposition(content_disposition) {
                // Try to extract version from filename
                if let Some(version) = extract_version_from_url(&filename) {
                    return Ok(version);
                }

                // If no version pattern found, use the build number from filename
                if let Some(build_number) = extract_build_number_from_filename(&filename) {
                    return Ok(build_number);
                }
            }
        }

        Err(IiError::DownloadFailed(
            "Could not determine version from latest link".to_string(),
        ))
    }

    /// Check version by scraping the HTML page
    async fn check_version_scraping(&self, url: &str) -> Result<String> {
        const MAX_SIZE: usize = 1024 * 1024; // 1MB limit

        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10)) // Reduced timeout
            .build()
            .map_err(|e| IiError::DownloadFailed(format!("Failed to build HTTP client: {}", e)))?;

        // First, do a HEAD request to check content-length before downloading
        let head_response = client
            .head(url)
            .header("User-Agent", "ii-package-manager/1.0")
            .send()
            .await;

        // If HEAD request succeeds, check content-length
        if let Ok(head_resp) = head_response {
            if let Some(content_length) = head_resp.content_length() {
                if content_length > MAX_SIZE as u64 {
                    return Err(IiError::VersionCheckFailed(format!(
                        "Content too large ({} bytes) for version check - URL appears to be a direct download endpoint",
                        content_length
                    )));
                }
            }
        }

        let response = client
            .get(url)
            .header("User-Agent", "ii-package-manager/1.0")
            .send()
            .await
            .map_err(|e| IiError::DownloadFailed(e.to_string()))?;

        if !response.status().is_success() {
            return Err(IiError::DownloadFailed(format!(
                "HTTP {}",
                response.status()
            )));
        }

        // Stream the response and limit the amount of data read
        let mut html = String::new();
        let mut byte_count = 0;
        let mut stream = response.bytes_stream();

        // Add timeout for the streaming operation to prevent hanging
        let stream_timeout = tokio::time::timeout(std::time::Duration::from_secs(15), async {
            use futures_util::StreamExt;
            while let Some(chunk_result) = stream.next().await {
                let chunk = chunk_result.map_err(|e| IiError::DownloadFailed(e.to_string()))?;
                byte_count += chunk.len();

                if byte_count > MAX_SIZE {
                    return Err(IiError::DownloadFailed(
                        "Page too large, stopping scrape".to_string(),
                    ));
                }

                html.push_str(&String::from_utf8_lossy(&chunk));

                // Try to parse and find version as we go
                let document = Html::parse_document(&html);

                // Common patterns for version files
                let selectors: Result<Vec<_>> = vec![
                    Selector::parse(r#"a[href$=".tar.gz"]"#),
                    Selector::parse(r#"a[href$=".tar.bz2"]"#),
                    Selector::parse(r#"a[href$=".tar.xz"]"#),
                    Selector::parse(r#"a[href$=".zip"]"#),
                ]
                .into_iter()
                .map(|s| {
                    s.map_err(|e| IiError::RepoParseError(format!("Invalid CSS selector: {}", e)))
                })
                .collect();
                let selectors = selectors?;

                for selector in &selectors {
                    for element in document.select(selector) {
                        if let Some(href) = element.value().attr("href") {
                            if let Some(version) = extract_version_from_url(href) {
                                return Ok(version);
                            }
                        }
                    }
                }
            }

            Err(IiError::DownloadFailed(
                "Could not find version in page".to_string(),
            ))
        })
        .await;

        match stream_timeout {
            Ok(result) => result,
            Err(_) => Err(IiError::DownloadFailed(
                "Scraping timed out after 15 seconds".to_string(),
            )),
        }
    }

    /// Get the latest tarball URL
    pub async fn get_latest_tarball_url(&self, url: &str) -> Result<String> {
        let version = self.check_version(url, VersionStrategy::Scraping).await?;
        Ok(format!(
            "{}/{}-{}.tar.gz",
            url,
            extract_package_name(url),
            version
        ))
    }

    /// Check the latest version from a tarball repository using a three-approach fallback strategy
    /// This is used for `ii refresh` to check for updates without downloading
    ///
    /// Strategy order (fastest to slowest):
    /// 1. URL-based extraction: Extract version from final URL after redirects
    /// 2. Header-based extraction (VSCode approach): Extract from Content-Disposition header with build number fallback
    /// 3. HTML scraping: Scrape the page to find version patterns
    ///
    /// Only returns an error if all three approaches fail
    pub async fn check_latest_version(&self, repo: &RepoConfig) -> Result<String> {
        let url = &repo.url;

        // Approach 1: URL-based extraction (fastest)
        // Try to extract version from the final URL after following redirects
        tracing::debug!(
            "Approach 1: Trying URL-based version extraction for {}",
            repo.name
        );
        match self.try_url_based_extraction(url).await {
            Ok(version) => {
                tracing::info!("✓ Approach 1 succeeded for {}: version from URL", repo.name);
                return Ok(version);
            }
            Err(e) => {
                tracing::debug!("✗ Approach 1 failed for {}: {}", repo.name, e);
            }
        }

        // Approach 2: Header-based extraction (VSCode approach)
        // Try to extract version from Content-Disposition header with build number fallback
        tracing::debug!(
            "Approach 2: Trying header-based version extraction for {}",
            repo.name
        );
        match self.try_header_based_extraction(url).await {
            Ok(version) => {
                tracing::info!(
                    "✓ Approach 2 succeeded for {}: version from headers",
                    repo.name
                );
                return Ok(version);
            }
            Err(e) => {
                tracing::debug!("✗ Approach 2 failed for {}: {}", repo.name, e);
            }
        }

        // Approach 3: HTML scraping (most thorough but slowest)
        // Scrape the page to find version patterns in links
        tracing::debug!("Approach 3: Trying HTML scraping for {}", repo.name);
        match self.check_version_scraping(url).await {
            Ok(version) => {
                tracing::info!(
                    "✓ Approach 3 succeeded for {}: version from scraping",
                    repo.name
                );
                return Ok(version);
            }
            Err(e) => {
                tracing::debug!("✗ Approach 3 failed for {}: {}", repo.name, e);
            }
        }

        // All three approaches failed
        let error_msg = format!(
            "Failed to determine version for {} using all approaches:\n\
             1. URL-based extraction: Failed\n\
             2. Header-based extraction: Failed\n\
             3. HTML scraping: Failed",
            repo.name
        );
        tracing::warn!("{}", error_msg);
        Err(IiError::VersionCheckFailed(error_msg))
    }

    /// Approach 1: Extract version from final URL after redirects (HEAD request only)
    async fn try_url_based_extraction(&self, url: &str) -> Result<String> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .map_err(|e| IiError::DownloadFailed(format!("Failed to build HTTP client: {}", e)))?;

        let response = client
            .head(url)
            .header("User-Agent", "ii-package-manager/1.0")
            .send()
            .await
            .map_err(|e| IiError::DownloadFailed(e.to_string()))?;

        if !response.status().is_success() && response.status() != reqwest::StatusCode::FOUND {
            return Err(IiError::DownloadFailed(format!(
                "HTTP {} from URL",
                response.status()
            )));
        }

        // Get the final URL after redirects
        let final_url = response.url().as_str();

        // Try to extract version from the final URL
        if let Some(version) = extract_version_from_url(final_url) {
            return Ok(version);
        }

        // Also check Location header if present (for intermediate redirects)
        if let Some(location) = response.headers().get("location") {
            let location = location.to_str().map_err(|e| {
                IiError::DownloadFailed(format!("Invalid redirect location: {}", e))
            })?;

            if let Some(version) = extract_version_from_url(location) {
                return Ok(version);
            }
        }

        Err(IiError::VersionCheckFailed(
            "No version found in URL or redirect chain".to_string(),
        ))
    }

    /// Approach 2: Extract version from Content-Disposition header (VSCode approach)
    /// Falls back to build number extraction if no semantic version found
    async fn try_header_based_extraction(&self, url: &str) -> Result<String> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .map_err(|e| IiError::DownloadFailed(format!("Failed to build HTTP client: {}", e)))?;

        let response = client
            .head(url)
            .header("User-Agent", "ii-package-manager/1.0")
            .send()
            .await
            .map_err(|e| IiError::DownloadFailed(e.to_string()))?;

        if !response.status().is_success() {
            return Err(IiError::DownloadFailed(format!(
                "HTTP {} from headers",
                response.status()
            )));
        }

        // Check Content-Disposition header for filename with version
        if let Some(content_disposition) = response.headers().get("content-disposition") {
            let content_disposition = content_disposition.to_str().map_err(|e| {
                IiError::DownloadFailed(format!("Invalid content-disposition header: {}", e))
            })?;

            // Extract filename from Content-Disposition header
            if let Some(filename) = extract_filename_from_content_disposition(content_disposition) {
                // Try to extract semantic version from filename (e.g., package-1.2.3.tar.gz)
                if let Some(version) = extract_version_from_url(&filename) {
                    return Ok(version);
                }

                // Fallback: Extract build number from filename (e.g., code-stable-x64-1707999370.tar.gz)
                if let Some(build_number) = extract_build_number_from_filename(&filename) {
                    return Ok(build_number);
                }
            }
        }

        Err(IiError::VersionCheckFailed(
            "No version found in Content-Disposition header".to_string(),
        ))
    }
}

fn package_matches_repo_name(package: &str, repo_name: &str) -> bool {
    let normalize = |value: &str| -> String {
        value
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .flat_map(|c| c.to_lowercase())
            .collect::<String>()
    };

    normalize(package) == normalize(repo_name)
}

/// Synchronous wrapper for TarballHandler::find_package
pub fn tarball_find_package_sync(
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
            let handler = TarballHandler;
            handler.find_package(repo, repo_name, package).await
        })
}

/// Synchronous wrapper for TarballHandler::list_packages
pub fn tarball_list_packages_sync(repo: &RepoConfig, repo_name: &str) -> Result<Vec<PackageInfo>> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| {
            crate::core::errors::IiError::Unknown("No tokio runtime available".to_string())
        })?
        .block_on(async {
            let handler = TarballHandler;
            handler.list_packages(repo, repo_name).await
        })
}

/// Synchronous wrapper for TarballHandler::check_latest_version
pub fn tarball_check_latest_version_sync(repo: &RepoConfig) -> Result<String> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| {
            crate::core::errors::IiError::Unknown("No tokio runtime available".to_string())
        })?
        .block_on(async {
            let handler = TarballHandler;
            handler.check_latest_version(repo).await
        })
}

/// Extract package name from URL
fn extract_package_name(url: &str) -> String {
    // Simple extraction from URL path
    url.split('/')
        .next_back()
        .unwrap_or(url)
        .split('-')
        .next()
        .unwrap_or("package")
        .to_string()
}

/// Extract version from a URL
fn extract_version_from_url(url: &str) -> Option<String> {
    // Pattern: package-1.2.3.tar.gz or /path/package-2.0.0-beta.tar.xz
    VERSION_REGEX
        .captures(url)?
        .get(1)?
        .as_str()
        .to_string()
        .into()
}

/// Extract filename from Content-Disposition header
/// Format: attachment; filename="code-stable-x64-1707999370.tar.gz"
fn extract_filename_from_content_disposition(content_disposition: &str) -> Option<String> {
    // Parse the Content-Disposition header to extract filename
    // Handles formats like:
    // - attachment; filename="file.tar.gz"
    // - attachment; filename=file.tar.gz
    // - inline; filename="file.tar.gz"

    let parts: Vec<&str> = content_disposition.split(';').collect();
    for part in parts {
        let part = part.trim();
        if let Some(filename) = part.strip_prefix("filename=") {
            let filename = filename.trim();
            // Remove quotes if present
            let filename = filename.trim_matches('"');
            return Some(filename.to_string());
        }
    }
    None
}

/// Extract build number from filename (for VSCode and similar packages)
/// Pattern: code-stable-x64-1707999370.tar.gz -> 1707999370
fn extract_build_number_from_filename(filename: &str) -> Option<String> {
    // Look for a sequence of digits at the end of the filename before the extension
    // Pattern: something-1234567890.tar.gz -> 1234567890
    let build_regex = regex::Regex::new(r"-(\d{10,})\.").ok()?;
    build_regex
        .captures(filename)?
        .get(1)?
        .as_str()
        .to_string()
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_version_from_url() {
        let url = "https://example.com/myapp-1.2.3.tar.gz";
        let version = extract_version_from_url(url);
        assert_eq!(version, Some("1.2.3".to_string()));

        let url = "/downloads/package-2.0.0-beta.tar.xz";
        let version = extract_version_from_url(url);
        assert_eq!(version, Some("2.0.0-beta".to_string()));

        let url = "https://example.com/latest";
        let version = extract_version_from_url(url);
        assert_eq!(version, None);
    }

    #[test]
    fn test_extract_package_name() {
        let url = "https://example.com/vim/vim-8.2.tar.gz";
        let name = extract_package_name(url);
        assert_eq!(name, "vim");

        let url = "https://example.com/package";
        let name = extract_package_name(url);
        assert_eq!(name, "package");
    }
}
