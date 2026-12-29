use super::adapter::{Artifact, LanguageAdapter, ResolveFuture};
use super::{integrity, LanguageSpec, LanguageTarget, OfficialProvider};
use crate::core::errors::{IiError, Result};
use serde::Deserialize;
use std::time::Duration;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const READ_TIMEOUT: Duration = Duration::from_secs(60);

pub struct Go;
pub struct Node;

#[derive(Deserialize)]
struct GoRelease {
    version: String,
    stable: bool,
    files: Vec<GoFile>,
}
#[derive(Deserialize)]
struct GoFile {
    filename: String,
    os: String,
    arch: String,
    sha256: String,
    kind: String,
}
#[derive(Deserialize)]
struct NodeRelease {
    version: String,
    files: Vec<String>,
}

pub(super) async fn get(url: &str, spec: &LanguageSpec) -> Result<String> {
    integrity::official_url(url, spec)?;
    // Metadata and artifacts must not follow redirects to arbitrary hosts.
    let hosts = spec.hosts.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let policy = reqwest::redirect::Policy::custom(move |attempt| {
        let url = attempt.url();
        if attempt.previous().len() < 5
            && url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none()
            && url
                .host_str()
                .is_some_and(|h| hosts.iter().any(|allowed| allowed == h))
        {
            attempt.follow()
        } else {
            attempt.stop()
        }
    });
    let client = reqwest::Client::builder()
        .user_agent("ii-language/1")
        .redirect(policy)
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| IiError::LanguageOperationFailed(e.to_string()))?;
    let response = client
        .get(url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| {
            IiError::LanguageOperationFailed(format!(
                "failed to fetch language metadata from {url}: {e}"
            ))
        })?;
    if !response.status().is_success() {
        return Err(IiError::LanguageOperationFailed(format!(
            "HTTP {} for {url}",
            response.status()
        )));
    }
    let mut response = response;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| {
        IiError::LanguageOperationFailed(format!(
            "failed to read language metadata from {url}: {e}"
        ))
    })? {
        if bytes.len() + chunk.len() > 32 * 1024 * 1024 {
            return Err(IiError::VerificationFailed(
                "language metadata exceeds size limit".into(),
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    String::from_utf8(bytes).map_err(|e| IiError::VerificationFailed(e.to_string()))
}

fn arch(go: bool) -> Result<&'static str> {
    if std::env::consts::OS != "linux" {
        return Err(IiError::UnsupportedOperation(
            "language archives require Linux".into(),
        ));
    }
    match (std::env::consts::ARCH, go) {
        ("x86_64", true) => Ok("amd64"),
        ("aarch64", true) => Ok("arm64"),
        ("x86_64", false) => Ok("x64"),
        ("aarch64", false) => Ok("arm64"),
        (arch, _) => Err(IiError::UnsupportedOperation(format!(
            "unsupported architecture {arch}"
        ))),
    }
}

pub(super) fn matches_version(version: &str, requested: Option<&str>) -> bool {
    requested.is_none_or(|v| {
        v == "latest" || v == version || version.strip_prefix(v).is_some_and(|s| s.starts_with('.'))
    })
}

impl LanguageAdapter for Go {
    fn identity(&self) -> &'static str {
        "go"
    }
    fn executable(&self) -> &'static str {
        "go"
    }
    fn resolve_version<'a>(
        &'a self,
        target: &'a LanguageTarget,
        spec: &'a LanguageSpec,
    ) -> ResolveFuture<'a> {
        Box::pin(async move {
            let arch = arch(true)?;
            let raw = get("https://go.dev/dl/?mode=json&include=all", spec).await?;
            let releases: Vec<GoRelease> = serde_json::from_str(&raw)?;
            for release in releases {
                let version = release
                    .version
                    .strip_prefix("go")
                    .unwrap_or(&release.version);
                if (target.version.is_none() && !release.stable)
                    || !matches_version(version, target.version.as_deref())
                {
                    continue;
                }
                if let Some(file) = release
                    .files
                    .iter()
                    .find(|f| f.os == "linux" && f.arch == arch && f.kind == "archive")
                {
                    integrity::validate_sha256(&file.sha256)?;
                    let url = format!("https://go.dev/dl/{}", file.filename);
                    integrity::official_url(&url, spec)?;
                    return Ok(Artifact {
                        version: version.to_string(),
                        url,
                        sha256: file.sha256.clone(),
                        sha512: None,
                        archive_name: file.filename.clone(),
                    });
                }
            }
            Err(IiError::LanguageOperationFailed(format!(
                "no matching Go release for {} on linux/{arch}",
                target.version.as_deref().unwrap_or("latest stable")
            )))
        })
    }
}

