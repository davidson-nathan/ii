use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::app::cross_install::git::{parse_git_target, GitRelease, GitReleaseClient};
use crate::core::errors::Result;
use crate::core::history::{compare_versions, VersionCompare};

#[derive(Debug, Clone)]
pub struct LatestGitRelease {
    pub version: String,
    pub release: GitRelease,
}

#[derive(Debug, Clone)]
struct CachedRelease {
    checked_at: Instant,
    release: GitRelease,
}

#[derive(Debug)]
pub struct UpdateChecker {
    client: GitReleaseClient,
    cache_ttl: Duration,
    cache: Mutex<HashMap<String, CachedRelease>>,
}

impl UpdateChecker {
    pub fn new(cache_ttl: Duration) -> Result<Self> {
        Ok(Self {
            client: GitReleaseClient::new()?,
            cache_ttl,
            cache: Mutex::new(HashMap::new()),
        })
    }

    pub async fn check_latest(
        &self,
        repository_url: &str,
        include_prerelease: bool,
    ) -> Result<LatestGitRelease> {
        let key = format!("{}:{}", repository_url, include_prerelease);

        if let Some(cached) = self.get_cached(&key) {
            return Ok(LatestGitRelease {
                version: cached.release.version.clone(),
                release: cached.release,
            });
        }

        let target = parse_git_target(&format!("git:{}", repository_url))?;
        let release = self
            .client
            .fetch_latest(&target, include_prerelease)
            .await?;
        self.put_cached(&key, release.clone());
        Ok(LatestGitRelease {
            version: release.version.clone(),
            release,
        })
    }

    pub fn compare_versions(&self, current: &str, latest: &str) -> VersionCompare {
        compare_versions(current, latest)
    }

    fn get_cached(&self, key: &str) -> Option<CachedRelease> {
        let cache = self.cache.lock().ok()?;
        let entry = cache.get(key)?;
        if entry.checked_at.elapsed() <= self.cache_ttl {
            Some(entry.clone())
        } else {
            None
        }
    }

    fn put_cached(&self, key: &str, release: GitRelease) {
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(
                key.to_string(),
                CachedRelease {
                    checked_at: Instant::now(),
                    release,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::UpdateChecker;
    use std::time::Duration;

    #[test]
    fn compares_versions_with_history_logic() {
        let checker = UpdateChecker::new(Duration::from_secs(30)).unwrap();
        let comparison = checker.compare_versions("1.0.0", "1.1.0");
        assert!(matches!(
            comparison,
            crate::core::history::VersionCompare::Greater
        ));
    }
}
