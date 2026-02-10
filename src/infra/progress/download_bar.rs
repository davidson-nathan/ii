//! Download progress bar with speed and ETA calculation
//!
//! Provides enhanced progress tracking for individual downloads with
//! real-time speed calculation and ETA estimation.

use std::time::{Duration, Instant};

use indicatif::{ProgressBar, ProgressStyle};
use termion::{color, style};

use super::{DownloadState, SpeedCalculator};

/// Download progress bar with speed and ETA tracking
pub struct DownloadProgressBar {
    bar: ProgressBar,
    state: DownloadState,
    speed_calculator: SpeedCalculator,
    start_time: Instant,
    name: String,
    use_colors: bool,
}

impl DownloadProgressBar {
    /// Create a new download progress bar
    ///
    /// # Arguments
    /// * `name` - Package/file name
    /// * `total_bytes` - Total size in bytes
    pub fn new(name: &str, total_bytes: u64) -> Self {
        let bar = ProgressBar::new(total_bytes);
        bar.set_style(ProgressStyle::default_bar()
            .template("{msg}")
            .unwrap());
        
        Self {
            bar,
            state: DownloadState::new(total_bytes),
            speed_calculator: SpeedCalculator::default(),
            start_time: Instant::now(),
            name: name.to_string(),
            use_colors: true,
        }
    }

    /// Create with custom styling
    pub fn with_style(name: &str, total_bytes: u64, use_colors: bool) -> Self {
        let mut bar = Self::new(name, total_bytes);
        bar.use_colors = use_colors;
        bar
    }

    /// Update progress with new bytes downloaded
    pub fn update(&mut self, bytes: u64) {
        self.state.add(bytes);
        let speed = self.speed_calculator.update(self.state.downloaded());
        let eta = self.calculate_eta(speed);
        self.render(speed, eta);
    }

    /// Set the exact downloaded amount
    pub fn set_position(&mut self, pos: u64) {
        self.state.set(pos);
        let speed = self.speed_calculator.update(self.state.downloaded());
        let eta = self.calculate_eta(speed);
        self.render(speed, eta);
    }

    /// Increment the downloaded amount
    pub fn inc(&mut self, delta: u64) {
        self.update(delta);
    }

    /// Calculate ETA based on current speed
    fn calculate_eta(&self, speed: f64) -> Duration {
        if speed > 0.0 {
            let remaining = self.state.remaining() as f64;
            let seconds = remaining / speed;
            Duration::from_secs_f64(seconds)
        } else {
            Duration::MAX
        }
    }

    /// Render the progress bar
    fn render(&self, speed: f64, eta: Duration) {
        let progress = self.state.progress();
        let downloaded = self.state.downloaded();
        let total = self.state.total();
        
        // Format sizes
        let downloaded_str = format_size(downloaded);
        let total_str = format_size(total);
        let speed_str = format_speed(speed);
        let eta_str = format_eta(eta);
        
        // Format progress bar
        let bar_width = 40;
        let filled = (progress as f64 / 100.0 * bar_width as f64) as usize;
        let filled = filled.min(bar_width);
        let bar = "█".repeat(filled) + &" ".repeat(bar_width - filled);
        
        // Build message
        let msg = if self.use_colors {
            format!(
                "{}{}{} {:>15} {:>15} {:>8} {} [{}{}{}] {}{}{}{}{}",
                color::Fg(color::Reset),
                self.name,
                color::Fg(color::Reset),
                downloaded_str,
                total_str,
                speed_str,
                eta_str,
                color::Fg(color::Cyan),
                bar,
                color::Fg(color::Blue),
                color::Fg(color::Green),
                style::Bold,
                progress,
                "%",
                style::Reset,
            )
        } else {
            format!(
                "{} {:>15} {:>15} {:>8} {} [{}] {}%",
                self.name,
                downloaded_str,
                total_str,
                speed_str,
                eta_str,
                bar,
                progress
            )
        };
        
        self.bar.set_message(msg);
        self.bar.set_position(downloaded);
    }