impl LanguageAdapter for Node {
    fn identity(&self) -> &'static str {
        "node"
    }
    fn executable(&self) -> &'static str {
        "node"
    }
    fn resolve_version<'a>(
        &'a self,
        target: &'a LanguageTarget,
        spec: &'a LanguageSpec,
    ) -> ResolveFuture<'a> {
        Box::pin(async move {
            let arch = arch(false)?;
            let raw = get("https://nodejs.org/dist/index.json", spec).await?;
            let releases: Vec<NodeRelease> = serde_json::from_str(&raw)?;
            for release in releases {
                let version = release
                    .version
                    .strip_prefix('v')
                    .unwrap_or(&release.version);
                if (target.version.is_none() && version.contains('-'))
                    || !matches_version(version, target.version.as_deref())
                    || !release.files.iter().any(|f| f == &format!("linux-{arch}"))
                {
                    continue;
                }
                let filename = format!("node-v{version}-linux-{arch}.tar.xz");
                let base = format!("https://nodejs.org/dist/v{version}");
                let sums = get(&format!("{base}/SHASUMS256.txt"), spec).await?;
                let sha256 = sums
                    .lines()
                    .find_map(|line| {
                        let mut parts = line.split_whitespace();
                        let hash = parts.next()?;
                        (parts.next()? == filename).then(|| hash.to_string())
                    })
                    .ok_or_else(|| IiError::VerificationFailed("missing Node.js SHA256".into()))?;
                integrity::validate_sha256(&sha256)?;
                return Ok(Artifact {
                    version: version.to_string(),
                    url: format!("{base}/{filename}"),
                    sha256,
                    sha512: None,
                    archive_name: filename,
                });
            }
            Err(IiError::LanguageOperationFailed(
                "no matching Node.js release".into(),
            ))
        })
    }
}

pub fn resolve(target: &LanguageTarget) -> Result<Box<dyn LanguageAdapter>> {
    match target.provider {
        OfficialProvider::Go => Ok(Box::new(Go)),
        OfficialProvider::Node => Ok(Box::new(Node)),
        OfficialProvider::Rustup => Ok(Box::new(Rustup)),
        OfficialProvider::Dotnet => Ok(Box::new(Dotnet)),
        OfficialProvider::Cpython
        | OfficialProvider::Php
        | OfficialProvider::Perl
        | OfficialProvider::Ruby => Ok(Box::new(super::source_build::SourceRelease {
            provider: target.provider,
        })),
        OfficialProvider::Oracle
        | OfficialProvider::Corretto
        | OfficialProvider::Zulu
        | OfficialProvider::Microsoft => Ok(Box::new(JavaVendor {
            provider: target.provider,
        })),
        OfficialProvider::Kotlin | OfficialProvider::Scala | OfficialProvider::Temurin => {
            Ok(Box::new(VendorArchive {
                provider: target.provider,
            }))
        }
        _ => Err(IiError::UnsupportedOperation(format!(
            "provider {} has no installed adapter",
            super::catalog::provider_name(target.provider)
        ))),
    }
}

