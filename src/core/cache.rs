use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::core::errors::{IiError, Result};

const DOWNLOADS_DIR: &str = "downloads";
const GIT_METADATA_DIR: &str = "git-metadata";
const REPO_METADATA_DIR: &str = "repo-metadata";

#[derive(Debug, Clone)]
pub struct CacheConfig {
    /// Cache directory (None = XDG default)
    pub directory: Option<PathBuf>,
    pub download_ttl: Duration,
    pub git_metadata_ttl: Duration,
    pub repo_metadata_ttl: Duration,
    pub auto_cleanup: bool,
    pub auto_cleanup_threshold: u64,
    pub max_cache_size: u64,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            directory: None,
            download_ttl: Duration::from_secs(7 * 24 * 60 * 60),
            git_metadata_ttl: Duration::from_secs(60 * 60),
            repo_metadata_ttl: Duration::from_secs(6 * 60 * 60),
            auto_cleanup: true,
            auto_cleanup_threshold: 500 * 1024 * 1024,
            max_cache_size: 2 * 1024 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CacheManager {
    base_path: PathBuf,
    config: CacheConfig,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CacheBucketStats {
    pub files: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CacheStats {
    pub base_path: PathBuf,
    pub downloads: CacheBucketStats,
    pub git_metadata: CacheBucketStats,
    pub repo_metadata: CacheBucketStats,
    pub total_files: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CleanupStats {
    pub files_removed: u64,
    pub bytes_freed: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedGitMetadata<T> {
    pub release: T,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedDownload {
    pub url: String,
    pub filename: String,
    pub size: u64,
    pub sha256: String,
    pub timestamp: i64,
}

pub struct GitMetadataCache {
    dir: PathBuf,
    ttl: Duration,
}

pub struct DownloadCache {
    dir: PathBuf,
    ttl: Duration,
}

impl CacheManager {
    pub fn new(config: CacheConfig) -> Result<Self> {
        let base_path = resolve_cache_base_path(&config)?;

        fs::create_dir_all(base_path.join(DOWNLOADS_DIR))?;
        fs::create_dir_all(base_path.join(GIT_METADATA_DIR))?;
        fs::create_dir_all(base_path.join(REPO_METADATA_DIR))?;

        Ok(Self { base_path, config })
    }

    pub fn base_path(&self) -> &Path {
        &self.base_path
    }

    pub fn config(&self) -> &CacheConfig {
        &self.config
    }

    pub fn downloads_path(&self) -> PathBuf {
        self.base_path.join(DOWNLOADS_DIR)
    }

    pub fn git_metadata_path(&self) -> PathBuf {
        self.base_path.join(GIT_METADATA_DIR)
    }

    pub fn repo_metadata_path(&self) -> PathBuf {
        self.base_path.join(REPO_METADATA_DIR)
    }

    pub fn git_metadata_cache(&self) -> GitMetadataCache {
        GitMetadataCache::new(self)
    }

    pub fn download_cache(&self) -> DownloadCache {
        DownloadCache::new(self)
    }

    pub fn get_stats(&self) -> Result<CacheStats> {
        let downloads = collect_dir_stats(&self.downloads_path())?;
        let git_metadata = collect_dir_stats(&self.git_metadata_path())?;
        let repo_metadata = collect_dir_stats(&self.repo_metadata_path())?;

        Ok(CacheStats {
            base_path: self.base_path.clone(),
            total_files: downloads.files + git_metadata.files + repo_metadata.files,
            total_bytes: downloads.bytes + git_metadata.bytes + repo_metadata.bytes,
            downloads,
            git_metadata,
            repo_metadata,
        })
    }

    pub fn get_expired_stats(&self) -> Result<CacheStats> {
        let now = SystemTime::now();
        let downloads =
            collect_expired_stats(&self.downloads_path(), now, self.config.download_ttl)?;
        let git_metadata =
            collect_expired_stats(&self.git_metadata_path(), now, self.config.git_metadata_ttl)?;
        let repo_metadata = collect_expired_stats(
            &self.repo_metadata_path(),
            now,
            self.config.repo_metadata_ttl,
        )?;

        Ok(CacheStats {
            base_path: self.base_path.clone(),
            total_files: downloads.files + git_metadata.files + repo_metadata.files,
            total_bytes: downloads.bytes + git_metadata.bytes + repo_metadata.bytes,
            downloads,
            git_metadata,
            repo_metadata,
        })
    }

    pub fn clean_all(&self) -> Result<CleanupStats> {
        let downloads = self.clean_downloads()?;
        let git = self.clean_git_metadata()?;
        let repo = self.clean_repo_metadata()?;
        Ok(downloads + git + repo)
    }

    pub fn clean_expired(&self) -> Result<CleanupStats> {
        let downloads = self.clean_expired_downloads()?;
        let git = self.clean_expired_git_metadata()?;
        let repo = self.clean_expired_repo_metadata()?;
        Ok(downloads + git + repo)
    }

    pub fn clean_downloads(&self) -> Result<CleanupStats> {
        clean_directory(&self.downloads_path(), |_| true)
    }

    pub fn clean_git_metadata(&self) -> Result<CleanupStats> {
        clean_directory(&self.git_metadata_path(), |_| true)
    }

    pub fn clean_repo_metadata(&self) -> Result<CleanupStats> {
        clean_directory(&self.repo_metadata_path(), |_| true)
    }

    pub fn clean_expired_downloads(&self) -> Result<CleanupStats> {
        let ttl = self.config.download_ttl;
        clean_directory(&self.downloads_path(), |path| is_expired(path, ttl))
    }

    pub fn clean_expired_git_metadata(&self) -> Result<CleanupStats> {
        let ttl = self.config.git_metadata_ttl;
        clean_directory(&self.git_metadata_path(), |path| is_expired(path, ttl))
    }

    pub fn clean_expired_repo_metadata(&self) -> Result<CleanupStats> {
        let ttl = self.config.repo_metadata_ttl;
        clean_directory(&self.repo_metadata_path(), |path| is_expired(path, ttl))
    }
}

impl std::ops::Add for CleanupStats {
    type Output = CleanupStats;

    fn add(self, rhs: Self) -> Self::Output {
        CleanupStats {
            files_removed: self.files_removed + rhs.files_removed,
            bytes_freed: self.bytes_freed + rhs.bytes_freed,
        }
    }
}

impl GitMetadataCache {
    pub fn new(manager: &CacheManager) -> Self {
        Self {
            dir: manager.git_metadata_path(),
            ttl: manager.config.git_metadata_ttl,
        }
    }

    pub fn get<T: serde::de::DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let path = self.entry_path(key);
        if !path.exists() {
            return Ok(None);
        }

        let raw = fs::read_to_string(&path)?;
        let cached: CachedGitMetadata<T> = match serde_json::from_str(&raw) {
            Ok(value) => value,
            Err(_) => {
                let _ = fs::remove_file(&path);
                return Ok(None);
            }
        };

        if is_timestamp_expired(cached.timestamp, self.ttl)? {
            let _ = fs::remove_file(&path);
            return Ok(None);
        }

        Ok(Some(cached.release))
    }

    pub fn set<T: Serialize>(&self, key: &str, release: &T) -> Result<()> {
        fs::create_dir_all(&self.dir)?;

        let cached = CachedGitMetadata {
            release,
            timestamp: unix_timestamp_now()?,
        };

        let content = serde_json::to_string_pretty(&cached)?;
        fs::write(self.entry_path(key), content)?;
        Ok(())
    }

    fn entry_path(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{}.json", sanitize_cache_key(key)))
    }
}

impl DownloadCache {
    pub fn new(manager: &CacheManager) -> Self {
        Self {
            dir: manager.downloads_path(),
            ttl: manager.config.download_ttl,
        }
    }

    pub fn get(&self, url: &str) -> Result<Option<PathBuf>> {
        let metadata_path = self.metadata_path(url);
        if !metadata_path.exists() {
            return Ok(None);
        }

        let raw = fs::read_to_string(&metadata_path)?;
        let cached: CachedDownload = match serde_json::from_str(&raw) {
            Ok(value) => value,
            Err(_) => {
                let _ = fs::remove_file(&metadata_path);
                return Ok(None);
            }
        };

        if is_timestamp_expired(cached.timestamp, self.ttl)? {
            let _ = fs::remove_file(&metadata_path);
            return Ok(None);
        }

        let file_path = self.dir.join(&cached.filename);
        if !file_path.exists() {
            let _ = fs::remove_file(&metadata_path);
            return Ok(None);
        }

        let file_meta = fs::metadata(&file_path)?;
        if file_meta.len() != cached.size {
            let _ = fs::remove_file(&metadata_path);
            return Ok(None);
        }

        let actual_sha = sha256_file(&file_path)?;
        if !actual_sha.eq_ignore_ascii_case(&cached.sha256) {
            let _ = fs::remove_file(&metadata_path);
            return Ok(None);
        }

        Ok(Some(file_path))
    }

    pub fn set(&self, url: &str, path: &Path, sha256: Option<String>) -> Result<()> {
        let filename = path
            .file_name()
            .and_then(|v| v.to_str())
            .ok_or_else(|| IiError::InvalidPath(path.to_path_buf()))?
            .to_string();

        let size = fs::metadata(path)?.len();
        let computed_sha = match sha256 {
            Some(value) => value,
            None => sha256_file(path)?,
        };

        let metadata = CachedDownload {
            url: url.to_string(),
            filename,
            size,
            sha256: computed_sha,
            timestamp: unix_timestamp_now()?,
        };

        fs::create_dir_all(&self.dir)?;
        fs::write(
            self.metadata_path(url),
            serde_json::to_string_pretty(&metadata)?,
        )?;

        Ok(())
    }

    fn metadata_path(&self, url: &str) -> PathBuf {
        let mut hasher = Sha256::new();
        hasher.update(url.as_bytes());
        let hash = crate::infra::encoding::hex_encode(&hasher.finalize());
        self.dir.join(format!("{}.meta.json", hash))
    }
}

pub fn parse_size(value: &str) -> Result<u64> {
    let normalized = value
        .trim()
        .to_uppercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>();

    if normalized.is_empty() {
        return Err(IiError::InvalidSize(value.to_string()));
    }

    let unit_start = normalized
        .char_indices()
        .find_map(|(idx, ch)| (!ch.is_ascii_digit()).then_some(idx))
        .unwrap_or(normalized.len());

    let number = &normalized[..unit_start];
    if number.is_empty() {
        return Err(IiError::InvalidSize(value.to_string()));
    }

    let unit = &normalized[unit_start..];
    let base = number
        .parse::<u64>()
        .map_err(|_| IiError::InvalidSize(value.to_string()))?;

    let multiplier = match unit {
        "" | "B" => 1,
        "K" | "KB" => 1024,
        "M" | "MB" => 1024 * 1024,
        "G" | "GB" => 1024 * 1024 * 1024,
        "T" | "TB" => 1024_u64.pow(4),
        _ => return Err(IiError::InvalidSize(value.to_string())),
    };

    base.checked_mul(multiplier)
        .ok_or_else(|| IiError::InvalidSize(value.to_string()))
}

pub fn parse_duration(value: &str) -> Result<Duration> {
    let normalized = value
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>();

    if normalized.is_empty() {
        return Err(IiError::InvalidDuration(value.to_string()));
    }

    let unit_start = normalized
        .char_indices()
        .find_map(|(idx, ch)| (!ch.is_ascii_digit()).then_some(idx))
        .unwrap_or(normalized.len());

    let number = &normalized[..unit_start];
    if number.is_empty() {
        return Err(IiError::InvalidDuration(value.to_string()));
    }

    let unit = &normalized[unit_start..];
    let base = number
        .parse::<u64>()
        .map_err(|_| IiError::InvalidDuration(value.to_string()))?;

    let secs = match unit {
        "" | "s" | "sec" | "secs" | "second" | "seconds" => base,
        "m" | "min" | "mins" | "minute" | "minutes" => base.saturating_mul(60),
        "h" | "hr" | "hrs" | "hour" | "hours" => base.saturating_mul(60 * 60),
        "d" | "day" | "days" => base.saturating_mul(24 * 60 * 60),
        "w" | "week" | "weeks" => base.saturating_mul(7 * 24 * 60 * 60),
        _ => return Err(IiError::InvalidDuration(value.to_string())),
    };

    Ok(Duration::from_secs(secs))
}

fn resolve_cache_base_path(config: &CacheConfig) -> Result<PathBuf> {
    if let Some(path) = &config.directory {
        return Ok(path.clone());
    }

    if let Some(base) = dirs::cache_dir() {
        return Ok(base.join("ii"));
    }

    if let Some(home) = dirs::home_dir() {
        return Ok(home.join(".cache").join("ii"));
    }

    Err(IiError::ConfigParseError(
        "Could not determine cache directory".to_string(),
    ))
}

fn collect_dir_stats(dir: &Path) -> Result<CacheBucketStats> {
    if !dir.exists() {
        return Ok(CacheBucketStats::default());
    }

    let mut stats = CacheBucketStats::default();
    let mut stack = vec![dir.to_path_buf()];

    while let Some(path) = stack.pop() {
        for entry in fs::read_dir(&path)? {
            let entry = entry?;
            let entry_path = entry.path();
            let metadata = entry.metadata()?;

            if metadata.is_dir() {
                stack.push(entry_path);
            } else if metadata.is_file() {
                stats.files += 1;
                stats.bytes += metadata.len();
            }
        }
    }

    Ok(stats)
}

fn collect_expired_stats(dir: &Path, now: SystemTime, ttl: Duration) -> Result<CacheBucketStats> {
    if !dir.exists() {
        return Ok(CacheBucketStats::default());
    }

    let mut stats = CacheBucketStats::default();
    let mut stack = vec![dir.to_path_buf()];

    while let Some(path) = stack.pop() {
        for entry in fs::read_dir(&path)? {
            let entry = entry?;
            let entry_path = entry.path();
            let metadata = entry.metadata()?;

            if metadata.is_dir() {
                stack.push(entry_path);
            } else if metadata.is_file() {
                let modified = metadata.modified().unwrap_or(now);
                let age = now.duration_since(modified).unwrap_or_default();
                if age > ttl {
                    stats.files += 1;
                    stats.bytes += metadata.len();
                }
            }
        }
    }

    Ok(stats)
}

fn clean_directory<F>(dir: &Path, mut should_remove: F) -> Result<CleanupStats>
where
    F: FnMut(&Path) -> bool,
{
    if !dir.exists() {
        return Ok(CleanupStats::default());
    }

    let mut cleaned = CleanupStats::default();
    let mut stack = vec![dir.to_path_buf()];

    while let Some(path) = stack.pop() {
        for entry in fs::read_dir(&path)? {
            let entry = entry?;
            let entry_path = entry.path();
            let metadata = entry.metadata()?;

            if metadata.is_dir() {
                stack.push(entry_path);
                continue;
            }

            if metadata.is_file() && should_remove(&entry_path) {
                cleaned.files_removed += 1;
                cleaned.bytes_freed += metadata.len();
                fs::remove_file(entry_path)?;
            }
        }
    }

    Ok(cleaned)
}

fn is_expired(path: &Path, ttl: Duration) -> bool {
    let now = SystemTime::now();
    let modified = match fs::metadata(path).and_then(|m| m.modified()) {
        Ok(mtime) => mtime,
        Err(_) => return false,
    };

    match now.duration_since(modified) {
        Ok(age) => age > ttl,
        Err(_) => false,
    }
}

fn sanitize_cache_key(key: &str) -> String {
    key.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

fn unix_timestamp_now() -> Result<i64> {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| IiError::Unknown(format!("Invalid system time: {}", e)))?;
    Ok(duration.as_millis() as i64)
}

fn is_timestamp_expired(timestamp: i64, ttl: Duration) -> Result<bool> {
    let now = unix_timestamp_now()?;
    let age_ms = now.saturating_sub(timestamp) as u128;
    Ok(age_ms > ttl.as_millis())
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 8192];

    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }

    Ok(crate::infra::encoding::hex_encode(&hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_manager(temp: &tempfile::TempDir) -> CacheManager {
        CacheManager::new(CacheConfig {
            directory: Some(temp.path().join("cache")),
            ..CacheConfig::default()
        })
        .unwrap()
    }

    #[test]
    fn cache_manager_creates_expected_subdirectories() {
        let temp = tempfile::tempdir().unwrap();
        let manager = test_manager(&temp);

        assert!(manager.downloads_path().exists());
        assert!(manager.git_metadata_path().exists());
        assert!(manager.repo_metadata_path().exists());
    }

    #[test]
    fn parse_size_supports_long_and_short_units() {
        assert_eq!(parse_size("500MB").unwrap(), 500 * 1024 * 1024);
        assert_eq!(parse_size("2G").unwrap(), 2 * 1024 * 1024 * 1024);
        assert_eq!(parse_size("1TB").unwrap(), 1024_u64.pow(4));
        assert_eq!(parse_size("128").unwrap(), 128);
    }

    #[test]
    fn parse_size_rejects_invalid_values() {
        assert!(parse_size("").is_err());
        assert!(parse_size("abc").is_err());
        assert!(parse_size("50XB").is_err());
    }

    #[test]
    fn parse_duration_supports_expected_units() {
        assert_eq!(parse_duration("1h").unwrap(), Duration::from_secs(60 * 60));
        assert_eq!(
            parse_duration("7d").unwrap(),
            Duration::from_secs(7 * 24 * 60 * 60)
        );
        assert_eq!(parse_duration("30m").unwrap(), Duration::from_secs(30 * 60));
    }

    #[test]
    fn parse_duration_rejects_invalid_values() {
        assert!(parse_duration("").is_err());
        assert!(parse_duration("one-hour").is_err());
        assert!(parse_duration("12x").is_err());
    }

    #[test]
    fn cache_stats_count_files_and_bytes() {
        let temp = tempfile::tempdir().unwrap();
        let manager = test_manager(&temp);

        let download_file = manager.downloads_path().join("pkg.tar.zst");
        fs::write(&download_file, b"abc").unwrap();

        let git_file = manager.git_metadata_path().join("repo.json");
        fs::write(&git_file, b"12345").unwrap();

        let stats = manager.get_stats().unwrap();
        assert_eq!(stats.total_files, 2);
        assert_eq!(stats.total_bytes, 8);
        assert_eq!(stats.downloads.files, 1);
        assert_eq!(stats.git_metadata.files, 1);
    }

    #[test]
    fn clean_expired_removes_files_older_than_ttl() {
        let temp = tempfile::tempdir().unwrap();
        let manager = CacheManager::new(CacheConfig {
            directory: Some(temp.path().join("cache")),
            download_ttl: Duration::from_millis(1),
            git_metadata_ttl: Duration::from_millis(1),
            repo_metadata_ttl: Duration::from_millis(1),
            ..CacheConfig::default()
        })
        .unwrap();

        fs::write(manager.downloads_path().join("a"), b"data").unwrap();
        std::thread::sleep(Duration::from_millis(10));

        let cleaned = manager.clean_expired().unwrap();
        assert_eq!(cleaned.files_removed, 1);
        assert_eq!(cleaned.bytes_freed, 4);
    }

    #[test]
    fn git_metadata_cache_respects_ttl() {
        let temp = tempfile::tempdir().unwrap();
        let manager = CacheManager::new(CacheConfig {
            directory: Some(temp.path().join("cache")),
            git_metadata_ttl: Duration::from_millis(1),
            ..CacheConfig::default()
        })
        .unwrap();

        let cache = manager.git_metadata_cache();
        cache
            .set("owner/repo", &serde_json::json!({ "tag": "v1.0.0" }))
            .unwrap();

        let first = cache.get::<serde_json::Value>("owner/repo").unwrap();
        assert!(first.is_some());

        std::thread::sleep(Duration::from_millis(10));
        let second = cache.get::<serde_json::Value>("owner/repo").unwrap();
        assert!(second.is_none());
    }

    #[test]
    fn download_cache_verifies_integrity() {
        let temp = tempfile::tempdir().unwrap();
        let manager = test_manager(&temp);

        let cache = manager.download_cache();
        let download = manager.downloads_path().join("pkg.bin");
        fs::write(&download, b"content").unwrap();

        cache
            .set("https://example.com/pkg.bin", &download, None)
            .unwrap();

        let cached = cache.get("https://example.com/pkg.bin").unwrap();
        assert!(cached.is_some());

        fs::write(&download, b"tampered").unwrap();
        let tampered = cache.get("https://example.com/pkg.bin").unwrap();
        assert!(tampered.is_none());
    }
}
