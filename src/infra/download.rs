use reqwest;
use sha2::Digest;
use std::fs::File;
use std::io::{IsTerminal, Read, Write};
use std::path::Path;
use tempfile::TempDir;
use url::Url;

use crate::core::errors::{IiError, Result};
use crate::infra::progress::{apply_spinner_style, BarConfig, SpinnerOptions};
use crate::infra::rate_limit::RateLimiter;
use crate::infra::temp::create_temp_dir;
use std::sync::Arc;

// Clear the interactive display on success, errors, and cancellation.
struct DownloadDisplay(indicatif::ProgressBar);

impl Drop for DownloadDisplay {
    fn drop(&mut self) {
        self.0.finish_and_clear();
    }
}

/// Default timeout values for downloads
pub const DEFAULT_DOWNLOAD_TIMEOUT_SECS: u64 = 300;
pub const DEFAULT_CONNECT_TIMEOUT_SECS: u64 = 30;

/// Environment variable that permits plain HTTP downloads (trusted local/air-gapped mirrors only).
pub const ALLOW_HTTP_ENV: &str = "II_ALLOW_HTTP";

/// Whether plain HTTP is permitted for network downloads.
///
/// Default is false (HTTPS only). Set `II_ALLOW_HTTP` to `1`, `true`, or `yes` to allow HTTP
/// for trusted local or air-gapped mirrors. This is an intentional security exception.
pub fn insecure_http_allowed() -> bool {
    match std::env::var(ALLOW_HTTP_ENV) {
        Ok(value) => {
            let normalized = value.trim().to_ascii_lowercase();
            matches!(normalized.as_str(), "1" | "true" | "yes" | "on")
        }
        Err(_) => false,
    }
}

/// Validate that a download URL uses an allowed scheme.
///
/// By default only `https` is accepted. Plain `http` is rejected unless
/// [`insecure_http_allowed`] is true. Other schemes (`file`, `ftp`, etc.) are always rejected.
pub fn validate_download_url(url: &str) -> Result<()> {
    validate_download_url_with_allow_http(url, insecure_http_allowed())
}

/// Validate a download URL with an explicit HTTP policy (for tests and call sites).
pub fn validate_download_url_with_allow_http(url: &str, allow_http: bool) -> Result<()> {
    let parsed = Url::parse(url).map_err(|e| IiError::SecurityError {
        reason: format!("Invalid download URL: {}", e),
        context: url.to_string(),
    })?;

    match parsed.scheme() {
        "https" => Ok(()),
        "http" if allow_http => {
            tracing::warn!(
                "Allowing insecure HTTP download ({} is set): {}",
                ALLOW_HTTP_ENV,
                url
            );
            Ok(())
        }
        "http" => Err(IiError::SecurityError {
            reason: "Only HTTPS download URLs are allowed by default".to_string(),
            context: format!(
                "url={}, set {}=1 to permit plain HTTP for trusted local mirrors",
                url, ALLOW_HTTP_ENV
            ),
        }),
        other => Err(IiError::SecurityError {
            reason: format!(
                "Unsupported URL scheme '{}'; only HTTPS is allowed for downloads",
                other
            ),
            context: url.to_string(),
        }),
    }
}

/// Downloader for files with progress and verification
#[derive(Debug, Clone)]
pub struct Downloader {
    download_timeout_secs: u64,
    connect_timeout_secs: u64,
    client: Option<reqwest::Client>,
    rate_limiter: Option<Arc<RateLimiter>>,
    max_download_bytes: u64,
}

impl Default for Downloader {
    fn default() -> Self {
        Self::new()
    }
}

impl Downloader {
    /// Create a new Downloader with default timeouts
    pub fn new() -> Self {
        Self {
            download_timeout_secs: DEFAULT_DOWNLOAD_TIMEOUT_SECS,
            connect_timeout_secs: DEFAULT_CONNECT_TIMEOUT_SECS,
            client: None,
            rate_limiter: None,
            max_download_bytes: 4 * 1024 * 1024 * 1024,
        }
    }

