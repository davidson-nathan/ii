use crate::backends::native::detect::Distro;
use crate::core::errors::{IiError, Result};
use crate::core::history::VersionCompare;
use reqwest::header::{HeaderMap, RETRY_AFTER};
use std::cmp::Ordering;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use url::Url;

use super::types::{Architecture, AssetFormat, GitPlatform, GitTarget, Libc, OperatingSystem};

const GIT_PREFIX: &str = "git:";
const MAX_RATE_LIMIT_DELAY_SECONDS: u64 = 30;

fn init_github_token_hint_shown() -> AtomicBool {
    AtomicBool::new(false)
}

static GITHUB_TOKEN_HINT_SHOWN: crate::infra::sync::Lazy<AtomicBool> =
    crate::infra::sync::Lazy::new(init_github_token_hint_shown);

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
    } else if lower.ends_with(".tar.zst") || lower.ends_with(".zst") {
        AssetFormat::TarZst
    } else if lower.ends_with(".zip") {
        AssetFormat::Zip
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

pub fn default_format_preference() -> Vec<AssetFormat> {
    match Distro::detect() {
        Ok(Distro::Debian | Distro::Ubuntu | Distro::LinuxMint | Distro::Pop) => vec![
            AssetFormat::Deb,
            AssetFormat::TarGz,
            AssetFormat::TarXz,
            AssetFormat::TarBz2,
            AssetFormat::Zip,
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
            AssetFormat::Zip,
            AssetFormat::Deb,
            AssetFormat::AppImage,
        ],
        _ => vec![
            AssetFormat::TarGz,
            AssetFormat::TarXz,
            AssetFormat::TarBz2,
            AssetFormat::Zip,
            AssetFormat::Deb,
            AssetFormat::Rpm,
            AssetFormat::AppImage,
        ],
    }
}

pub fn encode_gitlab_project(project_path: &str) -> String {
    project_path.replace('/', "%2F")
}

pub fn github_token() -> Option<String> {
    std::env::var("II_GITHUB_TOKEN")
        .ok()
        .or_else(|| std::env::var("GITHUB_TOKEN").ok())
        .filter(|value| !value.is_empty())
}

pub fn show_github_token_hint_once(target: &GitTarget) {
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

pub fn parse_rate_limit_delay(headers: &HeaderMap) -> Duration {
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

pub fn build_http_client() -> Result<reqwest::Client> {
    use reqwest::header::{ACCEPT, USER_AGENT};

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

pub fn is_prerelease_tag(tag: &str) -> bool {
    let lower = tag.to_ascii_lowercase();
    lower.contains("alpha")
        || lower.contains("beta")
        || lower.contains("rc")
        || lower.contains("pre")
        || lower.contains("nightly")
}

pub fn compare_versions(current: &str, latest: &str) -> Ordering {
    match crate::core::history::compare_versions(current, latest) {
        VersionCompare::Greater => Ordering::Less,
        VersionCompare::Equal => Ordering::Equal,
        VersionCompare::Lesser => Ordering::Greater,
    }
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
    fn compare_versions_works_for_semver_like_tags() {
        assert_eq!(compare_versions("1.0.0", "1.2.0"), Ordering::Less);
        assert_eq!(compare_versions("2.0.0", "2.0.0"), Ordering::Equal);
        assert_eq!(compare_versions("2.1.0", "2.0.0"), Ordering::Greater);
    }
}
