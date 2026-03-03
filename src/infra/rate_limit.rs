//! Rate limiter for HTTP requests to prevent DDOS of package providers
//!
//! This module provides rate limiting functionality for `ii cross refresh` and other
//! operations that make HTTP requests to external package repositories.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

/// Configuration for rate limiting
#[derive(Debug, Clone)]
pub struct RateLimiterConfig {
    /// Maximum requests per domain per time window
    pub requests_per_domain: u32,
    /// Time window in seconds for per-domain limiting
    pub domain_window_secs: u64,
    /// Maximum concurrent requests globally
    pub max_concurrent: usize,
    /// Request timeout in seconds
    pub request_timeout_secs: u64,
    /// Maximum number of redirects to follow
    pub max_redirects: u32,
    /// Cache TTL for version check results in minutes
    pub cache_ttl_mins: u64,
}

impl Default for RateLimiterConfig {
    fn default() -> Self {
        Self {
            requests_per_domain: 1,
            domain_window_secs: 2,
            max_concurrent: 4,
            request_timeout_secs: 30,
            max_redirects: 5,
            cache_ttl_mins: 60,
        }
    }
}

/// Request tracking for a single domain
#[derive(Debug)]
struct DomainTracker {
    requests: Vec<Instant>,
}

impl DomainTracker {
    fn new() -> Self {
        Self {
            requests: Vec::new(),
        }
    }

    /// Clean up old requests outside the time window
    fn cleanup(&mut self, window: Duration) {
        let _cutoff = Instant::now() - window;
        self.requests.retain(|&t| t.elapsed() < window);
    }

    /// Check if a new request is allowed
    fn can_request(&mut self, window: Duration, limit: u32) -> bool {
        self.cleanup(window);
        self.requests.len() < limit as usize
    }

    /// Record a new request
    fn record_request(&mut self) {
        self.requests.push(Instant::now());
    }

    /// Get time until next request is allowed
    fn time_until_next(&self, window: Duration) -> Option<Duration> {
        if self.requests.is_empty() {
            return None;
        }
        let _cutoff = Instant::now() - window;
        if let Some(oldest) = self.requests.iter().min() {
            let elapsed = oldest.elapsed();
            if elapsed < window {
                return Some(window - elapsed);
            }
        }
        None
    }
}

/// Rate limiter for HTTP requests
#[derive(Debug)]
pub struct RateLimiter {
    config: RateLimiterConfig,
    domains: Arc<Mutex<HashMap<String, DomainTracker>>>,
    semaphore: Arc<tokio::sync::Semaphore>,
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new()
    }
}

impl RateLimiter {
    /// Create a new rate limiter with default configuration
    pub fn new() -> Self {
        Self::with_config(RateLimiterConfig::default())
    }

    /// Create a new rate limiter with custom configuration
    pub fn with_config(config: RateLimiterConfig) -> Self {
        let semaphore = Arc::new(tokio::sync::Semaphore::new(config.max_concurrent));
        Self {
            config,
            domains: Arc::new(Mutex::new(HashMap::new())),
            semaphore,
        }
    }

    /// Extract domain from URL
    fn extract_domain(&self, url: &str) -> Option<String> {
        url.split("//")
            .nth(1)?
            .split('/')
            .next()
            .map(|s| s.to_string())
    }

    /// Acquire a permit for making a request, respecting rate limits
    pub async fn acquire(&self, url: &str) -> RateLimitPermit {
        let domain = self
            .extract_domain(url)
            .unwrap_or_else(|| "unknown".to_string());
        let window = Duration::from_secs(self.config.domain_window_secs);

        // Wait for domain rate limit
        loop {
            let can_proceed = {
                let mut domains = self.domains.lock().await;
                let tracker = domains
                    .entry(domain.clone())
                    .or_insert_with(DomainTracker::new);

                if tracker.can_request(window, self.config.requests_per_domain) {
                    tracker.record_request();
                    true
                } else {
                    false
                }
            };

            if can_proceed {
                break;
            }

            // Wait before retrying
            let wait_time = {
                let domains = self.domains.lock().await;
                if let Some(tracker) = domains.get(&domain) {
                    tracker
                        .time_until_next(window)
                        .unwrap_or(Duration::from_millis(100))
                } else {
                    Duration::from_millis(100)
                }
            };

            tokio::time::sleep(wait_time).await;
        }

        // Acquire global concurrent limit permit
        let permit = self
            .semaphore
            .clone()
            .acquire_owned()
            .await
            .expect("Semaphore should not be closed");

        RateLimitPermit { _permit: permit }
    }

    /// Get the request timeout duration
    pub fn timeout(&self) -> Duration {
        Duration::from_secs(self.config.request_timeout_secs)
    }

    /// Get the maximum number of redirects
    pub fn max_redirects(&self) -> u32 {
        self.config.max_redirects
    }

    /// Get the cache TTL
    pub fn cache_ttl(&self) -> Duration {
        Duration::from_secs(self.config.cache_ttl_mins * 60)
    }
}

/// Permit for a rate-limited request
/// When dropped, the permit is released
pub struct RateLimitPermit {
    _permit: tokio::sync::OwnedSemaphorePermit,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_domain() {
        let limiter = RateLimiter::new();

        assert_eq!(
            limiter.extract_domain("https://example.com/path"),
            Some("example.com".to_string())
        );
        assert_eq!(
            limiter.extract_domain("https://packages.microsoft.com/repos/code"),
            Some("packages.microsoft.com".to_string())
        );
        assert_eq!(
            limiter.extract_domain("http://example.com"),
            Some("example.com".to_string())
        );
    }

    #[tokio::test]
    async fn test_rate_limiter_acquire() {
        let limiter = RateLimiter::with_config(RateLimiterConfig {
            requests_per_domain: 2,
            domain_window_secs: 60,
            max_concurrent: 10,
            ..Default::default()
        });

        // First two requests should succeed immediately
        let _permit1 = limiter.acquire("https://example.com/test").await;
        let _permit2 = limiter.acquire("https://example.com/test2").await;

        // Both permits should be held
        // When they go out of scope, they are released
    }
}