/// Download only from the provider's approved hosts, including redirects.
pub async fn download(
    artifact: &Artifact,
    spec: &LanguageSpec,
    dest: &std::path::Path,
) -> Result<()> {
    if let Some(hash) = &artifact.sha512 {
        if hash.len() != 128 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(IiError::VerificationFailed("invalid SHA512 digest".into()));
        }
    } else {
        integrity::validate_sha256(&artifact.sha256)?;
    }
    integrity::official_url(&artifact.url, spec)?;
    let hosts = spec.hosts.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let policy = reqwest::redirect::Policy::custom(move |attempt| {
        let u = attempt.url();
        if attempt.previous().len() < 5
            && u.scheme() == "https"
            && u.username().is_empty()
            && u.password().is_none()
            && u.port().is_none()
            && u.host_str()
                .is_some_and(|h| hosts.iter().any(|allowed| allowed == h))
        {
            attempt.follow()
        } else {
            attempt.stop()
        }
    });
    let client = reqwest::Client::builder()
        .user_agent("ii-language/1")
        .redirect(policy)
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .build()
        .map_err(|e| IiError::LanguageOperationFailed(e.to_string()))?;
    let response = client
        .get(&artifact.url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| {
            IiError::LanguageOperationFailed(format!(
                "failed to download {}: {e}",
                artifact.archive_name
            ))
        })?;
    if !response.status().is_success() {
        return Err(IiError::LanguageOperationFailed(format!(
            "HTTP {}",
            response.status()
        )));
    }
    write_response(response, dest, &artifact.archive_name).await?;
    crate::cli::output::info(format!("Verifying {} checksum...", artifact.archive_name));
    if let Some(expected) = &artifact.sha512 {
        use sha2::{Digest, Sha512};
        use std::io::Read;
        let mut f = std::fs::File::open(dest)?;
        let mut hash = Sha512::new();
        let mut buf = [0u8; 65536];
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
        }
        if !format!("{:x}", hash.finalize()).eq_ignore_ascii_case(expected) {
            return Err(IiError::VerificationFailed("SHA512 mismatch".into()));
        }
        Ok(())
    } else {
        super::super::tar::verifier::TarVerifier::new()
            .verify(dest, &artifact.sha256)
            .map_err(|e| IiError::VerificationFailed(e.to_string()))
    }
}

async fn write_response(
    mut response: reqwest::Response,
    dest: &std::path::Path,
    archive_name: &str,
) -> Result<()> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dest)?;
    let progress = crate::infra::progress::BarConfig::language_bytes(response.content_length())
        .start("Downloading");
    let mut size = 0u64;
    while let Some(chunk) = response.chunk().await.map_err(|e| {
        IiError::LanguageOperationFailed(format!("failed to read download {}: {e}", archive_name))
    })? {
        size += chunk.len() as u64;
        if size > 2 * 1024 * 1024 * 1024 {
            return Err(IiError::VerificationFailed(
                "archive exceeds size limit".into(),
            ));
        }
        file.write_all(&chunk)?;
        progress.inc(chunk.len() as u64);
    }
    file.flush()?;
    Ok(())
}

pub struct Rustup;

#[derive(Deserialize)]
struct RustManifest {
    date: String,
    pkg: RustPackages,
}
#[derive(Deserialize)]
struct RustPackages {
    rust: RustPackage,
}
#[derive(Deserialize)]
struct RustPackage {
    version: String,
}

impl LanguageAdapter for Rustup {
    fn identity(&self) -> &'static str {
        "rustup"
    }
    fn executable(&self) -> &'static str {
        "rustc"
    }
    fn resolve_version<'a>(
        &'a self,
        target: &'a LanguageTarget,
        spec: &'a LanguageSpec,
    ) -> ResolveFuture<'a> {
        Box::pin(async move {
            let triple = match (std::env::consts::OS, std::env::consts::ARCH) {
                ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
                ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
                _ => {
                    return Err(IiError::UnsupportedOperation(
                        "unsupported rustup host".into(),
                    ))
                }
            };
            let requested = target.version.as_deref().unwrap_or("stable");
            let version = if matches!(requested, "stable" | "beta" | "nightly") {
                let raw = get(
                    &format!("https://static.rust-lang.org/dist/channel-rust-{requested}.toml"),
                    spec,
                )
                .await?;
                let manifest: RustManifest =
                    toml::from_str(&raw).map_err(|e| IiError::VerificationFailed(e.to_string()))?;
                if requested == "stable" {
                    manifest
                        .pkg
                        .rust
                        .version
                        .split_whitespace()
                        .next()
                        .unwrap_or_default()
                        .to_string()
                } else {
                    format!("{requested}-{}", manifest.date)
                }
            } else {
                requested.to_string()
            };
            super::target::validate_version(&version).map_err(IiError::InvalidOperation)?;
            let url = format!("https://static.rust-lang.org/rustup/dist/{triple}/rustup-init");
            let checksum = get(&format!("{url}.sha256"), spec).await?;
            let sha256 = checksum
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_string();
            integrity::validate_sha256(&sha256)?;
            Ok(Artifact {
                version,
                url,
                sha256,
                sha512: None,
                archive_name: "rustup-init".into(),
            })
        })
    }
}

