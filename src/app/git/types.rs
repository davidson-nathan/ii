use crate::core::errors::{IiError, Result};
use crate::core::models::package_info::PackageInfo;
use reqwest::header::AUTHORIZATION;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use tokio::time::sleep;

const GITHUB_PER_PAGE: usize = 100;
const GITLAB_PER_PAGE: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GitPlatform {
    GitHub,
    GitLab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssetFormat {
    TarGz,
    TarXz,
    TarBz2,
    TarZst,
    Zip,
    Rpm,
    Deb,
    AppImage,
    Unknown,
}

impl AssetFormat {
    pub fn is_supported_install_format(self) -> bool {
        !matches!(self, Self::Unknown)
    }

    pub const fn supported_install_formats_display() -> &'static str {
        "tar.gz, tar.xz, tar.bz2, tar.zst, zip, rpm, deb, appimage"
    }

    pub fn from_cli(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "tar.gz" | "targz" | "tgz" => Ok(Self::TarGz),
            "tar.xz" | "tarxz" => Ok(Self::TarXz),
            "tar.bz2" | "tarbz2" => Ok(Self::TarBz2),
            "tar.zst" | "tarzst" | "zst" => Ok(Self::TarZst),
            "zip" => Ok(Self::Zip),
            "rpm" => Ok(Self::Rpm),
            "deb" => Ok(Self::Deb),
            "appimage" => Ok(Self::AppImage),
            other => Err(IiError::ValidationError(format!(
                "Unsupported git asset format '{}'. Supported values: {}",
                other,
                Self::supported_install_formats_display()
            ))),
        }
    }

    pub fn to_repo_type(self) -> &'static str {
        match self {
            Self::TarGz | Self::TarXz | Self::TarBz2 | Self::TarZst | Self::Zip => "tar",
            Self::Rpm => "rpm",
            Self::Deb => "deb",
            Self::AppImage | Self::Unknown => "appimage",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Architecture {
    X86_64,
    Aarch64,
    Armv7l,
    Armhf,
    I686,
    Unknown(String),
}

impl Architecture {
    pub fn from_cli(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "x86_64" | "amd64" => Self::X86_64,
            "aarch64" | "arm64" => Self::Aarch64,
            "armv7l" | "armv7" => Self::Armv7l,
            "armhf" => Self::Armhf,
            "i686" | "x86" | "386" => Self::I686,
            other => Self::Unknown(other.to_string()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Libc {
    Gnu,
    Musl,
}

impl Libc {
    pub fn from_cli(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "gnu" | "glibc" => Ok(Self::Gnu),
            "musl" => Ok(Self::Musl),
            other => Err(IiError::ValidationError(format!(
                "Unsupported libc '{}'. Supported values: gnu, musl",
                other
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum OperatingSystem {
    Linux,
    FreeBsd,
    MacOs,
    Unknown(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitInstallOptions {
    pub format: Option<String>,
    pub asset: Option<String>,
    #[serde(default)]
    pub prerelease: bool,
    pub version: Option<String>,
    pub arch: Option<String>,
    pub libc: Option<String>,
    /// Install specific component from multi-binary packages
    pub component: Option<String>,
    /// Link all binaries from the package (for language toolchains)
    #[serde(default)]
    pub link_all: bool,
    /// Desktop file creation preference: None=ask, Some(true)=always, Some(false)=never
    #[serde(default)]
    pub create_desktop: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitTarget {
    pub platform: GitPlatform,
    pub original_url: String,
    pub host: String,
    pub owner: String,
    pub repo: String,
    pub project_path: String,
    pub api_base_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitAsset {
    #[serde(default)]
    pub digest: Option<String>,
    pub name: String,
    pub download_url: String,
    pub size: u64,
    pub format: AssetFormat,
    pub architecture: Option<Architecture>,
    pub libc: Option<Libc>,
    pub operating_system: Option<OperatingSystem>,
}

impl GitAsset {
    pub fn from_name_and_url(name: String, download_url: String, size: u64) -> Self {
        Self {
            digest: None,
            format: super::releases::detect_format(&name),
            architecture: super::releases::extract_architecture(&name),
            libc: super::releases::extract_libc(&name),
            operating_system: super::releases::extract_operating_system(&name),
            name,
            download_url,
            size,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitRelease {
    pub version: String,
    pub name: Option<String>,
    pub prerelease: bool,
    pub assets: Vec<GitAsset>,
}

impl GitRelease {
    pub fn find_asset_by_name(&self, asset_name: &str) -> Option<&GitAsset> {
        self.assets.iter().find(|asset| asset.name == asset_name)
    }

    pub fn to_package_info(&self, target: &GitTarget, asset: &GitAsset) -> PackageInfo {
        PackageInfo {
            name: target.repo.clone(),
            version: self.version.clone(),
            filename: asset.name.clone(),
            sha256: None,
            verified_key_fingerprint: None,
            url: asset.download_url.clone(),
            repo_name: String::new(),
            dependencies: Vec::new(),
            install_dir: None,
            launcher_path: None,
            desktop_entry_path: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FormatSelector {
    preferred_formats: Vec<AssetFormat>,
    preferred_asset_name: Option<String>,
    architecture: Architecture,
    libc: Option<Libc>,
    operating_system: OperatingSystem,
}

impl FormatSelector {
    pub fn from_options(options: &GitInstallOptions) -> Result<Self> {
        let preferred_formats = if let Some(value) = &options.format {
            vec![AssetFormat::from_cli(value)?]
        } else {
            super::releases::default_format_preference()
        };

        let architecture = options
            .arch
            .as_deref()
            .map(Architecture::from_cli)
            .unwrap_or_else(super::releases::detect_architecture);

        let libc = if let Some(value) = options.libc.as_deref() {
            Some(Libc::from_cli(value)?)
        } else if matches!(
            super::releases::detect_operating_system(),
            OperatingSystem::Linux
        ) {
            Some(super::releases::detect_libc())
        } else {
            None
        };

        Ok(Self {
            preferred_formats,
            preferred_asset_name: options.asset.clone(),
            architecture,
            libc,
            operating_system: super::releases::detect_operating_system(),
        })
    }

    pub fn select_best_format<'a>(&self, assets: &'a [GitAsset]) -> Result<&'a GitAsset> {
        if assets.is_empty() {
            return Err(IiError::PackageOperationFailed(
                "Release does not contain downloadable assets".to_string(),
            ));
        }

        if let Some(name) = &self.preferred_asset_name {
            if let Ok(index) = name.trim().parse::<usize>() {
                if index == 0 || index > assets.len() {
                    return Err(IiError::PackageOperationFailed(format!(
                        "Asset index {} is out of range (1-{})",
                        index,
                        assets.len()
                    )));
                }
                return assets.get(index - 1).ok_or_else(|| {
                    IiError::PackageOperationFailed("Invalid release asset index".to_string())
                });
            }

            if let Some(asset) = assets.iter().find(|asset| &asset.name == name) {
                return Ok(asset);
            }
            return Err(IiError::PackageOperationFailed(format!(
                "Requested asset '{}' not found in release assets",
                name
            )));
        }

        for preferred_format in &self.preferred_formats {
            if let Some(asset) = assets.iter().find(|asset| {
                asset.format == *preferred_format && self.match_asset(asset, *preferred_format)
            }) {
                return Ok(asset);
            }
        }

        for preferred_format in &self.preferred_formats {
            if let Some(asset) = assets
                .iter()
                .find(|asset| asset.format == *preferred_format)
            {
                return Ok(asset);
            }
        }

        assets.first().ok_or_else(|| {
            IiError::PackageOperationFailed(
                "Release does not contain downloadable assets".to_string(),
            )
        })
    }

    pub fn get_available_formats(&self, assets: &[GitAsset]) -> Vec<AssetFormat> {
        let mut formats = Vec::new();
        for asset in assets {
            if !formats.contains(&asset.format) {
                formats.push(asset.format);
            }
        }
        formats
    }

    pub fn match_asset(&self, asset: &GitAsset, format: AssetFormat) -> bool {
        if asset.format != format {
            return false;
        }

        if let Some(asset_os) = &asset.operating_system {
            if *asset_os != self.operating_system {
                return false;
            }
        }

        if let Some(asset_arch) = &asset.architecture {
            if *asset_arch != self.architecture {
                return false;
            }
        }

        if let (Some(target_libc), Some(asset_libc)) = (self.libc, asset.libc) {
            if target_libc != asset_libc {
                return false;
            }
        }

        true
    }
}

#[derive(Debug, Clone)]
pub struct GitReleaseClient {
    github: GitHubClient,
    gitlab: GitLabClient,
}

impl GitReleaseClient {
    pub fn new() -> Result<Self> {
        let http = super::releases::build_http_client()?;
        Ok(Self {
            github: GitHubClient::new(http.clone()),
            gitlab: GitLabClient::new(http),
        })
    }

    pub async fn fetch_latest(
        &self,
        target: &GitTarget,
        include_prerelease: bool,
    ) -> Result<GitRelease> {
        match target.platform {
            GitPlatform::GitHub => self.github.fetch_latest(target, include_prerelease).await,
            GitPlatform::GitLab => self.gitlab.fetch_latest(target, include_prerelease).await,
        }
    }

    pub async fn fetch_version(&self, target: &GitTarget, version: &str) -> Result<GitRelease> {
        match target.platform {
            GitPlatform::GitHub => self.github.fetch_release(target, version).await,
            GitPlatform::GitLab => self.gitlab.fetch_release(target, version).await,
        }
    }

    pub async fn check_for_update(
        &self,
        target: &GitTarget,
        current_version: &str,
        include_prerelease: bool,
    ) -> Result<Option<GitRelease>> {
        let latest = self.fetch_latest(target, include_prerelease).await?;
        if super::releases::compare_versions(current_version, &latest.version) == Ordering::Less {
            Ok(Some(latest))
        } else {
            Ok(None)
        }
    }

    pub fn compare_versions(current: &str, latest: &str) -> Ordering {
        super::releases::compare_versions(current, latest)
    }

    pub async fn update(
        &self,
        target: &GitTarget,
        current_version: &str,
        options: &GitInstallOptions,
    ) -> Result<Option<(GitRelease, GitAsset)>> {
        let maybe_update = self
            .check_for_update(target, current_version, options.prerelease)
            .await?;
        let release = match maybe_update {
            Some(release) => release,
            None => return Ok(None),
        };

        let selector = FormatSelector::from_options(options)?;
        let asset = selector.select_best_format(&release.assets)?.clone();
        Ok(Some((release, asset)))
    }
}

#[derive(Debug, Clone)]
pub struct GitHubClient {
    http: reqwest::Client,
}

impl GitHubClient {
    pub fn new(http: reqwest::Client) -> Self {
        Self { http }
    }

    pub async fn fetch_latest(
        &self,
        target: &GitTarget,
        include_prerelease: bool,
    ) -> Result<GitRelease> {
        let releases = self.fetch_releases(target).await?;
        releases
            .into_iter()
            .find(|release| include_prerelease || !release.prerelease)
            .ok_or_else(|| {
                IiError::PackageOperationFailed("No matching GitHub release found".to_string())
            })
    }

    pub async fn fetch_release(&self, target: &GitTarget, version: &str) -> Result<GitRelease> {
        let version = version.trim();
        if version.is_empty() {
            return Err(IiError::ValidationError(
                "Version must not be empty".to_string(),
            ));
        }

        let url = format!(
            "{}/repos/{}/{}/releases/tags/{}",
            target.api_base_url, target.owner, target.repo, version
        );
        let response = self.send_with_rate_limit(target, &url).await?;
        let payload: GitHubReleaseResponse = response.json().await?;
        Ok(payload.into_release())
    }

    pub async fn fetch_releases(&self, target: &GitTarget) -> Result<Vec<GitRelease>> {
        let mut page = 1;
        let mut releases = Vec::new();

        loop {
            let url = format!(
                "{}/repos/{}/{}/releases?per_page={}&page={}",
                target.api_base_url, target.owner, target.repo, GITHUB_PER_PAGE, page
            );

            // Try to fetch the page
            let response = match self.send_with_rate_limit(target, &url).await {
                Ok(resp) => resp,
                Err(IiError::HttpError(e))
                    if e.status() == Some(reqwest::StatusCode::UNPROCESSABLE_ENTITY) =>
                {
                    // 422 means we've gone past the last page
                    break;
                }
                Err(e) => return Err(e),
            };

            let payload: Vec<GitHubReleaseResponse> = response.json().await?;
            if payload.is_empty() {
                break;
            }

            releases.extend(payload.into_iter().map(GitHubReleaseResponse::into_release));
            if releases.len() < page * GITHUB_PER_PAGE {
                break;
            }
            page += 1;
        }

        if releases.is_empty() {
            return Err(IiError::PackageOperationFailed(
                "No GitHub releases found".to_string(),
            ));
        }

        Ok(releases)
    }

    async fn send_with_rate_limit(
        &self,
        target: &GitTarget,
        url: &str,
    ) -> Result<reqwest::Response> {
        let request = self.with_auth_headers(self.http.get(url));
        let response = request.send().await?;

        if response.status().is_success() {
            return Ok(response);
        }

        // Handle rate limiting and forbidden errors
        if response.status() == reqwest::StatusCode::FORBIDDEN
            || response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
        {
            let delay = super::releases::parse_rate_limit_delay(response.headers());
            super::releases::show_github_token_hint_once(target);
            sleep(delay).await;

            let retry_response = self.with_auth_headers(self.http.get(url)).send().await?;
            if retry_response.status().is_success() {
                return Ok(retry_response);
            }

            return Err(IiError::HttpError(
                retry_response.error_for_status().unwrap_err(),
            ));
        }

        // For 422 and other errors, return the actual error so caller can handle it
        Err(IiError::HttpError(response.error_for_status().unwrap_err()))
    }

    fn with_auth_headers(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if let Some(token) = super::releases::github_token() {
            req.header(AUTHORIZATION, format!("Bearer {}", token))
        } else {
            req
        }
    }
}

/// Validate and percent-encode a GitLab release tag/version for use in API URLs.
/// Restricts to a conservative charset so path segments cannot be rewritten.
fn encode_gitlab_release_version(version: &str) -> Result<String> {
    if version.is_empty() {
        return Err(IiError::ValidationError(
            "Version must not be empty".to_string(),
        ));
    }
    if !version
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(IiError::ValidationError(
            "Version contains disallowed characters".to_string(),
        ));
    }
    // Percent-encode for path safety even after charset validation
    Ok(url::form_urlencoded::byte_serialize(version.as_bytes()).collect())
}

#[derive(Debug, Clone)]
pub struct GitLabClient {
    http: reqwest::Client,
}

impl GitLabClient {
    pub fn new(http: reqwest::Client) -> Self {
        Self { http }
    }

    pub async fn fetch_latest(
        &self,
        target: &GitTarget,
        include_prerelease: bool,
    ) -> Result<GitRelease> {
        let releases = self.fetch_releases(target).await?;
        releases
            .into_iter()
            .find(|release| include_prerelease || !release.prerelease)
            .ok_or_else(|| {
                IiError::PackageOperationFailed("No matching GitLab release found".to_string())
            })
    }

    pub async fn fetch_release(&self, target: &GitTarget, version: &str) -> Result<GitRelease> {
        let version = version.trim();
        let encoded = encode_gitlab_release_version(version)?;

        let url = format!(
            "{}/projects/{}/releases/{}",
            target.api_base_url,
            super::releases::encode_gitlab_project(&target.project_path),
            encoded
        );
        let response = self.http.get(url).send().await?;
        let payload: GitLabReleaseResponse = response.error_for_status()?.json().await?;
        Ok(payload.into_release())
    }

    pub async fn fetch_releases(&self, target: &GitTarget) -> Result<Vec<GitRelease>> {
        let mut page = 1;
        let mut releases = Vec::new();
        let encoded_project = super::releases::encode_gitlab_project(&target.project_path);

        loop {
            let url = format!(
                "{}/projects/{}/releases?per_page={}&page={}",
                target.api_base_url, encoded_project, GITLAB_PER_PAGE, page
            );

            // Try to fetch the page, handling 422 as "no more pages"
            let response = match self.http.get(url).send().await {
                Ok(resp) => resp,
                Err(e) => {
                    // If we get an HTTP error with 422 status, treat it as end of pagination
                    if e.status() == Some(reqwest::StatusCode::UNPROCESSABLE_ENTITY) {
                        break;
                    }
                    return Err(IiError::HttpError(e));
                }
            };

            let payload: Vec<GitLabReleaseResponse> = match response.error_for_status() {
                Ok(resp) => resp.json().await?,
                Err(e) => {
                    // Check for 422 status
                    if e.status() == Some(reqwest::StatusCode::UNPROCESSABLE_ENTITY) {
                        break;
                    }
                    return Err(IiError::HttpError(e));
                }
            };

            if payload.is_empty() {
                break;
            }

            releases.extend(payload.into_iter().map(GitLabReleaseResponse::into_release));
            if releases.len() < page * GITLAB_PER_PAGE {
                break;
            }
            page += 1;
        }

        if releases.is_empty() {
            return Err(IiError::PackageOperationFailed(
                "No GitLab releases found".to_string(),
            ));
        }

        Ok(releases)
    }
}

#[derive(Debug, Deserialize)]
struct GitHubReleaseResponse {
    tag_name: String,
    name: Option<String>,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GitHubAssetResponse>,
}

impl GitHubReleaseResponse {
    fn into_release(self) -> GitRelease {
        GitRelease {
            version: self.tag_name,
            name: self.name,
            prerelease: self.prerelease,
            assets: self
                .assets
                .into_iter()
                .map(|asset| GitAsset {
                    digest: asset.digest,
                    ..GitAsset::from_name_and_url(
                        asset.name,
                        asset.browser_download_url,
                        asset.size,
                    )
                })
                .collect(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct GitHubAssetResponse {
    digest: Option<String>,
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Debug, Deserialize)]
struct GitLabReleaseResponse {
    tag_name: String,
    name: Option<String>,
    #[serde(default)]
    assets: GitLabAssets,
}

impl GitLabReleaseResponse {
    fn into_release(self) -> GitRelease {
        let mut assets: Vec<GitAsset> = self
            .assets
            .links
            .into_iter()
            .map(|link| GitAsset::from_name_and_url(link.name, link.url, 0))
            .collect();

        assets.extend(self.assets.sources.into_iter().map(|source| {
            let name = source
                .url
                .split('/')
                .next_back()
                .map(|value| value.to_string())
                .unwrap_or_else(|| format!("source.{}", source.format));
            GitAsset::from_name_and_url(name, source.url, 0)
        }));

        GitRelease {
            prerelease: super::releases::is_prerelease_tag(&self.tag_name),
            version: self.tag_name,
            name: self.name,
            assets,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
struct GitLabAssets {
    #[serde(default)]
    links: Vec<GitLabAssetLink>,
    #[serde(default)]
    sources: Vec<GitLabSourceAsset>,
}

#[derive(Debug, Deserialize)]
struct GitLabAssetLink {
    name: String,
    url: String,
}

#[derive(Debug, Deserialize)]
struct GitLabSourceAsset {
    format: String,
    url: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn pinned_github_release_uses_single_request() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let api_base_url = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let size = stream.read(&mut request).unwrap();
            assert!(String::from_utf8_lossy(&request[..size])
                .starts_with("GET /repos/owner/tool/releases/tags/v1.0.0 "));
            let body = r#"{"tag_name":"v1.0.0","assets":[{"name":"tool-linux-x86_64.tar.gz","browser_download_url":"https://example.com/tool.tar.gz"}]}"#;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        });
        let target = GitTarget {
            platform: GitPlatform::GitHub,
            original_url: "https://github.com/owner/tool".into(),
            host: "github.com".into(),
            owner: "owner".into(),
            repo: "tool".into(),
            project_path: "owner/tool".into(),
            api_base_url,
        };
        let client = GitHubClient::new(reqwest::Client::builder().no_proxy().build().unwrap());
        let release = client.fetch_release(&target, "v1.0.0").await.unwrap();
        assert_eq!(release.version, "v1.0.0");
        assert_eq!(release.assets[0].format, AssetFormat::TarGz);
        server.join().unwrap();
    }

    #[test]
    fn detect_format_and_metadata_from_filename() {
        let asset = GitAsset::from_name_and_url(
            "tool-v1.2.3-x86_64-linux-musl.tar.gz".to_string(),
            "https://example.com/tool-v1.2.3-x86_64-linux-musl.tar.gz".to_string(),
            42,
        );

        assert_eq!(asset.format, AssetFormat::TarGz);
        assert_eq!(asset.architecture, Some(Architecture::X86_64));
        assert_eq!(asset.libc, Some(Libc::Musl));
        assert_eq!(asset.operating_system, Some(OperatingSystem::Linux));
    }

    #[test]
    fn gitlab_version_rejects_path_traversal() {
        let result = encode_gitlab_release_version("../tags/foo?x");
        assert!(result.is_err());
    }

    #[test]
    fn gitlab_version_accepts_safe_tags() {
        let encoded = encode_gitlab_release_version("v1.2.3").unwrap();
        assert_eq!(encoded, "v1.2.3");
        let encoded = encode_gitlab_release_version("1.0.0-rc1").unwrap();
        assert_eq!(encoded, "1.0.0-rc1");
    }

    #[test]
    fn format_selector_prefers_requested_asset_name() {
        let selector = FormatSelector {
            preferred_formats: vec![AssetFormat::TarGz],
            preferred_asset_name: Some("my.deb".to_string()),
            architecture: Architecture::X86_64,
            libc: Some(Libc::Gnu),
            operating_system: OperatingSystem::Linux,
        };

        let assets = vec![
            GitAsset::from_name_and_url(
                "my.tar.gz".to_string(),
                "https://example.com/my.tar.gz".to_string(),
                0,
            ),
            GitAsset::from_name_and_url(
                "my.deb".to_string(),
                "https://example.com/my.deb".to_string(),
                0,
            ),
        ];

        let selected = selector.select_best_format(&assets).unwrap();
        assert_eq!(selected.name, "my.deb");
    }

    #[test]
    fn format_selector_supports_requested_asset_index() {
        let selector = FormatSelector {
            preferred_formats: vec![AssetFormat::TarGz],
            preferred_asset_name: Some("2".to_string()),
            architecture: Architecture::X86_64,
            libc: Some(Libc::Gnu),
            operating_system: OperatingSystem::Linux,
        };

        let assets = vec![
            GitAsset::from_name_and_url(
                "my.tar.gz".to_string(),
                "https://example.com/my.tar.gz".to_string(),
                0,
            ),
            GitAsset::from_name_and_url(
                "my.deb".to_string(),
                "https://example.com/my.deb".to_string(),
                0,
            ),
        ];

        let selected = selector.select_best_format(&assets).unwrap();
        assert_eq!(selected.name, "my.deb");
    }

    #[test]
    fn format_selector_rejects_out_of_range_asset_index() {
        let selector = FormatSelector {
            preferred_formats: vec![AssetFormat::TarGz],
            preferred_asset_name: Some("10".to_string()),
            architecture: Architecture::X86_64,
            libc: Some(Libc::Gnu),
            operating_system: OperatingSystem::Linux,
        };

        let assets = vec![GitAsset::from_name_and_url(
            "my.tar.gz".to_string(),
            "https://example.com/my.tar.gz".to_string(),
            0,
        )];

        let result = selector.select_best_format(&assets);
        assert!(result.is_err());
    }

    #[test]
    fn format_selector_prefers_matching_architecture() {
        let selector = FormatSelector {
            preferred_formats: vec![AssetFormat::TarGz],
            preferred_asset_name: None,
            architecture: Architecture::Aarch64,
            libc: Some(Libc::Gnu),
            operating_system: OperatingSystem::Linux,
        };

        let assets = vec![
            GitAsset::from_name_and_url(
                "tool-x86_64-linux-gnu.tar.gz".to_string(),
                "https://example.com/tool-x86_64-linux-gnu.tar.gz".to_string(),
                0,
            ),
            GitAsset::from_name_and_url(
                "tool-aarch64-linux-gnu.tar.gz".to_string(),
                "https://example.com/tool-aarch64-linux-gnu.tar.gz".to_string(),
                0,
            ),
        ];

        let selected = selector.select_best_format(&assets).unwrap();
        assert_eq!(selected.architecture, Some(Architecture::Aarch64));
    }
}
