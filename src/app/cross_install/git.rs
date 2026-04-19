use crate::backends::cross::manager::PackageInfo;
use crate::backends::native::detect::Distro;
use crate::core::errors::{IiError, Result};
use crate::core::history::VersionCompare;
use once_cell::sync::Lazy;
use reqwest::header::{HeaderMap, ACCEPT, AUTHORIZATION, RETRY_AFTER, USER_AGENT};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::time::sleep;
use url::Url;

const GIT_PREFIX: &str = "git:";
const GITHUB_PER_PAGE: usize = 100;
const GITLAB_PER_PAGE: usize = 100;
const MAX_RATE_LIMIT_DELAY_SECONDS: u64 = 30;

static GITHUB_TOKEN_HINT_SHOWN: Lazy<AtomicBool> = Lazy::new(|| AtomicBool::new(false));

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
    Rpm,
    Deb,
    AppImage,
    Unknown,
}

impl AssetFormat {
    pub fn from_cli(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "tar.gz" | "targz" | "tgz" => Ok(Self::TarGz),
            "tar.xz" | "tarxz" => Ok(Self::TarXz),
            "tar.bz2" | "tarbz2" => Ok(Self::TarBz2),
            "rpm" => Ok(Self::Rpm),
            "deb" => Ok(Self::Deb),
            "appimage" => Ok(Self::AppImage),
            other => Err(IiError::ValidationError(format!(
                "Unsupported git asset format '{}'. Supported values: tar.gz, tar.xz, tar.bz2, rpm, deb, appimage",
                other
            ))),
        }
    }

    pub fn to_repo_type(self) -> &'static str {
        match self {
            Self::TarGz | Self::TarXz | Self::TarBz2 => "tar",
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
    pub link_all_binaries: bool,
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
            format: detect_format(&name),
            architecture: extract_architecture(&name),
            libc: extract_libc(&name),
            operating_system: extract_operating_system(&name),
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
            default_format_preference()
        };

        let architecture = options
            .arch
            .as_deref()
            .map(Architecture::from_cli)
            .unwrap_or_else(detect_architecture);

        let libc = if let Some(value) = options.libc.as_deref() {
            Some(Libc::from_cli(value)?)
        } else if matches!(detect_operating_system(), OperatingSystem::Linux) {
            Some(detect_libc())
        } else {
            None
        };

        Ok(Self {
            preferred_formats,
            preferred_asset_name: options.asset.clone(),
            architecture,
            libc,
            operating_system: detect_operating_system(),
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
        let http = build_http_client()?;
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
        if compare_versions(current_version, &latest.version) == Ordering::Less {
            Ok(Some(latest))
        } else {
            Ok(None)
        }
    }

    pub fn compare_versions(current: &str, latest: &str) -> Ordering {
        compare_versions(current, latest)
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
            let response = self.send_with_rate_limit(target, &url).await?;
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

        if response.status() == reqwest::StatusCode::FORBIDDEN
            || response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
        {
            let delay = parse_rate_limit_delay(response.headers());
            show_github_token_hint_once(target);
            sleep(delay).await;

            let retry_response = self.with_auth_headers(self.http.get(url)).send().await?;
            if retry_response.status().is_success() {
                return Ok(retry_response);
            }

            return Err(IiError::HttpError(
                retry_response.error_for_status().unwrap_err(),
            ));
        }

        Err(IiError::HttpError(response.error_for_status().unwrap_err()))
    }

    fn with_auth_headers(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if let Some(token) = github_token() {
            req.header(AUTHORIZATION, format!("Bearer {}", token))
        } else {
            req
        }
    }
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
        if version.is_empty() {
            return Err(IiError::ValidationError(
                "Version must not be empty".to_string(),
            ));
        }

        let url = format!(
            "{}/projects/{}/releases/{}",
            target.api_base_url,
            encode_gitlab_project(&target.project_path),
            version
        );
        let response = self.http.get(url).send().await?;
        let payload: GitLabReleaseResponse = response.error_for_status()?.json().await?;
        Ok(payload.into_release())
    }

    pub async fn fetch_releases(&self, target: &GitTarget) -> Result<Vec<GitRelease>> {
        let mut page = 1;
        let mut releases = Vec::new();
        let encoded_project = encode_gitlab_project(&target.project_path);

        loop {
            let url = format!(
                "{}/projects/{}/releases?per_page={}&page={}",
                target.api_base_url, encoded_project, GITLAB_PER_PAGE, page
            );
            let response = self.http.get(url).send().await?;
            let payload: Vec<GitLabReleaseResponse> = response.error_for_status()?.json().await?;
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
                .map(|asset| {
                    GitAsset::from_name_and_url(asset.name, asset.browser_download_url, asset.size)
                })
                .collect(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct GitHubAssetResponse {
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
            prerelease: is_prerelease_tag(&self.tag_name),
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

pub fn parse_git_target(spec: &str) -> Result<GitTarget> {
    let raw_url = spec.strip_prefix(GIT_PREFIX).ok_or_else(|| {
        IiError::ValidationError(format!(
            "Git package must use '{}' prefix (example: git:https://github.com/owner/repo)",
            GIT_PREFIX
        ))
    })?;

    let parsed = Url::parse(raw_url)
        .map_err(|e| IiError::ValidationError(format!("Invalid git URL '{}': {}", raw_url, e)))?;

    if parsed.scheme() != "https" {
        return Err(IiError::ValidationError(
            "Git release URL must use HTTPS".to_string(),
        ));
    }

    let host = parsed
        .host_str()
        .ok_or_else(|| IiError::ValidationError("Git URL must include a host".to_string()))?
        .to_string();

    let platform = detect_platform(&host);

    let mut segments: Vec<String> = parsed
        .path_segments()
        .map(|values| {
            values
                .filter(|segment| !segment.is_empty())
                .map(std::string::ToString::to_string)
                .collect::<Vec<String>>()
        })
        .unwrap_or_default();

    if let Some(idx) = segments.iter().position(|segment| segment == "-") {
        segments.truncate(idx);
    }

    if segments.len() < 2 {
        return Err(IiError::ValidationError(format!(
            "Git URL '{}' must include an owner/group and repository",
            raw_url
        )));
    }

    if let Some(last) = segments.last_mut() {
        if last.ends_with(".git") {
            *last = last.trim_end_matches(".git").to_string();
        }
    }

    let project_segments: Vec<String> = match platform {
        GitPlatform::GitHub => segments.into_iter().take(2).collect(),
        GitPlatform::GitLab => segments,
    };
    let owner = project_segments[0].clone();
    let repo = project_segments
        .last()
        .cloned()
        .ok_or_else(|| IiError::ValidationError("Missing repository name".to_string()))?;
    let project_path = project_segments.join("/");

    let api_base_url = match platform {
        GitPlatform::GitHub => {
            if host.eq_ignore_ascii_case("github.com") {
                "https://api.github.com".to_string()
            } else {
                format!("{}://{}/api/v3", parsed.scheme(), host)
            }
        }
        GitPlatform::GitLab => format!("{}://{}/api/v4", parsed.scheme(), host),
    };

    Ok(GitTarget {
        platform,
        original_url: raw_url.to_string(),
        host,
        owner,
        repo,
        project_path,
        api_base_url,
    })
}

pub fn detect_format(filename: &str) -> AssetFormat {
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        AssetFormat::TarGz
    } else if lower.ends_with(".tar.xz") {
        AssetFormat::TarXz
    } else if lower.ends_with(".tar.bz2") {
        AssetFormat::TarBz2
    } else if lower.ends_with(".rpm") {
        AssetFormat::Rpm
    } else if lower.ends_with(".deb") {
        AssetFormat::Deb
    } else if lower.ends_with(".appimage") {
        AssetFormat::AppImage
    } else {
        AssetFormat::Unknown
    }
}

pub fn extract_architecture(filename: &str) -> Option<Architecture> {
    let lower = filename.to_ascii_lowercase();

    if lower.contains("x86_64") || lower.contains("amd64") {
        return Some(Architecture::X86_64);
    }
    if lower.contains("aarch64") || lower.contains("arm64") {
        return Some(Architecture::Aarch64);
    }
    if lower.contains("armv7l") || lower.contains("armv7") {
        return Some(Architecture::Armv7l);
    }
    if lower.contains("armhf") {
        return Some(Architecture::Armhf);
    }
    if lower.contains("i686") || lower.contains("i386") || lower.contains("x86") {
        return Some(Architecture::I686);
    }

    None
}

pub fn extract_libc(filename: &str) -> Option<Libc> {
    let lower = filename.to_ascii_lowercase();
    if lower.contains("musl") {
        Some(Libc::Musl)
    } else if lower.contains("gnu") || lower.contains("glibc") {
        Some(Libc::Gnu)
    } else {
        None
    }
}

pub fn extract_operating_system(filename: &str) -> Option<OperatingSystem> {
    let lower = filename.to_ascii_lowercase();
    if lower.contains("linux") {
        Some(OperatingSystem::Linux)
    } else if lower.contains("freebsd") {
        Some(OperatingSystem::FreeBsd)
    } else if lower.contains("darwin") || lower.contains("macos") {
        Some(OperatingSystem::MacOs)
    } else {
        None
    }
}

pub fn detect_architecture() -> Architecture {
    match std::env::consts::ARCH {
        "x86_64" => Architecture::X86_64,
        "aarch64" => Architecture::Aarch64,
        "arm" => Architecture::Armv7l,
        "x86" => Architecture::I686,
        other => Architecture::Unknown(other.to_string()),
    }
}

pub fn detect_libc() -> Libc {
    if cfg!(target_env = "musl") {
        Libc::Musl
    } else {
        Libc::Gnu
    }
}

pub fn detect_operating_system() -> OperatingSystem {
    match std::env::consts::OS {
        "linux" => OperatingSystem::Linux,
        "freebsd" => OperatingSystem::FreeBsd,
        "macos" => OperatingSystem::MacOs,
        other => OperatingSystem::Unknown(other.to_string()),
    }
}

fn detect_platform(host: &str) -> GitPlatform {
    if host.eq_ignore_ascii_case("github.com") || host.ends_with(".github.com") {
        GitPlatform::GitHub
    } else {
        GitPlatform::GitLab
    }
}

fn default_format_preference() -> Vec<AssetFormat> {
    match Distro::detect() {
        Ok(Distro::Debian | Distro::Ubuntu | Distro::LinuxMint | Distro::Pop) => vec![
            AssetFormat::Deb,
            AssetFormat::TarGz,
            AssetFormat::TarXz,
            AssetFormat::TarBz2,
            AssetFormat::Rpm,
            AssetFormat::AppImage,
        ],
        Ok(
            Distro::Fedora
            | Distro::RHEL
            | Distro::CentOS
            | Distro::Rocky
            | Distro::Alma
            | Distro::OpenSUSE
            | Distro::SUSE
            | Distro::SLED
            | Distro::SLES,
        ) => vec![
            AssetFormat::Rpm,
            AssetFormat::TarGz,
            AssetFormat::TarXz,
            AssetFormat::TarBz2,
            AssetFormat::Deb,
            AssetFormat::AppImage,
        ],
        _ => vec![
            AssetFormat::TarGz,
            AssetFormat::TarXz,
            AssetFormat::TarBz2,
            AssetFormat::Deb,
            AssetFormat::Rpm,
            AssetFormat::AppImage,
        ],
    }
}

fn encode_gitlab_project(project_path: &str) -> String {
    project_path.replace('/', "%2F")
}

fn github_token() -> Option<String> {
    std::env::var("II_GITHUB_TOKEN")
        .ok()
        .or_else(|| std::env::var("GITHUB_TOKEN").ok())
        .filter(|value| !value.is_empty())
}

fn show_github_token_hint_once(target: &GitTarget) {
    if target.platform != GitPlatform::GitHub {
        return;
    }

    if GITHUB_TOKEN_HINT_SHOWN
        .compare_exchange(false, true, AtomicOrdering::SeqCst, AtomicOrdering::SeqCst)
        .is_ok()
    {
        tracing::info!(
            "GitHub API rate limit reached. Set II_GITHUB_TOKEN or GITHUB_TOKEN for higher limits."
        );
    }
}

fn parse_rate_limit_delay(headers: &HeaderMap) -> Duration {
    if let Some(value) = headers
        .get(RETRY_AFTER)
        .and_then(|raw| raw.to_str().ok())
        .and_then(|raw| raw.parse::<u64>().ok())
    {
        return Duration::from_secs(value.min(MAX_RATE_LIMIT_DELAY_SECONDS));
    }

    if let (Some(remaining), Some(reset_epoch)) = (
        headers
            .get("x-ratelimit-remaining")
            .and_then(|raw| raw.to_str().ok()),
        headers
            .get("x-ratelimit-reset")
            .and_then(|raw| raw.to_str().ok())
            .and_then(|raw| raw.parse::<u64>().ok()),
    ) {
        if remaining == "0" {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|dur| dur.as_secs())
                .unwrap_or(reset_epoch);
            let wait_seconds = reset_epoch
                .saturating_sub(now)
                .clamp(1, MAX_RATE_LIMIT_DELAY_SECONDS);
            return Duration::from_secs(wait_seconds);
        }
    }

    Duration::from_secs(5)
}

fn build_http_client() -> Result<reqwest::Client> {
    let mut headers = HeaderMap::new();
    headers.insert(
        USER_AGENT,
        format!("ii/{}", env!("CARGO_PKG_VERSION"))
            .parse()
            .map_err(|e| IiError::Unknown(format!("Failed to build user-agent header: {}", e)))?,
    );
    headers.insert(
        ACCEPT,
        "application/json"
            .parse()
            .map_err(|e| IiError::Unknown(format!("Failed to build accept header: {}", e)))?,
    );

    reqwest::Client::builder()
        .default_headers(headers)
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(IiError::HttpError)
}

fn is_prerelease_tag(tag: &str) -> bool {
    let lower = tag.to_ascii_lowercase();
    lower.contains("alpha")
        || lower.contains("beta")
        || lower.contains("rc")
        || lower.contains("pre")
        || lower.contains("nightly")
}

fn compare_versions(current: &str, latest: &str) -> Ordering {
    match crate::core::history::compare_versions(current, latest) {
        VersionCompare::Greater => Ordering::Less,
        VersionCompare::Equal => Ordering::Equal,
        VersionCompare::Lesser => Ordering::Greater,
    }
}

pub fn remove_git_package(
    history: &mut crate::core::history::History,
    package_name: &str,
    slot: Option<&str>,
) -> Result<()> {
    let slot_name = slot.unwrap_or("default");

    let lookup = history.db.query_row(
        "SELECT id, install_dir, launcher_path, desktop_entry_path
         FROM installed_packages
         WHERE name = ? AND slot = ? AND source IN ('git-github', 'git-gitlab')
         LIMIT 1",
        rusqlite::params![package_name, slot_name],
        |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        },
    );

    let (row_id, install_dir, launcher_path, desktop_entry_path) = match lookup {
        Ok(data) => data,
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            return Err(IiError::PackageNotInstalled(format!(
                "{}@{}",
                package_name, slot_name
            )))
        }
        Err(e) => return Err(IiError::DatabaseError(e)),
    };

    if let Some(path) = launcher_path {
        let launcher = std::path::PathBuf::from(path);
        if launcher.exists() {
            std::fs::remove_file(&launcher).map_err(IiError::IoError)?;
        }
    }

    if let Some(path) = desktop_entry_path {
        let desktop = std::path::PathBuf::from(path);
        if desktop.exists() {
            std::fs::remove_file(&desktop).map_err(IiError::IoError)?;
        }
    }

    if let Some(path) = install_dir {
        let install = std::path::PathBuf::from(path);
        if install.exists() {
            std::fs::remove_dir_all(&install).map_err(IiError::IoError)?;
        }
    }

    history.record_remove_for_installed(package_name, Some(slot_name))?;
    history
        .db
        .execute(
            "DELETE FROM installed_packages WHERE id = ?",
            rusqlite::params![row_id],
        )
        .map_err(IiError::DatabaseError)?;
    Ok(())
}