/// Install into an isolated rustup and Cargo home without modifying shell profiles.
pub async fn install_rustup(
    staged: &std::path::Path,
    init: &std::path::Path,
    version: &str,
) -> Result<()> {
    use crate::traits::{CommandExecutor, RealCommandExecutor};
    use std::os::unix::fs::{symlink, PermissionsExt};
    std::fs::create_dir(staged)?;
    std::fs::set_permissions(init, std::fs::Permissions::from_mode(0o700))?;
    let rustup = staged.join("rustup");
    let cargo = staged.join("cargo");
    let rustup_env = format!("RUSTUP_HOME={}", rustup.display());
    let cargo_env = format!("CARGO_HOME={}", cargo.display());
    let init = init
        .to_str()
        .ok_or_else(|| IiError::InvalidPath(init.to_path_buf()))?;
    let executor = RealCommandExecutor;
    executor
        .execute(
            "env",
            &[
                &rustup_env,
                &cargo_env,
                init,
                "-y",
                "--no-modify-path",
                "--default-toolchain",
                "none",
                "--profile",
                "minimal",
            ],
        )
        .await?;
    let binary = cargo.join("bin/rustup");
    let binary = binary
        .to_str()
        .ok_or_else(|| IiError::InvalidPath(binary.clone()))?;
    executor
        .execute(
            "env",
            &[
                &rustup_env,
                &cargo_env,
                binary,
                "toolchain",
                "install",
                version,
                "--profile",
                "default",
                "--no-self-update",
            ],
        )
        .await?;
    executor
        .execute(
            "env",
            &[&rustup_env, &cargo_env, binary, "default", version],
        )
        .await?;
    std::fs::create_dir(staged.join("bin"))?;
    for entry in std::fs::read_dir(cargo.join("bin"))? {
        let entry = entry?;
        symlink(
            std::path::Path::new("../cargo/bin").join(entry.file_name()),
            staged.join("bin").join(entry.file_name()),
        )?;
    }
    Ok(())
}

#[derive(Deserialize)]
struct GitRelease {
    tag_name: String,
    assets: Vec<GitAsset>,
}
#[derive(Deserialize)]
struct GitAsset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

pub struct VendorArchive {
    provider: OfficialProvider,
}

fn github_contract(
    provider: OfficialProvider,
    requested: Option<&str>,
) -> Result<(String, String, String)> {
    let (repo, tag, pattern) = match provider {
        OfficialProvider::Kotlin => (
            "JetBrains/kotlin".to_string(),
            requested.map(|v| format!("v{v}")),
            "kotlin-compiler-".to_string(),
        ),
        OfficialProvider::Scala => {
            if requested.is_some_and(|v| v.starts_with("2.")) {
                (
                    "scala/scala".into(),
                    requested.map(|v| format!("v{v}")),
                    "scala-".into(),
                )
            } else {
                (
                    "scala/scala3".into(),
                    requested.map(str::to_string),
                    "scala3-".into(),
                )
            }
        }
        OfficialProvider::Temurin => {
            let major = requested.and_then(|v| v.split('.').next()).unwrap_or("21");
            if !major.bytes().all(|c| c.is_ascii_digit()) || major.len() > 3 {
                return Err(IiError::InvalidOperation(
                    "invalid Java major version".into(),
                ));
            }
            let tag = requested
                .filter(|v| v.contains('.'))
                .map(|v| format!("jdk-{v}"));
            (
                format!("adoptium/temurin{major}-binaries"),
                tag,
                "OpenJDK".into(),
            )
        }
        _ => {
            return Err(IiError::UnsupportedOperation(
                "unsupported GitHub provider".into(),
            ))
        }
    };
    let endpoint = match tag {
        Some(tag) => format!("https://api.github.com/repos/{repo}/releases/tags/{tag}"),
        None => format!("https://api.github.com/repos/{repo}/releases/latest"),
    };
    Ok((endpoint, repo, pattern))
}

