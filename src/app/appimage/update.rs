//! AppImage update logic.

use super::types::{AppImageHandler, AppImageUpdateInfo};
use crate::core::errors::{IiError, Result};
use crate::core::history::{compare_versions, VersionCompare};
use crate::core::IoResultExt;
use crate::infra::download::Downloader;
use std::cmp::Ordering;
use std::fs;
use std::path::Path;

impl AppImageHandler {
    pub async fn check_for_update(
        &self,
        current_version: &str,
        source_url: &str,
    ) -> Result<Option<AppImageUpdateInfo>> {
        if !super::install::is_url(source_url) {
            return Err(IiError::InvalidOperation(
                "AppImage update checks require an HTTP(S) source URL".to_string(),
            ));
        }

        let client = reqwest::Client::new();
        let response = client.head(source_url).send().await?;
        let mut resolved_url = response.url().to_string();
        let mut content_length = response.content_length();

        if !response.status().is_success()
            || response.status() == reqwest::StatusCode::METHOD_NOT_ALLOWED
        {
            let fallback = client.get(source_url).send().await?;
            if !fallback.status().is_success() {
                return Err(IiError::VersionCheckFailed(format!(
                    "Failed to check AppImage update at {}: HTTP {}",
                    source_url,
                    fallback.status()
                )));
            }
            resolved_url = fallback.url().to_string();
            content_length = fallback.content_length();
        }

        let latest_version = infer_version_from_source(&resolved_url).ok_or_else(|| {
            IiError::VersionCheckFailed(format!(
                "Unable to infer AppImage version from URL '{}'",
                resolved_url
            ))
        })?;

        if Self::compare_versions(current_version, &latest_version) == Ordering::Less {
            self.output.show_update_available(
                &super::types::infer_package_name(source_url),
                current_version,
                &latest_version,
                content_length,
            );
            return Ok(Some(AppImageUpdateInfo {
                current_version: current_version.to_string(),
                latest_version,
                download_url: resolved_url,
                download_size: content_length,
            }));
        }

        Ok(None)
    }

    pub fn compare_versions(current: &str, latest: &str) -> Ordering {
        match compare_versions(current, latest) {
            VersionCompare::Greater => Ordering::Less,
            VersionCompare::Equal => Ordering::Equal,
            VersionCompare::Lesser => Ordering::Greater,
        }
    }

    pub async fn update(
        &self,
        source_url: &str,
        current_version: &str,
        installed_path: &Path,
    ) -> Result<Option<AppImageUpdateInfo>> {
        let update = match self.check_for_update(current_version, source_url).await? {
            Some(info) => info,
            None => return Ok(None),
        };

        if self.dry_run {
            return Ok(Some(update));
        }

        let temp_path = self.downloads_cache_dir().join(format!(
            ".tmp-{}.AppImage",
            super::install::safe_component(&update.latest_version)
        ));
        let mut downloader = Downloader::new().with_rate_limiter(self.config.rate_limiter.clone());
        downloader
            .download(&update.download_url, &temp_path)
            .await?;
        self.make_executable(&temp_path)?;
        self.output.show_install("Making executable...", 100);

        fs::copy(&temp_path, installed_path).to_io_result()?;
        self.make_executable(installed_path)?;
        self.output.show_install("Replacing old version...", 100);
        let _ = fs::remove_file(&temp_path);

        Ok(Some(update))
    }
}

fn infer_version_from_source(source: &str) -> Option<String> {
    super::install::source_filename(source)
        .ok()
        .and_then(|filename| super::install::parse_metadata_from_filename(&filename))
        .and_then(|metadata| metadata.version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_versions_matches_expected_ordering() {
        assert_eq!(
            AppImageHandler::compare_versions("1.0.0", "1.1.0"),
            Ordering::Less
        );
        assert_eq!(
            AppImageHandler::compare_versions("1.1.0", "1.1.0"),
            Ordering::Equal
        );
        assert_eq!(
            AppImageHandler::compare_versions("2.0.0", "1.1.0"),
            Ordering::Greater
        );
    }
}