    /// Set the maximum number of bytes accepted from a download.
    pub fn with_max_download_bytes(mut self, bytes: u64) -> Self {
        self.max_download_bytes = bytes;
        self
    }

    /// Initialize the async HTTP client
    fn get_client(&mut self) -> Result<reqwest::Client> {
        if self.client.is_none() {
            let mut builder = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(self.download_timeout_secs))
                .connect_timeout(std::time::Duration::from_secs(self.connect_timeout_secs))
                .min_tls_version(reqwest::tls::Version::TLS_1_2);

            // Default: refuse cleartext HTTP at the client layer as well as in URL validation.
            // When II_ALLOW_HTTP is set, permit HTTP for trusted local/air-gapped mirrors.
            if !insecure_http_allowed() {
                builder = builder.https_only(true);
            }

            let client = builder
                .build()
                .map_err(|e| IiError::DownloadFailed(e.to_string()))?;
            self.client = Some(client);
        }
        Ok(self.client.as_ref().unwrap().clone())
    }

    /// Create a new Downloader with custom timeouts
    pub fn with_timeouts(download_timeout_secs: u64, connect_timeout_secs: u64) -> Self {
        Self {
            download_timeout_secs,
            connect_timeout_secs,
            client: None,
            rate_limiter: None,
            max_download_bytes: 4 * 1024 * 1024 * 1024,
        }
    }

    /// Set download timeout
    pub fn set_download_timeout(&mut self, secs: u64) {
        self.download_timeout_secs = secs;
        self.client = None; // Reset client to use new timeout
    }

    /// Set connect timeout
    pub fn set_connect_timeout(&mut self, secs: u64) {
        self.connect_timeout_secs = secs;
        self.client = None; // Reset client to use new timeout
    }

    /// Set the rate limiter
    pub fn with_rate_limiter(mut self, limiter: Arc<RateLimiter>) -> Self {
        self.rate_limiter = Some(limiter);
        self
    }

    /// Download a file with progress bar (async)
    /// Download a file with progress bar (async)
    pub async fn download_with_progress(&mut self, url: &str, dest: &Path) -> Result<()> {
        self.download_internal(url, dest, true, None, None).await
    }

    /// Download a file without progress (async)
    pub async fn download(&mut self, url: &str, dest: &Path) -> Result<()> {
        self.download_internal(url, dest, false, None, None).await
    }

    /// Download a file to a string (async)
    pub async fn download_to_string(&mut self, url: &str) -> Result<String> {
        validate_download_url(url)?;
        tracing::info!("Fetching: {}", url);

        let client = self.get_client()?;

        // Acquire rate limit permit if configured
        let _permit = if let Some(limiter) = &self.rate_limiter {
            Some(limiter.acquire(url).await)
        } else {
            None
        };

        let response = client
            .get(url)
            .send()
            .await
            .map_err(|e| IiError::DownloadFailed(e.to_string()))?;

        if !response.status().is_success() {
            return Err(IiError::DownloadFailed(format!(
                "HTTP {}",
                response.status()
            )));
        }

        let mut response = response;
        const MAX_TEXT_BYTES: usize = 8 * 1024 * 1024;
        if response
            .content_length()
            .is_some_and(|n| n > MAX_TEXT_BYTES as u64)
        {
            return Err(IiError::DownloadFailed(
                "metadata exceeds size limit".into(),
            ));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(IiError::HttpError)? {
            if chunk.len() > MAX_TEXT_BYTES.saturating_sub(bytes.len()) {
                return Err(IiError::DownloadFailed(
                    "metadata exceeds size limit".into(),
                ));
            }
            bytes.extend_from_slice(&chunk);
        }
        String::from_utf8(bytes).map_err(|e| IiError::DownloadFailed(e.to_string()))
    }

    /// Internal download implementation with atomic writes and optional verification
    async fn download_internal(
        &mut self,
        url: &str,
        dest: &Path,
        show_progress: bool,
        expected_sha256: Option<&str>,
        size_hint: Option<u64>,
    ) -> Result<()> {
        validate_download_url(url)?;
        tracing::info!("Downloading: {} -> {}", url, dest.display());

        let client = self.get_client()?;

        // Acquire rate limit permit if configured
        let _permit = if let Some(limiter) = &self.rate_limiter {
            Some(limiter.acquire(url).await)
        } else {
            None
        };

        let mut request_builder = client.get(url);

        // Smart Caching Logic
        if dest.exists() {
            if let Ok(metadata) = std::fs::metadata(dest) {
                if let Ok(modified) = metadata.modified() {
                    let dt: crate::core::time::Timestamp = modified.into();
                    // HTTP Date format: Sun, 06 Nov 1994 08:49:37 GMT
                    let http_date = dt.format("%a, %d %b %Y %H:%M:%S GMT").to_string();
                    tracing::debug!("Smart Caching: Adding If-Modified-Since: {}", http_date);
                    request_builder = request_builder.header("If-Modified-Since", http_date);
                }
            }
        }

        // Show activity while DNS, TLS, redirects, or response headers are pending.
        let show_display = show_progress
            && crate::infra::terminal::progress_enabled()
            && std::io::stderr().is_terminal();
        let mut progress_bar = show_display.then(|| {
            let pb = BarConfig::default().build();
            let options = SpinnerOptions::for_loading_animation(
                crate::infra::progress::animations::LoadingAnimation::MovingDots,
            );
            apply_spinner_style(&pb, options);
            pb.set_style(
                crate::infra::progress::spinner::spinner_style(options)
                    .template("{spinner} {msg} {bytes} @ {bytes_per_sec}")
                    .expect("valid download spinner template"),
            );
            pb.set_message(format!(
                "Downloading {}",
                dest.file_name().unwrap_or_default().to_string_lossy()
            ));
            pb.enable_steady_tick(std::time::Duration::from_millis(300));
            DownloadDisplay(pb)
        });

        let response = request_builder
            .send()
            .await
            .map_err(|e| IiError::DownloadFailed(e.to_string()))?;

        if response.status() == reqwest::StatusCode::NOT_MODIFIED {
            tracing::info!("Cached: {} (Not Modified)", dest.display());
            return crate::infra::verification::verify_file(dest, expected_sha256);
        }

        if !response.status().is_success() {
            return Err(IiError::DownloadFailed(format!(
                "HTTP {}",
                response.status()
            )));
        }

        let total_size = response.content_length().unwrap_or(0);
        if total_size > self.max_download_bytes {
            return Err(IiError::DownloadFailed(
                "download exceeds size limit".into(),
            ));
        }

        // Release metadata can supply a display total when the server omits Content-Length.
        // Size limits still use the actual response length and streamed byte count.
        let display_size = (total_size > 0)
            .then_some(total_size)
            .or(size_hint.filter(|&size| size > 0));
        if let (true, Some(size)) = (show_display, display_size) {
            drop(progress_bar.take());
            let pb = BarConfig::download(size).build();
            pb.set_prefix("Downloading");
            pb.enable_steady_tick(std::time::Duration::from_millis(100));
            progress_bar = Some(DownloadDisplay(pb));
        }

        // Atomic File Write Pattern:
        // 1. Write to .tmp.<uuid> in the same directory (ensures atomic rename is possible)
        // 2. Compute hash while writing (streaming)
        // 3. Close file
        // 4. Verify hash (if expected)
        // 5. Rename tmp to target

        let parent_dir = dest.parent().unwrap_or_else(|| Path::new("."));
        if !parent_dir.exists() {
            std::fs::create_dir_all(parent_dir).map_err(IiError::IoError)?;
        }

        let temp_filename = format!(".tmp_download_{}", crate::infra::random::random_uuid_v4()?);
        let temp_path = parent_dir.join(temp_filename);

        // Scope for file writing to ensure it's closed before rename
        {
            let mut dest_file =
                File::create(&temp_path).map_err(|e| IiError::DownloadFailed(e.to_string()))?;

            let mut hasher = if expected_sha256.is_some() {
                Some(sha2::Sha256::new())
            } else {
                None
            };

            let mut response = response;
            let mut received = 0u64;
            while let Some(chunk) = response.chunk().await.map_err(|e| {
                let _ = std::fs::remove_file(&temp_path);
                IiError::DownloadFailed(e.to_string())
            })? {
                received = received.saturating_add(chunk.len() as u64);
                if received > self.max_download_bytes {
                    drop(dest_file);
                    let _ = std::fs::remove_file(&temp_path);
                    return Err(IiError::DownloadFailed(
                        "download exceeds size limit".into(),
                    ));
                }
                dest_file.write_all(&chunk).map_err(|e| {
                    let _ = std::fs::remove_file(&temp_path);
                    IiError::DownloadFailed(e.to_string())
                })?;

                if let Some(h) = &mut hasher {
                    h.update(&chunk);
                }

                if let Some(pb) = &progress_bar {
                    pb.0.inc(chunk.len() as u64);
                }
            }

            // Sync to disk
            dest_file.flush().map_err(IiError::IoError)?;
            dest_file.sync_all().map_err(IiError::IoError)?;

            drop(progress_bar);

            // Verify
            if let Some(expected) = expected_sha256 {
                let result = hasher.unwrap().finalize();
                let computed_hash = crate::infra::encoding::hex_encode(result);
                let expected_normalized = expected.trim_start_matches("sha256:").to_lowercase();

                if computed_hash.to_lowercase() != expected_normalized {
                    // Fail!
                    drop(dest_file); // Close handle
                    let _ = std::fs::remove_file(&temp_path);

                    tracing::error!("SHA256 verification failed");
                    tracing::error!("Expected: {}", expected);
                    tracing::error!("Computed: {}", computed_hash);

                    return Err(IiError::VerificationFailed(dest.display().to_string()));
                } else {
                    tracing::info!("SHA256 verification passed");
                }
            }
        } // dest_file check dropped

        // Atomic rename
        std::fs::rename(&temp_path, dest).map_err(|e| {
            let _ = std::fs::remove_file(&temp_path);
            IiError::IoError(e)
        })?;

        Ok(())
    }

    /// Verify SHA256 hash of a file
    pub fn verify_sha256(&self, file: &Path, expected: &str) -> Result<bool> {
        tracing::info!("Verifying SHA256: {}", file.display());

        if !file.exists() {
            return Err(IiError::FileNotFound(file.to_path_buf()));
        }

        let computed = self.compute_sha256(file)?;

        let expected_normalized = expected.trim_start_matches("sha256:").to_lowercase();
        let computed_normalized = computed.to_lowercase();

        if computed_normalized == expected_normalized {
            tracing::info!("SHA256 verification passed");
            Ok(true)
        } else {
            tracing::error!("SHA256 verification failed");
            tracing::error!("Expected: {}", expected);
            tracing::error!("Computed: {}", computed);
            Err(IiError::VerificationFailed(file.display().to_string()))
        }
    }

    /// Compute SHA256 hash of a file
    pub fn compute_sha256(&self, file: &Path) -> Result<String> {
        tracing::info!("Computing SHA256: {}", file.display());

        let mut file = File::open(file).map_err(IiError::IoError)?;

        let mut hasher = sha2::Sha256::new();
        let mut buffer = [0u8; 8192];

        loop {
            let bytes_read = file.read(&mut buffer).map_err(IiError::IoError)?;

            if bytes_read == 0 {
                break;
            }

            hasher.update(&buffer[..bytes_read]);
        }

        let result = hasher.finalize();
        Ok(crate::infra::encoding::hex_encode(result))
    }

    /// Download and verify a file (async)
    pub async fn download_and_verify(
        &mut self,
        url: &str,
        dest: &Path,
        expected_sha256: &str,
    ) -> Result<()> {
        self.download_internal(url, dest, false, Some(expected_sha256), None)
            .await
    }

    /// Download with interactive progress and verify before publishing the file.
    pub async fn download_and_verify_with_progress(
        &mut self,
        url: &str,
        dest: &Path,
        expected_sha256: &str,
    ) -> Result<()> {
        self.download_internal(url, dest, true, Some(expected_sha256), None)
            .await
    }

    /// Show progress using release metadata when Content-Length is unavailable.
    pub(crate) async fn download_with_size_hint(
        &mut self,
        url: &str,
        dest: &Path,
        expected_sha256: Option<&str>,
        size_hint: u64,
    ) -> Result<()> {
        self.download_internal(url, dest, true, expected_sha256, Some(size_hint))
            .await
    }

    /// Download a file to a temporary location (async)
    /// Returns a tuple of (temp_dir, file_path) where temp_dir should be kept alive
    /// to prevent the directory from being deleted
    pub async fn download_to_temp(
        &mut self,
        url: &str,
        filename: &str,
    ) -> Result<(TempDir, std::path::PathBuf)> {
        let temp_dir = create_temp_dir()?;

        let dest = temp_dir.path().join(filename);
        self.download_with_progress(url, &dest).await?;
        Ok((temp_dir, dest))
    }
}

