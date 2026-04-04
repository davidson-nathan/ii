use futures_util::stream::StreamExt;
use indicatif::{ProgressBar, ProgressStyle};
use reqwest;
use sha2::Digest;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use tempfile::TempDir;

use crate::core::errors::{IiError, Result};
use crate::infra::progress::{apply_spinner_style, SpinnerOptions};
use crate::infra::rate_limit::RateLimiter;
use crate::infra::temp::create_temp_dir;
use std::sync::Arc;

/// Default timeout values for downloads
pub const DEFAULT_DOWNLOAD_TIMEOUT_SECS: u64 = 300;
pub const DEFAULT_CONNECT_TIMEOUT_SECS: u64 = 30;

/// Downloader for files with progress and verification
#[derive(Debug, Clone)]
pub struct Downloader {
    download_timeout_secs: u64,
    connect_timeout_secs: u64,
    client: Option<reqwest::Client>,
    rate_limiter: Option<Arc<RateLimiter>>,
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
        }
    }

    /// Initialize the async HTTP client
    fn get_client(&mut self) -> Result<reqwest::Client> {
        if self.client.is_none() {
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(self.download_timeout_secs))
                .connect_timeout(std::time::Duration::from_secs(self.connect_timeout_secs))
                .min_tls_version(reqwest::tls::Version::TLS_1_2)
                .https_only(true)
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
        self.download_internal(url, dest, true, None).await
    }

    /// Download a file without progress (async)
    pub async fn download(&mut self, url: &str, dest: &Path) -> Result<()> {
        self.download_internal(url, dest, false, None).await
    }

    /// Download a file to a string (async)
    pub async fn download_to_string(&mut self, url: &str) -> Result<String> {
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

        let text = response
            .text()
            .await
            .map_err(|e| IiError::DownloadFailed(e.to_string()))?;

        Ok(text)
    }

    /// Internal download implementation with atomic writes and optional verification
    async fn download_internal(
        &mut self,
        url: &str,
        dest: &Path,
        show_progress: bool,
        expected_sha256: Option<&str>,
    ) -> Result<()> {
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
                    let dt: chrono::DateTime<chrono::Utc> = modified.into();
                    // HTTP Date format: Sun, 06 Nov 1994 08:49:37 GMT
                    let http_date = dt.format("%a, %d %b %Y %H:%M:%S GMT").to_string();
                    tracing::debug!("Smart Caching: Adding If-Modified-Since: {}", http_date);
                    request_builder = request_builder.header("If-Modified-Since", http_date);
                }
            }
        }

        let response = request_builder
            .send()
            .await
            .map_err(|e| IiError::DownloadFailed(e.to_string()))?;

        if response.status() == reqwest::StatusCode::NOT_MODIFIED {
            tracing::info!("Cached: {} (Not Modified)", dest.display());
            return Ok(());
        }

        if !response.status().is_success() {
            return Err(IiError::DownloadFailed(format!(
                "HTTP {}",
                response.status()
            )));
        }

        let total_size = response.content_length().unwrap_or(0);

        let progress_bar = if show_progress {
            if total_size > 0 {
                let pb = ProgressBar::new(total_size);
                // Professional template: single-line layout to prevent terminal flooding
                // Uses calmer progress characters and cleaner formatting
                let filename = dest
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();

                pb.set_style(
                    ProgressStyle::default_bar()
                        .template("{prefix:.cyan} {msg}\n{bar:40} {bytes}/{total_bytes} @ {bytes_per_sec}")
                        .expect("invalid progress template")
                        .progress_chars("▓░"),
                );
                pb.set_prefix("Downloading");
                pb.set_message(filename);
                Some(pb)
            } else {
                let pb = ProgressBar::new_spinner();
                apply_spinner_style(
                    &pb,
                    SpinnerOptions::for_loading_animation(
                        crate::infra::loading_animations::LoadingAnimation::MovingDots,
                    ),
                );
                pb.set_message(format!(
                    "Downloading {}",
                    dest.file_name().unwrap_or_default().to_string_lossy()
                ));
                // Only update spinner occasionally to prevent flashing
                pb.enable_steady_tick(std::time::Duration::from_millis(300));
                Some(pb)
            }
        } else {
            None
        };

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

        let temp_filename = format!(".tmp_download_{}", uuid::Uuid::new_v4());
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

            let mut stream = response.bytes_stream();
            while let Some(chunk) = stream.next().await {
                let chunk = chunk.map_err(|e| {
                    let _ = std::fs::remove_file(&temp_path);
                    IiError::DownloadFailed(e.to_string())
                })?;

                dest_file.write_all(&chunk).map_err(|e| {
                    let _ = std::fs::remove_file(&temp_path);
                    IiError::DownloadFailed(e.to_string())
                })?;

                if let Some(h) = &mut hasher {
                    h.update(&chunk);
                }

                if let Some(pb) = &progress_bar {
                    pb.inc(chunk.len() as u64);
                }
            }

            // Sync to disk
            dest_file.flush().map_err(IiError::IoError)?;
            dest_file.sync_all().map_err(IiError::IoError)?;

            if let Some(pb) = &progress_bar {
                pb.finish_with_message("✓ Download complete");
            }

            // Verify
            if let Some(expected) = expected_sha256 {
                let result = hasher.unwrap().finalize();
                let computed_hash = hex::encode(result);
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
        Ok(hex::encode(result))
    }

    /// Download and verify a file (async)
    pub async fn download_and_verify(
        &mut self,
        url: &str,
        dest: &Path,
        expected_sha256: &str,
    ) -> Result<()> {
        self.download_internal(url, dest, false, Some(expected_sha256))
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
        self.download(url, &dest).await?;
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
            downloader.download(url, dest).await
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
                .download_and_verify(url, dest, expected_sha256)
                .await
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_download_to_string() {
        let mut _downloader = Downloader::new();
        // This test would need a real URL
        // let result = downloader.download_to_string("https://example.com").await;
        // assert!(result.is_ok());
    }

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
}
