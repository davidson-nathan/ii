use std::path::Path;
use std::sync::Arc;

use url::Url;

use crate::app::tar_install::{TarInstallError, TarInstallResult};
use crate::infra::download::Downloader;
use crate::infra::rate_limit::RateLimiter;

#[derive(Debug, Clone)]
pub struct TarDownloader {
    inner: Downloader,
}

impl TarDownloader {
    pub fn new(rate_limiter: Option<Arc<RateLimiter>>) -> Self {
        let inner = if let Some(limiter) = rate_limiter {
            Downloader::new().with_rate_limiter(limiter)
        } else {
            Downloader::new()
        };
        Self { inner }
    }

    pub fn validate_https(url: &str) -> TarInstallResult<()> {
        let parsed = Url::parse(url)
            .map_err(|e| TarInstallError::InvalidMetadata(format!("invalid URL: {}", e)))?;
        if parsed.scheme() != "https" {
            return Err(TarInstallError::InvalidMetadata(
                "only HTTPS URLs are allowed for tar installs".to_string(),
            ));
        }
        Ok(())
    }

    pub async fn download(
        &mut self,
        url: &str,
        destination: &Path,
        expected_sha256: Option<&str>,
    ) -> TarInstallResult<()> {
        Self::validate_https(url)?;
        if let Some(expected) = expected_sha256 {
            self.inner
                .download_and_verify(url, destination, expected)
                .await?;
        } else {
            self.inner.download_with_progress(url, destination).await?;
        }
        Ok(())
    }

    pub async fn download_to_string(&mut self, url: &str) -> TarInstallResult<String> {
        Self::validate_https(url)?;
        Ok(self.inner.download_to_string(url).await?)
    }

    pub async fn download_resumable(
        &mut self,
        url: &str,
        destination: &Path,
    ) -> TarInstallResult<()> {
        if destination.exists() {
            return Ok(());
        }
        self.download(url, destination, None).await
    }
}

#[cfg(test)]
mod tests {
    use super::TarDownloader;

    #[test]
    fn https_url_is_accepted() {
        assert!(TarDownloader::validate_https("https://example.com/tool.tar.gz").is_ok());
    }

    #[test]
    fn http_url_is_rejected() {
        let result = TarDownloader::validate_https("http://example.com/tool.tar.gz");
        assert!(result.is_err());
    }

    #[test]
    fn invalid_url_is_rejected() {
        let result = TarDownloader::validate_https("not-a-url");
        assert!(result.is_err());
    }
}