impl LanguageAdapter for VendorArchive {
    fn identity(&self) -> &'static str {
        super::catalog::provider_name(self.provider)
    }
    fn executable(&self) -> &'static str {
        match self.provider {
            OfficialProvider::Kotlin => "kotlinc",
            OfficialProvider::Scala => "scala",
            _ => "java",
        }
    }
    fn resolve_version<'a>(
        &'a self,
        target: &'a LanguageTarget,
        spec: &'a LanguageSpec,
    ) -> ResolveFuture<'a> {
        Box::pin(async move {
            let (endpoint, repo, pattern) =
                github_contract(self.provider, target.version.as_deref())?;
            let release: GitRelease = serde_json::from_str(&get(&endpoint, spec).await?)?;
            let version = release
                .tag_name
                .trim_start_matches("jdk-")
                .trim_start_matches('v')
                .to_string();
            super::target::validate_version(&version).map_err(IiError::InvalidOperation)?;
            let arch = match std::env::consts::ARCH {
                "x86_64" => "x64",
                "aarch64" => "aarch64",
                _ => {
                    return Err(IiError::UnsupportedOperation(
                        "unsupported architecture".into(),
                    ))
                }
            };
            let filename = match self.provider {
                OfficialProvider::Kotlin => format!("kotlin-compiler-{version}.zip"),
                OfficialProvider::Scala if repo == "scala/scala" => format!("scala-{version}.tgz"),
                OfficialProvider::Scala => {
                    let arch = if arch == "x64" { "x86_64" } else { "aarch64" };
                    format!("scala3-{version}-{arch}-pc-linux.tar.gz")
                }
                OfficialProvider::Temurin => {
                    let arch = if arch == "x64" { "x64" } else { "aarch64" };
                    let ver = version.replace('+', "_");
                    let major = version.split('.').next().unwrap_or_default();
                    format!("OpenJDK{major}U-jdk_{arch}_linux_hotspot_{ver}.tar.gz")
                }
                _ => unreachable!(),
            };
            let asset = release
                .assets
                .iter()
                .find(|a| a.name == filename && a.name.starts_with(&pattern))
                .ok_or_else(|| {
                    IiError::LanguageOperationFailed(format!("release does not contain {filename}"))
                })?;
            let expected_prefix = format!("https://github.com/{repo}/releases/download/");
            if !asset.browser_download_url.starts_with(&expected_prefix) {
                return Err(IiError::VerificationFailed(
                    "unexpected release asset URL".into(),
                ));
            }
            let sha256 = match asset
                .digest
                .as_deref()
                .and_then(|d| d.strip_prefix("sha256:"))
            {
                Some(hash) => hash.to_string(),
                None => {
                    let checksum = release
                        .assets
                        .iter()
                        .find(|a| {
                            a.name == format!("{filename}.sha256")
                                || a.name == format!("{filename}.sha256.txt")
                        })
                        .ok_or_else(|| {
                            IiError::VerificationFailed("release has no SHA256".into())
                        })?;
                    if !checksum.browser_download_url.starts_with(&expected_prefix) {
                        return Err(IiError::VerificationFailed(
                            "unexpected checksum URL".into(),
                        ));
                    }
                    get(&checksum.browser_download_url, spec)
                        .await?
                        .split_whitespace()
                        .next()
                        .unwrap_or_default()
                        .into()
                }
            };
            integrity::validate_sha256(&sha256)?;
            Ok(Artifact {
                version,
                url: asset.browser_download_url.clone(),
                sha256,
                sha512: None,
                archive_name: filename,
            })
        })
    }
}