/// Lazy-static regex for version stripping (compiled once)
static VERSION_STRIP_REGEX: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();

fn get_version_strip_regex() -> &'static regex::Regex {
    VERSION_STRIP_REGEX.get_or_init(|| {
        regex::Regex::new(r"-v?\d+\.\d+\.\d+[^-]*").expect("Invalid version strip regex")
    })
}

/// Update a git-installed package using saved asset selection.
///
/// This function:
/// 1. Reads the saved `asset_name` from `git_packages` table
/// 2. Fetches the latest release from the git platform API
/// 3. Finds the matching asset by name (or prompts if --reselect)
/// 4. Downloads and installs, updating the saved asset info
pub async fn update_git_package(
    config: &crate::config::Config,
    history: &mut crate::core::history::History,
    installed_pkg: &crate::core::history::PackageInfo,
    reselect: bool,
    _overwrite: bool,
) -> crate::core::errors::Result<()> {
    use crate::cli::output::Output;
    use crate::cli::prompts::PromptBehavior;
    use crate::infra::progress::Spinner;

    let out = Output::new();
    let spinner_opts = super::cross_spinner_options(config);

    // Read saved asset info from git_packages table
    let saved: Option<(String, String, String, Option<String>, Option<String>)> = history
        .db
        .query_row(
            "SELECT repository_url, version, source_type, asset_name, asset_format
             FROM git_packages
             WHERE name = ? AND slot = ?
             LIMIT 1",
            rusqlite::params![installed_pkg.name, installed_pkg.slot],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                ))
            },
        )
        .ok();

    let (repo_url, current_version, source_type, saved_asset_name, saved_asset_format) = match saved
    {
        Some(data) => data,
        None => {
            out.error(format!(
                "No git package metadata found for '{}'. Try reinstalling with: ii install git:{}",
                installed_pkg.name, installed_pkg.name
            ));
            return Ok(());
        }
    };

    let _platform = match source_type.as_str() {
        "git-github" => GitPlatform::GitHub,
        "git-gitlab" => GitPlatform::GitLab,
        _ => {
            out.error(format!("Unknown git source type: {}", source_type));
            return Ok(());
        }
    };

    let target = parse_git_target(&format!("git:{}", repo_url))?;
    let client = GitReleaseClient::new()?;

    let spinner = Spinner::start_with_options(
        format!("Fetching latest release for {}...", target.project_path),
        spinner_opts.clone(),
    );

    let release = client.fetch_latest(&target, false).await?;
    spinner.success(format!(
        "Found release '{}' (current: {})",
        release.version, current_version
    ));
    drop(spinner); // Explicitly drop spinner before continuing

    // Check if update is needed
    let comparison = crate::core::history::compare_versions(&current_version, &release.version);
    if comparison != crate::core::history::VersionCompare::Greater {
        out.print(format!(
            "Package '{}' is already up to date ({}).",
            installed_pkg.name, current_version
        ));
        return Ok(());
    }

    if release.assets.is_empty() {
        out.error(format!(
            "No downloadable assets found for release '{}'",
            release.version
        ));
        return Ok(());
    }

    // Select asset: use saved selection or prompt
    let selected_asset = if reselect || saved_asset_name.is_none() {
        // Re-select: use the full install flow's asset selection
        let selector = FormatSelector::from_options(&GitInstallOptions::default())?;
        let recommended = selector.select_best_format(&release.assets)?;

        if reselect {
            let git_output = crate::app::output::git::GitOutput::new();
            git_output.show_release_info(&release, &target.project_path);
        }

        super::choose_git_release_asset(
            &release.assets,
            &recommended.name,
            &GitInstallOptions::default(),
            if reselect {
                PromptBehavior::default()
            } else {
                PromptBehavior::new(true, false)
            },
        )?
        .clone()
    } else {
        // Use saved asset name to find matching asset in new release
        let saved_name = saved_asset_name.as_deref().unwrap();

        // Try exact match first
        if let Some(asset) = release.assets.iter().find(|a| a.name == saved_name) {
            let spinner = Spinner::start_with_options(
                format!("Using saved asset: {}", saved_name),
                spinner_opts.clone(),
            );
            spinner.success(format!("Matched asset: {}", saved_name));
            drop(spinner);
            asset.clone()
        } else {
            // Try fuzzy match: strip version numbers from both names
            // Use the pre-compiled regex for better performance
            let strip_version = |name: &str| -> String {
                let re = get_version_strip_regex();
                re.replace(name, "").to_string()
            };
            let saved_base = strip_version(saved_name);

            if let Some(asset) = release
                .assets
                .iter()
                .find(|a| strip_version(&a.name) == saved_base)
            {
                let spinner = Spinner::start_with_options(
                    format!("Matched asset by pattern: {} -> {}", saved_name, asset.name),
                    spinner_opts.clone(),
                );
                spinner.success(format!("Updated asset: {}", asset.name));
                drop(spinner);
                out.print(format!(
                    "Note: Fuzzy matched asset. Previous: '{}', New: '{}'",
                    saved_name, asset.name
                ));
                asset.clone()
            } else {
                // Fallback: same format, same arch
                let fallback = release.assets.iter().find(|a| {
                    saved_asset_format
                        .as_deref()
                        .map(|f| format!("{:?}", a.format) == f)
                        .unwrap_or(false)
                });
                match fallback {
                    Some(asset) => {
                        out.print(format!(
                            "Saved asset '{}' not found in new release. Using '{}' as fallback.",
                            saved_name, asset.name
                        ));
                        asset.clone()
                    }
                    None => {
                        out.error(format!(
                            "Saved asset '{}' not found in release '{}' and no fallback available. Use --reselect to choose a new asset.",
                            saved_name, release.version
                        ));
                        return Ok(());
                    }
                }
            }
        }
    };

    if matches!(selected_asset.format, AssetFormat::Unknown) {
        out.error(format!(
            "Unable to detect installable format for asset '{}'. Use --reselect to choose manually.",
            selected_asset.name
        ));
        return Ok(());
    }

    out.print(format!(
        "Updating {} from {} to {} ({})",
        installed_pkg.name, current_version, release.version, selected_asset.name
    ));

    // Build the package info from the release + selected asset
    let mut pkg_info = release.to_package_info(&target, &selected_asset);
    if installed_pkg.slot != "default" {
        pkg_info.name = format!("{}-{}", pkg_info.name, installed_pkg.slot);
    }

    // Remove old installation
    if let Some(ref install_dir) = installed_pkg.install_dir {
        let install_path = std::path::PathBuf::from(install_dir);
        if install_path.exists() {
            std::fs::remove_dir_all(&install_path)
                .map_err(crate::core::errors::IiError::IoError)?;
        }
    }
    if let Some(ref launcher) = installed_pkg.launcher_path {
        let launcher = std::path::PathBuf::from(launcher);
        if launcher.exists() {
            std::fs::remove_file(&launcher).map_err(crate::core::errors::IiError::IoError)?;
        }
    }
    if let Some(ref desktop) = installed_pkg.desktop_entry_path {
        let desktop = std::path::PathBuf::from(desktop);
        if desktop.exists() {
            std::fs::remove_file(&desktop).map_err(crate::core::errors::IiError::IoError)?;
        }
    }

    // Install the new version
    let repo_config = super::synthetic_git_repo_config(config, &target, selected_asset.format);

    // For updates, preserve the desktop creation preference from the original install
    // Default to None (ask interactively) if not saved
    let create_desktop = if installed_pkg.desktop_entry_path.is_some() {
        Some(true) // Had a desktop file, preserve it
    } else {
        None // No desktop file, ask interactively
    };

    let final_info = super::install_cross_package_direct_internal_with_desktop(
        config,
        &repo_config,
        &pkg_info,
        match selected_asset.format {
            AssetFormat::Deb => "deb",
            AssetFormat::Rpm => "rpm",
            _ => "tar",
        },
        installed_pkg.slot != "default",
        create_desktop,
        None, // No component selection for updates
        false, // No link-all for updates
    )
    .await?;

    // Update database records
    history.update_package_version(&installed_pkg.name, &final_info.version)?;

    let source_tag = &source_type;
    let asset_format_str = format!("{:?}", selected_asset.format);
    let install_path_str = final_info.install_dir.as_deref().unwrap_or("");
    let binary_path_str = final_info.launcher_path.as_deref().unwrap_or("");
    let desktop_entry_path = final_info.desktop_entry_path.as_deref();

    history.upsert_git_package_metadata(
        &target.repo,
        source_tag,
        &target.original_url,
        &final_info.version,
        None,
        install_path_str,
        binary_path_str,
        desktop_entry_path,
        None,
        false,
        Some(&selected_asset.name),
        Some(&asset_format_str),
        &installed_pkg.slot,
    )?;

    out.section_header(&format!(
        "Successfully updated '{}' from {} to {}.",
        installed_pkg.name, current_version, final_info.version
    ));
    out.success(format!("Asset: {}", selected_asset.name));

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_git_target_supports_github_urls() {
        let target = parse_git_target("git:https://github.com/sharkdp/bat").unwrap();

        assert_eq!(target.platform, GitPlatform::GitHub);
        assert_eq!(target.owner, "sharkdp");
        assert_eq!(target.repo, "bat");
        assert_eq!(target.project_path, "sharkdp/bat");
    }

    #[test]
    fn parse_git_target_supports_gitlab_subgroups() {
        let target =
            parse_git_target("git:https://gitlab.example.com/group/subgroup/toolkit.git").unwrap();

        assert_eq!(target.platform, GitPlatform::GitLab);
        assert_eq!(target.owner, "group");
        assert_eq!(target.repo, "toolkit");
        assert_eq!(target.project_path, "group/subgroup/toolkit");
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

    #[test]
    fn compare_versions_works_for_semver_like_tags() {
        assert_eq!(compare_versions("1.0.0", "1.2.0"), Ordering::Less);
        assert_eq!(compare_versions("2.0.0", "2.0.0"), Ordering::Equal);
        assert_eq!(compare_versions("2.1.0", "2.0.0"), Ordering::Greater);
    }

    #[test]
    fn remove_git_package_cleans_files_and_db_metadata() {
        let temp = tempfile::tempdir().unwrap();
        let db_path = temp.path().join("history.db");
        let mut history = crate::core::history::History::new(&db_path).unwrap();
        history.init().unwrap();

        history
            .db
            .execute(
                "CREATE TABLE IF NOT EXISTS installed_packages (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL,
                    version TEXT NOT NULL,
                    repo_name TEXT,
                    install_mode TEXT NOT NULL,
                    install_date TEXT NOT NULL,
                    last_checked TEXT,
                    latest_available TEXT,
                    install_dir TEXT,
                    launcher_path TEXT,
                    desktop_entry_path TEXT,
                    source TEXT NOT NULL DEFAULT 'native',
                    slot TEXT NOT NULL DEFAULT 'default'
                )",
                [],
            )
            .unwrap();

        let install_dir = temp.path().join("app");
        std::fs::create_dir_all(&install_dir).unwrap();
        let launcher = temp.path().join("bat");
        let desktop = temp.path().join("bat.desktop");
        std::fs::write(&launcher, "binary").unwrap();
        std::fs::write(&desktop, "[Desktop Entry]").unwrap();

        history
            .db
            .execute(
                "INSERT INTO installed_packages (
                    name, version, repo_name, install_mode, install_date, install_dir,
                    launcher_path, desktop_entry_path, source, slot
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                rusqlite::params![
                    "bat",
                    "1.0.0",
                    "git-github-sharkdp-bat",
                    "user",
                    "2026-01-01T00:00:00Z",
                    install_dir.to_string_lossy(),
                    launcher.to_string_lossy(),
                    desktop.to_string_lossy(),
                    "git-github",
                    "default",
                ],
            )
            .unwrap();

        remove_git_package(&mut history, "bat", None).unwrap();

        assert!(!launcher.exists());
        assert!(!desktop.exists());
        assert!(!install_dir.exists());

        let count: i64 = history
            .db
            .query_row("SELECT COUNT(*) FROM installed_packages", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, 0);
    }
}