/// Synchronous wrapper for downloading a single file
pub fn download_file_sync(url: &str, dest: &Path) -> Result<()> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| IiError::Unknown("No tokio runtime available".to_string()))?
        .block_on(async {
            let mut downloader = Downloader::new();
            downloader.download_with_progress(url, dest).await
        })
}

/// Synchronous wrapper for downloading a single file with progress
pub fn download_file_with_progress_sync(url: &str, dest: &Path) -> Result<()> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| IiError::Unknown("No tokio runtime available".to_string()))?
        .block_on(async {
            let mut downloader = Downloader::new();
            downloader.download_with_progress(url, dest).await
        })
}

/// Synchronous wrapper for downloading to a string
pub fn download_to_string_sync(url: &str) -> Result<String> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| IiError::Unknown("No tokio runtime available".to_string()))?
        .block_on(async {
            let mut downloader = Downloader::new();
            downloader.download_to_string(url).await
        })
}

/// Synchronous wrapper for downloading and verifying a file
pub fn download_and_verify_sync(url: &str, dest: &Path, expected_sha256: &str) -> Result<()> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| IiError::Unknown("No tokio runtime available".to_string()))?
        .block_on(async {
            let mut downloader = Downloader::new();
            downloader
                .download_and_verify_with_progress(url, dest, expected_sha256)
                .await
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_sha256() {
        // Create a test file
        let temp_dir = std::env::temp_dir().join("ii-test");
        std::fs::create_dir_all(&temp_dir).unwrap();

        let test_file = temp_dir.join("test.txt");
        std::fs::write(&test_file, "hello world").unwrap();

        let downloader = Downloader::new();
        let sha256 = downloader.compute_sha256(&test_file).unwrap();

        // SHA256 of "hello world"
        assert_eq!(
            sha256,
            "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9"
        );

        // Cleanup
        std::fs::remove_dir_all(&temp_dir).unwrap();
    }

    #[test]
    fn https_url_is_accepted() {
        assert!(
            validate_download_url_with_allow_http("https://example.com/pkg.tar.gz", false).is_ok()
        );
    }

    #[test]
    fn http_url_is_rejected_by_default() {
        let result = validate_download_url_with_allow_http("http://example.com/pkg.tar.gz", false);
        assert!(result.is_err());
        let message = result.unwrap_err().to_string();
        assert!(message.contains("HTTPS"));
        assert!(message.contains(ALLOW_HTTP_ENV));
    }

    #[test]
    fn http_url_is_allowed_when_override_enabled() {
        assert!(
            validate_download_url_with_allow_http("http://mirror.local/pkg.tar.gz", true).is_ok()
        );
    }

    #[test]
    fn non_http_schemes_are_rejected() {
        for url in [
            "ftp://example.com/pkg.tar.gz",
            "file:///tmp/pkg.tar.gz",
            "git://github.com/owner/repo",
        ] {
            let result = validate_download_url_with_allow_http(url, true);
            assert!(result.is_err(), "expected rejection for {}", url);
        }
    }

    #[test]
    fn invalid_url_is_rejected() {
        let result = validate_download_url_with_allow_http("not-a-url", false);
        assert!(result.is_err());
    }
}