pub struct Dotnet;
#[derive(Deserialize)]
struct DotnetIndex {
    #[serde(rename = "releases-index")]
    channels: Vec<DotnetChannel>,
}
#[derive(Deserialize)]
struct DotnetChannel {
    #[serde(rename = "channel-version")]
    channel: String,
    #[serde(rename = "latest-sdk")]
    latest_sdk: Option<String>,
    #[serde(rename = "releases.json")]
    releases: String,
}
#[derive(Deserialize)]
struct DotnetReleases {
    releases: Vec<DotnetRelease>,
}
#[derive(Deserialize)]
struct DotnetRelease {
    sdk: Option<DotnetSdk>,
    #[serde(default)]
    sdks: Vec<DotnetSdk>,
}
#[derive(Deserialize)]
struct DotnetSdk {
    version: String,
    files: Vec<DotnetFile>,
}
#[derive(Deserialize)]
struct DotnetFile {
    rid: String,
    url: String,
    hash: String,
}

impl LanguageAdapter for Dotnet {
    fn identity(&self) -> &'static str {
        "dotnet"
    }
    fn executable(&self) -> &'static str {
        "dotnet"
    }
    fn resolve_version<'a>(
        &'a self,
        target: &'a LanguageTarget,
        spec: &'a LanguageSpec,
    ) -> ResolveFuture<'a> {
        Box::pin(async move {
            let rid = match (std::env::consts::OS, std::env::consts::ARCH) {
                ("linux", "x86_64") => "linux-x64",
                ("linux", "aarch64") => "linux-arm64",
                _ => {
                    return Err(IiError::UnsupportedOperation(
                        "unsupported .NET host".into(),
                    ))
                }
            };
            let index: DotnetIndex = serde_json::from_str(&get("https://dotnetcli.blob.core.windows.net/dotnet/release-metadata/releases-index.json", spec).await?)?;
            let requested = target.version.as_deref();
            let channel = index
                .channels
                .iter()
                .find(|c| {
                    c.latest_sdk.as_deref().is_some_and(|s| !s.contains('-'))
                        && requested.is_none_or(|v| {
                            v == "latest"
                                || v == c.channel
                                || v.starts_with(&format!("{}.", c.channel))
                                || c.channel.starts_with(&format!("{v}."))
                        })
                })
                .ok_or_else(|| {
                    IiError::LanguageOperationFailed("no matching .NET SDK channel".into())
                })?;
            let releases: DotnetReleases =
                serde_json::from_str(&get(&channel.releases, spec).await?)?;
            for release in releases.releases {
                for sdk in release.sdks.into_iter().chain(release.sdk) {
                    if !matches_version(&sdk.version, requested)
                        || (requested.is_none() && sdk.version.contains('-'))
                    {
                        continue;
                    }
                    if let Some(file) = sdk
                        .files
                        .iter()
                        .find(|f| f.rid == rid && f.url.ends_with(".tar.gz"))
                    {
                        integrity::official_url(&file.url, spec)?;
                        if file.hash.len() != 128
                            || !file.hash.bytes().all(|c| c.is_ascii_hexdigit())
                        {
                            return Err(IiError::VerificationFailed("invalid .NET SHA512".into()));
                        }
                        let filename = file.url.rsplit('/').next().unwrap_or_default().to_string();
                        return Ok(Artifact {
                            version: sdk.version,
                            url: file.url.clone(),
                            sha256: String::new(),
                            sha512: Some(file.hash.clone()),
                            archive_name: filename,
                        });
                    }
                }
            }
            Err(IiError::LanguageOperationFailed(
                "no matching .NET SDK".into(),
            ))
        })
    }
}

#[derive(Deserialize)]
struct AzulSummary {
    package_uuid: String,
    name: String,
    download_url: String,
    java_version: Vec<u32>,
}
#[derive(Deserialize)]
struct AzulDetail {
    sha256_hash: String,
}

pub struct JavaVendor {
    provider: OfficialProvider,
}

