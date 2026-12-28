//! Professional progress reporting module
//!
//! This module provides comprehensive progress reporting for package operations,
//! including downloads, installations, and updates, with features similar to pacman.

pub mod animations;
pub mod bars;
pub mod download_bar;
pub mod formatter;
pub mod multi_bar;
pub mod render;
pub mod spinner;
pub mod stage_tracker;

pub use bars::{BarConfig, ProgressTask, TaskSnapshot, TaskStatus, Visibility};
pub use formatter::format_size;
pub use spinner::{apply_spinner_style, Spinner, SpinnerOptions, SpinnerTheme, SpinnerType};
pub use stage_tracker::StageTracker;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Speed calculator using exponential moving average for smooth display
#[derive(Debug)]
pub struct SpeedCalculator {
    samples: Vec<(std::time::Instant, u64)>,
    last_speed: f64,
    alpha: f64,
    max_samples: usize,
    max_age: std::time::Duration,
}

impl SpeedCalculator {
    /// Create a new speed calculator
    ///
    /// # Arguments
    /// * `alpha` - Smoothing factor (0.1-0.3 recommended)
    /// * `max_samples` - Maximum number of samples to keep
    /// * `max_age` - Maximum age of samples to consider
    pub fn new(alpha: f64, max_samples: usize, max_age: std::time::Duration) -> Self {
        Self {
            samples: Vec::with_capacity(max_samples),
            last_speed: 0.0,
            alpha: alpha.clamp(0.01, 0.99),
            max_samples,
            max_age,
        }
    }

    /// Update with new bytes downloaded
    pub fn update(&mut self, bytes: u64) -> f64 {
        let now = std::time::Instant::now();
        self.samples.push((now, bytes));

        // Remove old samples (older than max_age)
        let cutoff_duration = self.max_age;
        self.samples
            .retain(|(t, _)| now.saturating_duration_since(*t) < cutoff_duration);

        // Limit number of samples
        if self.samples.len() > self.max_samples {
            self.samples.remove(0);
        }

        // Calculate current speed
        let current_speed = if self.samples.len() >= 2 {
            let first = &self.samples[0];
            let last = &self.samples[self.samples.len() - 1];
            let bytes_diff = last.1.saturating_sub(first.1);
            let time_diff = last.0.saturating_duration_since(first.0);

            if time_diff.as_secs_f64() > 0.0 {
                bytes_diff as f64 / time_diff.as_secs_f64()
            } else {
                self.last_speed
            }
        } else {
            self.last_speed
        };

        // Apply exponential moving average
        self.last_speed = self.alpha * current_speed + (1.0 - self.alpha) * self.last_speed;
        self.last_speed
    }

    /// Get the current speed
    pub fn current_speed(&self) -> f64 {
        self.last_speed
    }

    /// Reset the calculator
    pub fn reset(&mut self) {
        self.samples.clear();
        self.last_speed = 0.0;
    }
}

impl Default for SpeedCalculator {
    fn default() -> Self {
        Self::new(0.2, 50, std::time::Duration::from_secs(5))
    }
}

/// Shared download state for progress tracking
#[derive(Debug, Clone)]
pub struct DownloadState {
    bytes_downloaded: Arc<AtomicU64>,
    total_bytes: u64,
}

impl DownloadState {
    /// Create a new download state
    pub fn new(total_bytes: u64) -> Self {
        Self {
            bytes_downloaded: Arc::new(AtomicU64::new(0)),
            total_bytes,
        }
    }

    /// Get the total bytes
    pub fn total(&self) -> u64 {
        self.total_bytes
    }

    /// Get the downloaded bytes
    pub fn downloaded(&self) -> u64 {
        self.bytes_downloaded.load(Ordering::Relaxed)
    }

    /// Get the remaining bytes
    pub fn remaining(&self) -> u64 {
        self.total_bytes.saturating_sub(self.downloaded())
    }

    /// Get the progress percentage (0-100)
    pub fn progress(&self) -> u8 {
        if self.total_bytes == 0 {
            return 0;
        }
        let pct = (self.downloaded() as f64 / self.total_bytes as f64 * 100.0) as u8;
        pct.min(100)
    }

    /// Add downloaded bytes
    pub fn add(&self, bytes: u64) {
        self.bytes_downloaded.fetch_add(bytes, Ordering::Relaxed);
    }

    /// Set the downloaded bytes
    pub fn set(&self, bytes: u64) {
        self.bytes_downloaded.store(bytes, Ordering::Relaxed);
    }

    /// Check if download is complete
    pub fn is_complete(&self) -> bool {
        self.downloaded() >= self.total_bytes && self.total_bytes > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_speed_calculator() {
        let mut calc = SpeedCalculator::default();

        // The first sample has no elapsed interval to compare against yet.
        assert_eq!(calc.update(1_000_000), 0.0);

        std::thread::sleep(std::time::Duration::from_millis(100));
        let speed = calc.update(2_000_000);
        assert!(speed > 0.0);

        std::thread::sleep(std::time::Duration::from_millis(100));
        let next_speed = calc.update(3_000_000);
        assert!(next_speed > 0.0);
    }

    #[test]
    fn test_download_state() {
        let state = DownloadState::new(1000);

        assert_eq!(state.total(), 1000);
        assert_eq!(state.downloaded(), 0);
        assert_eq!(state.remaining(), 1000);
        assert_eq!(state.progress(), 0);
        assert!(!state.is_complete());

        state.add(500);
        assert_eq!(state.downloaded(), 500);
        assert_eq!(state.remaining(), 500);
        assert_eq!(state.progress(), 50);
        assert!(!state.is_complete());

        state.add(500);
        assert_eq!(state.downloaded(), 1000);
        assert_eq!(state.remaining(), 0);
        assert_eq!(state.progress(), 100);
        assert!(state.is_complete());
    }
}
