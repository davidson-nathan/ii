//! Terminal output formatter for professional display
//!
//! Provides formatting utilities for consistent terminal output with
//! proper alignment, colors, and human-readable formatting.

use std::time::Duration;

/// Terminal output formatter
pub struct TerminalFormatter {
    width: usize,
    use_colors: bool,
}

impl TerminalFormatter {
    /// Create a new terminal formatter
    pub fn new() -> Self {
        Self {
            width: 80,
            use_colors: true,
        }
    }

    /// Create with custom terminal width
    pub fn with_width(width: usize) -> Self {
        let mut formatter = Self::new();
        formatter.width = width;
        formatter
    }

    /// Create with color support
    pub fn with_colors(use_colors: bool) -> Self {
        let mut formatter = Self::new();
        formatter.use_colors = use_colors;
        formatter
    }

    /// Set the terminal width
    pub fn set_width(&mut self, width: usize) {
        self.width = width;
    }

    /// Enable or disable colors
    pub fn set_colors(&mut self, use_colors: bool) {
        self.use_colors = use_colors;
    }

    /// Format a download progress line
    ///
    /// Example output:
    /// `firefox-128.0-1-x86_64              85.2 MiB  4.21 MiB/s 00:20 [████████████] 100%`
    pub fn format_download_line(
        &self,
        name: &str,
        downloaded: u64,
        total: u64,
        speed: f64,
        eta: Duration,
        progress: u8,
    ) -> String {
        // Format components
        let name_str = self.format_package_name(name);
        let size_str = format_size(downloaded);
        let total_str = format_size(total);
        let speed_str = format_speed(speed);
        let eta_str = format_eta(eta);

        // Format progress bar
        let bar_width = 40;
        let filled = (progress as f64 / 100.0 * bar_width as f64) as usize;
        let filled = filled.min(bar_width);
        let bar = "█".repeat(filled) + &" ".repeat(bar_width - filled);

        if self.use_colors {
            format!(
                "{} {:>15} {:>15} {:>8} {} [{}{}{}] {}{}{}%",
                name_str,
                size_str,
                total_str,
                speed_str,
                eta_str,
                crate::infra::ansi::Color::Cyan.escape_code(),
                bar,
                crate::infra::ansi::Color::Blue.escape_code(),
                crate::infra::ansi::Color::Green.escape_code(),
                crate::infra::ansi::BOLD,
                progress,
            )
        } else {
            format!(
                "{} {:>15} {:>15} {:>8} {} [{}] {}%",
                name_str, size_str, total_str, speed_str, eta_str, bar, progress
            )
        }
    }

    /// Format a package name with proper alignment
    pub fn format_package_name(&self, name: &str) -> String {
        // Truncate if too long
        let max_name_len = 45;
        if name.len() > max_name_len {
            format!("{}...", &name[..max_name_len - 3])
        } else {
            name.to_string()
        }
    }

    /// Format a stage header
    pub fn format_stage_header(&self, stage: &str) -> String {
        if self.use_colors {
            format!(
                "{} {}{}{}",
                crate::infra::ansi::Color::LightCyan.escape_code(),
                crate::infra::ansi::BOLD,
                stage,
                crate::infra::ansi::RESET
            )
        } else {
            stage.to_string()
        }
    }

    /// Format a package list header
    pub fn format_package_list_header(&self, count: usize) -> String {
        if self.use_colors {
            format!(
                "{}Packages ({}){}",
                crate::infra::ansi::Color::LightCyan.escape_code(),
                count,
                crate::infra::ansi::Color::Reset.escape_code()
            )
        } else {
            format!("Packages ({})", count)
        }
    }

    /// Format a package list item
    pub fn format_package_item(&self, name: &str, version: &str) -> String {
        format!("{}-{}", name, version)
    }

    /// Format size summary
    pub fn format_size_summary(
        &self,
        total_download: u64,
        total_installed: u64,
        net_upgrade: i64,
    ) -> String {
        if self.use_colors {
            format!(
                "{}Total Download Size: {:>15}{}\n{}Total Installed Size: {:>15}{}\n{}Net Upgrade Size: {:>15}{}",
                crate::infra::ansi::Color::Yellow.escape_code(),
                format_size(total_download),
                crate::infra::ansi::Color::Reset.escape_code(),
                crate::infra::ansi::Color::Yellow.escape_code(),
                format_size(total_installed),
                crate::infra::ansi::Color::Reset.escape_code(),
                crate::infra::ansi::Color::Yellow.escape_code(),
                if net_upgrade >= 0 {
                    format!("+{}", format_size(net_upgrade as u64))
                } else {
                    format!("-{}", format_size((-net_upgrade) as u64))
                },
                crate::infra::ansi::Color::Reset.escape_code(),
            )
        } else {
            format!(
                "Total Download Size: {:>15}\nTotal Installed Size: {:>15}\nNet Upgrade Size: {:>15}",
                format_size(total_download),
                format_size(total_installed),
                if net_upgrade >= 0 {
                    format!("+{}", format_size(net_upgrade as u64))
                } else {
                    format!("-{}", format_size((-net_upgrade) as u64))
                }
            )
        }
    }