fn java_major(target: &LanguageTarget) -> Result<&str> {
    let major = target
        .version
        .as_deref()
        .and_then(|v| v.split('.').next())
        .unwrap_or("21");
    if major.len() > 3 || !major.bytes().all(|c| c.is_ascii_digit()) {
        return Err(IiError::InvalidOperation(
            "Java version must begin with a major version".into(),
        ));
    }
    Ok(major)
}

impl LanguageAdapter for JavaVendor {
    fn identity(&self) -> &'static str {
        super::catalog::provider_name(self.provider)
    }
    fn executable(&self) -> &'static str {
        "java"
    }
    fn resolve_version<'a>(
        &'a self,
        target: &'a LanguageTarget,
        spec: &'a LanguageSpec,
    ) -> ResolveFuture<'a> {
        Box::pin(async move {
            let major = java_major(target)?;
            let arch = match (std::env::consts::OS, std::env::consts::ARCH) {
                ("linux", "x86_64") => "x64",
                ("linux", "aarch64") => "aarch64",
                _ => {
                    return Err(IiError::UnsupportedOperation(
                        "unsupported Java host".into(),
                    ))
                }
            };
            match self.provider {
                OfficialProvider::Zulu => {
                    let azul_arch = if arch == "x64" { "x86_64" } else { "aarch64" };
                    let url = format!("https://api.azul.com/metadata/v1/zulu/packages/?java_version={major}&os=linux&arch={azul_arch}&archive_type=tar.gz&java_package_type=jdk&release_status=ga&availability_types=CA&latest=true");
                    let packages: Vec<AzulSummary> = serde_json::from_str(&get(&url, spec).await?)?;
                    for pkg in packages {
                        let version = pkg
                            .java_version
                            .iter()
                            .map(u32::to_string)
                            .collect::<Vec<_>>()
                            .join(".");
                        if !pkg.name.contains("-ca-jdk")
                            || !pkg.name.ends_with(&format!(
                                "-linux_{}.tar.gz",
                                if arch == "x64" { "x64" } else { "aarch64" }
                            ))
                            || !matches_version(&version, target.version.as_deref())
                        {
                            continue;
                        }
                        integrity::official_url(&pkg.download_url, spec)?;
                        let detail: AzulDetail = serde_json::from_str(
                            &get(
                                &format!(
                                    "https://api.azul.com/metadata/v1/zulu/packages/{}",
                                    pkg.package_uuid
                                ),
                                spec,
                            )
                            .await?,
                        )?;
                        integrity::validate_sha256(&detail.sha256_hash)?;
                        return Ok(Artifact {
                            version,
                            url: pkg.download_url,
                            sha256: detail.sha256_hash,
                            sha512: None,
                            archive_name: pkg.name,
                        });
                    }
                    Err(IiError::LanguageOperationFailed(
                        "no matching Zulu JDK".into(),
                    ))
                }
                OfficialProvider::Corretto => {
                    let repo = format!("corretto/corretto-{major}");
                    let tag = target.version.as_deref().filter(|v| v.contains('.'));
                    let endpoint = match tag {
                        Some(tag) => {
                            format!("https://api.github.com/repos/{repo}/releases/tags/{tag}")
                        }
                        None => format!("https://api.github.com/repos/{repo}/releases/latest"),
                    };
                    let raw: serde_json::Value =
                        serde_json::from_str(&get(&endpoint, spec).await?)?;
                    let version = raw["tag_name"].as_str().ok_or_else(|| {
                        IiError::VerificationFailed("missing Corretto version".into())
                    })?;
                    super::target::validate_version(version).map_err(IiError::InvalidOperation)?;
                    let filename = format!("amazon-corretto-{version}-linux-{arch}.tar.gz");
                    let url =
                        format!("https://corretto.aws/downloads/resources/{version}/{filename}");
                    let body = raw["body"].as_str().ok_or_else(|| {
                        IiError::VerificationFailed("missing Corretto checksums".into())
                    })?;
                    let line = body
                        .lines()
                        .find(|line| line.contains(&format!("]({url})")))
                        .ok_or_else(|| {
                            IiError::VerificationFailed("missing Corretto archive checksum".into())
                        })?;
                    let sha256 = line
                        .split('`')
                        .find(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                        .ok_or_else(|| {
                            IiError::VerificationFailed("missing Corretto SHA256".into())
                        })?
                        .to_string();
                    Ok(Artifact {
                        version: version.into(),
                        url,
                        sha256,
                        sha512: None,
                        archive_name: filename,
                    })
                }
                OfficialProvider::Oracle => {
                    let oracle_arch = if arch == "aarch64" { "aarch64" } else { "x64" };
                    let requested = target.version.as_deref().unwrap_or(major);
                    let pinned = requested.contains('.');
                    let filename = if pinned {
                        format!("jdk-{requested}_linux-{oracle_arch}_bin.tar.gz")
                    } else {
                        format!("jdk-{major}_linux-{oracle_arch}_bin.tar.gz")
                    };
                    let url = format!(
                        "https://download.oracle.com/java/{major}/{}/{filename}",
                        if pinned { "archive" } else { "latest" }
                    );
                    let checksum = get(&format!("{url}.sha256"), spec).await?;
                    let sha256 = checksum
                        .split_whitespace()
                        .next()
                        .unwrap_or_default()
                        .to_string();
                    integrity::validate_sha256(&sha256)?;
                    // Oracle's latest URL is mutable. Include its digest in the slot identity.
                    let version = if pinned {
                        requested.into()
                    } else {
                        format!("{major}-{}", &sha256[..12])
                    };
                    Ok(Artifact {
                        version,
                        url,
                        sha256,
                        sha512: None,
                        archive_name: filename,
                    })
                }
                OfficialProvider::Microsoft => {
                    let page = get(
                        "https://learn.microsoft.com/en-us/java/openjdk/download",
                        spec,
                    )
                    .await?;
                    let arch = if arch == "aarch64" { "arm64" } else { "x64" };
                    let mut selected = None;
                    for part in page
                        .split("href=\"https://aka.ms/download-jdk/microsoft-jdk-")
                        .skip(1)
                    {
                        let Some(name) = part.split('"').next() else {
                            continue;
                        };
                        let Some(version) = name.strip_suffix(&format!("-linux-{arch}.tar.gz"))
                        else {
                            continue;
                        };
                        if matches_version(version, target.version.as_deref()) {
                            selected = Some((version.to_string(), format!("microsoft-jdk-{name}")));
                            break;
                        }
                    }
                    let (version, filename) = selected.ok_or_else(|| {
                        IiError::LanguageOperationFailed("no matching Microsoft JDK".into())
                    })?;
                    let url = format!("https://aka.ms/download-jdk/{filename}");
                    let sums = get(&format!("{url}.sha256sum.txt"), spec).await?;
                    let sha256 = sums
                        .split_whitespace()
                        .next()
                        .unwrap_or_default()
                        .to_string();
                    integrity::validate_sha256(&sha256)?;
                    Ok(Artifact {
                        version,
                        url,
                        sha256,
                        sha512: None,
                        archive_name: filename,
                    })
                }
                _ => Err(IiError::UnsupportedOperation(
                    "unsupported Java vendor".into(),
                )),
            }
        })
    }
}

#[cfg(test)]
mod download_tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn serve_partial(
        stall: bool,
    ) -> (
        String,
        std::sync::mpsc::Sender<()>,
        std::thread::JoinHandle<()>,
    ) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (release, wait) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 1024];
            let _ = stream.read(&mut request);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\nabc")
                .unwrap();
            stream.flush().unwrap();
            if stall {
                let _ = wait.recv();
            }
        });
        (url, release, thread)
    }

    #[tokio::test]
    async fn incomplete_download_fails_and_staging_is_removed() {
        for stall in [false, true] {
            let (url, release, server) = serve_partial(stall);
            let staging = tempfile::tempdir().unwrap();
            let path = staging.path().to_owned();
            let client = reqwest::Client::builder()
                .no_proxy()
                .read_timeout(Duration::from_secs(2))
                .build()
                .unwrap();
            let response = client.get(url).send().await.unwrap();
            assert!(write_response(response, &path.join("archive"), "archive")
                .await
                .is_err());
            drop(release);
            drop(staging);
            assert!(!path.exists());
            server.join().unwrap();
        }
    }
}