    /// Mark the download as complete
    pub fn finish(&mut self) {
        self.bar.finish_with_message(format!(
            "{} {:>15} {:>15} {:>8} {} [████████████████████████████████████████████████] {}{}{}",
            self.name,
            format_size(self.state.total()),
            format_size(self.state.total()),
            format_speed(self.speed_calculator.current_speed()),
            format_eta(Duration::from_secs(0)),
            color::Fg(color::Green),
            style::Bold,
            100,
        ));
    }

    /// Mark the download as failed
    pub fn fail(&mut self, error: &str) {
        self.bar.abandon_with_message(format!(
            "{}{}{} - Failed: {}",
            color::Fg(color::Red),
            style::Bold,
            self.name,
            error,
        ));
    }

    /// Get the download state
    pub fn state(&self) -> &DownloadState {
        &self.state
    }

    /// Get the current speed in bytes per second
    pub fn speed(&self) -> f64 {
        self.speed_calculator.current_speed()
    }

    /// Get the elapsed time since start
    pub fn elapsed(&self) -> Duration {
        self.start_time.elapsed()
    }

    /// Enable or disable colors
    pub fn set_colors(&mut self, use_colors: bool) {
        self.use_colors = use_colors;
    }
}

/// Format bytes as human-readable size
pub fn format_size(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KiB", "MiB", "GiB", "TiB"];
    let mut size = bytes as f64;
    let mut unit_idx = 0;
    
    while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
        size /= 1024.0;
        unit_idx += 1;
    }
    
    if unit_idx == 0 {
        format!("{:.1} {}", size, UNITS[unit_idx])
    } else {
        format!("{:.1} {}", size, UNITS[unit_idx])
    }
}

/// Format speed as human-readable bytes per second
pub fn format_speed(bytes_per_sec: f64) -> String {
    const UNITS: &[&str] = &["B/s", "KiB/s", "MiB/s", "GiB/s"];
    let mut speed = bytes_per_sec;
    let mut unit_idx = 0;
    
    while speed >= 1024.0 && unit_idx < UNITS.len() - 1 {
        speed /= 1024.0;
        unit_idx += 1;
    }
    
    if unit_idx == 0 {
        format!("{:.2} {}", speed, UNITS[unit_idx])
    } else {
        format!("{:.2} {}", speed, UNITS[unit_idx])
    }
}

/// Format duration as MM:SS or HH:MM:SS
pub fn format_eta(duration: Duration) -> String {
    let secs = duration.as_secs();
    
    if secs >= 3600 {
        let hours = secs / 3600;
        let minutes = (secs % 3600) / 60;
        let seconds = secs % 60;
        format!("{:02}:{:02}:{:02}", hours, minutes, seconds)
    } else if secs >= 60 {
        let minutes = secs / 60;
        let seconds = secs % 60;
        format!("{:02}:{:02}", minutes, seconds)
    } else if secs == 0 || duration == Duration::MAX {
        "--:--".to_string()
    } else {
        format!("00:{:02}", secs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_size() {
        assert_eq!(format_size(0), "0.0 B");
        assert_eq!(format_size(1024), "1.0 KiB");
        assert_eq!(format_size(1024 * 1024), "1.0 MiB");
        assert_eq!(format_size(1536), "1.5 KiB");
    }

    #[test]
    fn test_format_speed() {
        assert_eq!(format_speed(0.0), "0.00 B/s");
        assert_eq!(format_speed(1024.0), "1.00 KiB/s");
        assert_eq!(format_speed(1024.0 * 1024.0), "1.00 MiB/s");
    }

    #[test]
    fn test_format_eta() {
        assert_eq!(format_eta(Duration::from_secs(0)), "--:--");
        assert_eq!(format_eta(Duration::from_secs(30)), "00:30");
        assert_eq!(format_eta(Duration::from_secs(90)), "01:30");
        assert_eq!(format_eta(Duration::from_secs(3661)), "01:01:01");
        assert_eq!(format_eta(Duration::MAX), "--:--");
    }

    #[test]
    fn test_download_progress_bar() {
        let bar = DownloadProgressBar::new("test-package", 1000);
        
        assert_eq!(bar.state().total(), 1000);
        assert_eq!(bar.state().downloaded(), 0);
        
        bar.update(500);
        assert_eq!(bar.state().downloaded(), 500);
        assert_eq!(bar.state().progress(), 50);
        
        bar.update(500);
        assert!(bar.state().is_complete());
    }
}