    /// Format a success message
    pub fn format_success(&self, message: &str) -> String {
        if self.use_colors {
            format!(
                "{}{}success:{} {}",
                crate::infra::ansi::BOLD,
                crate::infra::ansi::Color::Green.escape_code(),
                crate::infra::ansi::Color::Reset.escape_code(),
                message
            )
        } else {
            format!("success: {}", message)
        }
    }

    /// Format a removed message (for package removal operations)
    pub fn format_removed(&self, message: &str) -> String {
        if self.use_colors {
            format!(
                "{}{}removed:{} {}",
                crate::infra::ansi::BOLD,
                crate::infra::ansi::Color::Yellow.escape_code(),
                crate::infra::ansi::Color::Reset.escape_code(),
                message
            )
        } else {
            format!("removed: {}", message)
        }
    }

    /// Format an error message
    pub fn format_error(&self, message: &str) -> String {
        if self.use_colors {
            format!(
                "{}{}error:{} {}",
                crate::infra::ansi::BOLD,
                crate::infra::ansi::Color::Red.escape_code(),
                crate::infra::ansi::Color::Reset.escape_code(),
                message
            )
        } else {
            format!("error: {}", message)
        }
    }

    /// Format a warning message
    pub fn format_warning(&self, message: &str) -> String {
        if self.use_colors {
            format!(
                "{}{}warning:{} {}",
                crate::infra::ansi::BOLD,
                crate::infra::ansi::Color::Yellow.escape_code(),
                crate::infra::ansi::Color::Reset.escape_code(),
                message
            )
        } else {
            format!("warning: {}", message)
        }
    }

    /// Format an info message
    pub fn format_info(&self, message: &str) -> String {
        if self.use_colors {
            format!(
                "{}{}::{} {}",
                crate::infra::ansi::BOLD,
                crate::infra::ansi::Color::LightCyan.escape_code(),
                crate::infra::ansi::Color::Reset.escape_code(),
                message
            )
        } else {
            format!(":: {}", message)
        }
    }

    /// Format a prompt
    pub fn format_prompt(&self, message: &str) -> String {
        if self.use_colors {
            format!(
                "{}{}{}{} [Y/n] ",
                crate::infra::ansi::Color::Green.escape_code(),
                crate::infra::ansi::BOLD,
                message,
                crate::infra::ansi::RESET
            )
        } else {
            format!("{} [Y/n] ", message)
        }
    }

    /// Format a separator line
    pub fn format_separator(&self) -> String {
        "─".repeat(self.width)
    }

    /// Format a title with underline
    pub fn format_title(&self, title: &str) -> String {
        if self.use_colors {
            format!(
                "{}{}{}\n{}",
                crate::infra::ansi::BOLD,
                title,
                crate::infra::ansi::RESET,
                "─".repeat(title.len())
            )
        } else {
            format!("{}\n{}", title, "─".repeat(title.len()))
        }
    }
}

impl Default for TerminalFormatter {
    fn default() -> Self {
        Self::new()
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

    format!("{:.1} {}", size, UNITS[unit_idx])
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

    format!("{:.2} {}", speed, UNITS[unit_idx])
}

/// Format duration as MM:SS or HH:MM:SS
pub fn format_eta(duration: Duration) -> String {
    if duration == Duration::MAX {
        return "--:--".to_string();
    }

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
    } else if secs == 0 {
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
    fn test_terminal_formatter() {
        let formatter = TerminalFormatter::new();

        let line = formatter.format_download_line(
            "test-package-1.0-1-x86_64",
            1024 * 1024,
            2 * 1024 * 1024,
            1024.0 * 1024.0,
            Duration::from_secs(60),
            50,
        );

        assert!(line.contains("test-package"));
        assert!(line.contains("1.0 MiB"));
        assert!(line.contains("2.0 MiB"));
        assert!(line.contains("50%"));
    }
}
