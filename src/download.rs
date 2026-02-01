use indicatif::{ProgressBar, ProgressStyle};
use futures_util::stream::StreamExt;
use reqwest;
use sha2::Digest;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use tempfile::TempDir;

use crate::error::{IiError, Result};

/// Default timeout values for downloads
pub const DEFAULT_DOWNLOAD_TIMEOUT_SECS: u64 = 300;
pub const DEFAULT_CONNECT_TIMEOUT_SECS: u64 = 30;

/// Downloader for files with progress and verification
#[derive(Debug, Clone)]
pub struct Downloader {
    download_timeout_secs: u64,
    connect_timeout_secs: u64,
    client: Option<reqwest::Client>,
}

impl Downloader {
    /// Create a new Downloader with default timeouts
    pub fn new() -> Self {
        Self {
            download_timeout_secs: DEFAULT_DOWNLOAD_TIMEOUT_SECS,
            connect_timeout_secs: DEFAULT_CONNECT_TIMEOUT_SECS,
            client: None,
        }
    }

    /// Initialize the async HTTP client
    fn get_client(&mut self) -> Result<&reqwest::Client> {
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
        Ok(self.client.as_ref().unwrap())
    }

    /// Create a new Downloader with custom timeouts
    pub fn with_timeouts(download_timeout_secs: u64, connect_timeout_secs: u64) -> Self {
        Self {
            download_timeout_secs,
            connect_timeout_secs,
            client: None,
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
    
    /// Download a file with progress bar (async)
    pub async fn download_with_progress(
        &mut self,
        url: &str,
        dest: &Path,
    ) -> Result<()> {
        tracing::info!("Downloading: {} -> {}", url, dest.display());

        let client = self.get_client()?;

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

        let total_size = response
            .content_length()
            .unwrap_or(0);

        let progress_bar = if total_size > 0 {
            let pb = ProgressBar::new(total_size);
            pb.set_style(ProgressStyle::default_bar()
                .template("{msg}\n{bar:40.cyan/blue} {bytes}/{total_bytes} ({bytes_per_sec}, {eta})")
                .unwrap());
            pb.set_message(format!("Downloading {}", dest.file_name().unwrap_or_default().to_string_lossy()));
            pb
        } else {
            ProgressBar::new_spinner()
        };

        let mut dest_file = File::create(dest)
            .map_err(|e| IiError::DownloadFailed(e.to_string()))?;

        // Stream download to avoid loading entire file into memory
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| IiError::DownloadFailed(e.to_string()))?;
            dest_file.write_all(&chunk)
                .map_err(|e| IiError::DownloadFailed(e.to_string()))?;
            progress_bar.inc(chunk.len() as u64);
        }

        progress_bar.finish_with_message("Download complete");

        Ok(())
    }

    /// Download a file without progress (async)
    pub async fn download(&mut self, url: &str, dest: &Path) -> Result<()> {
        tracing::info!("Downloading: {} -> {}", url, dest.display());

        let client = self.get_client()?;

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

        let mut dest_file = File::create(dest)
            .map_err(|e| IiError::DownloadFailed(e.to_string()))?;

        // Stream download to avoid loading entire file into memory
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| IiError::DownloadFailed(e.to_string()))?;
            dest_file.write_all(&chunk)
                .map_err(|e| IiError::DownloadFailed(e.to_string()))?;
        }

        Ok(())
    }

    /// Download to a string (async)
    pub async fn download_to_string(&mut self, url: &str) -> Result<String> {
        tracing::info!("Fetching: {}", url);

        let client = self.get_client()?;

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

        let mut file = File::open(file)
            .map_err(|e| IiError::IoError(e))?;

        let mut hasher = sha2::Sha256::new();
        let mut buffer = [0u8; 8192];

        loop {
            let bytes_read = file.read(&mut buffer)
                .map_err(|e| IiError::IoError(e))?;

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
        self.download(url, dest).await?;
        self.verify_sha256(dest, expected_sha256)?;
        Ok(())
    }

    /// Download a file to a temporary location (async)
    /// Returns a tuple of (temp_dir, file_path) where temp_dir should be kept alive
    /// to prevent the directory from being deleted
    pub async fn download_to_temp(
        &mut self,
        url: &str,
        filename: &str,
    ) -> Result<(TempDir, std::path::PathBuf)> {
        let temp_dir = TempDir::new()
            .map_err(|e| IiError::IoError(e))?;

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
            downloader.download_and_verify(url, dest, expected_sha256).await
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_download_to_string() {
        let mut downloader = Downloader::new();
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
        assert_eq!(sha256, "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9");

        // Cleanup
        std::fs::remove_dir_all(&temp_dir).unwrap();
    }
}
