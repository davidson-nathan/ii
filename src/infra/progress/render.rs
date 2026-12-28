//! Pacman-Style Progress System
//!
//! Progress system with pacman-style alignment and configurable theming.
//! Supports hybrid progress bars (aggregate + individual), real-time speed,
//! and accurate ETA estimation.

use std::fmt;

use crate::cli::theme::ThemeConfig;

pub(crate) fn stage_bar(filled: usize, width: usize) -> String {
    let (active, rest) =
        if crate::cli::output::current_style() == crate::cli::output::OutputStyle::Polished {
            ("━", "·")
        } else {
            ("#", "-")
        };
    format!(
        "{}{}",
        active.repeat(filled.min(width)),
        rest.repeat(width.saturating_sub(filled))
    )
}

/// Progress bar style
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BarStyle {
    #[default]
    Pacman,
    Classic,
    Minimal,
}

/// Configuration for progress bars
#[derive(Debug, Clone)]
pub struct ProgressConfig {
    pub bar_style: BarStyle,
    pub bar_length: usize,
    pub bar_fill: char,
    pub bar_empty: char,
    pub show_speed: bool,
    pub show_eta: bool,
    pub use_colors: bool,
    pub theme: ThemeConfig,
}

impl Default for ProgressConfig {
    fn default() -> Self {
        Self {
            bar_style: BarStyle::default(),
            bar_length: 40,
            bar_fill: '#',
            bar_empty: '-',
            show_speed: true,
            show_eta: true,
            use_colors: ThemeConfig::should_use_colors(),
            theme: ThemeConfig::default_theme(),
        }
    }
}

impl ProgressConfig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bar_style(mut self, style: BarStyle) -> Self {
        self.bar_style = style;
        self
    }

    pub fn bar_length(mut self, length: usize) -> Self {
        self.bar_length = length;
        self
    }

    pub fn bar_chars(mut self, fill: char, empty: char) -> Self {
        self.bar_fill = fill;
        self.bar_empty = empty;
        self
    }

    pub fn show_speed(mut self, show: bool) -> Self {
        self.show_speed = show;
        self
    }

    pub fn show_eta(mut self, show: bool) -> Self {
        self.show_eta = show;
        self
    }

    pub fn use_colors(mut self, use_colors: bool) -> Self {
        self.use_colors = use_colors;
        self
    }

    pub fn theme(mut self, theme: ThemeConfig) -> Self {
        self.theme = theme;
        self
    }
}

/// Single download progress with pacman-style formatting
#[derive(Debug)]
pub struct PacmanProgress {
    name: String,
    downloaded: u64,
    total: u64,
    speed: u64, // bytes per second
    config: ProgressConfig,
}

impl PacmanProgress {
    pub fn new(name: impl Into<String>, total: u64) -> Self {
        Self {
            name: name.into(),
            downloaded: 0,
            total,
            speed: 0,
            config: ProgressConfig::default(),
        }
    }

    pub fn with_config(mut self, config: ProgressConfig) -> Self {
        self.config = config;
        self
    }

    pub fn update(&mut self, downloaded: u64, speed: u64) {
        self.downloaded = downloaded;
        self.speed = speed;
    }

    pub fn finish(&mut self) {
        self.downloaded = self.total;
    }

    /// Format bytes as human-readable size
    fn format_size(bytes: u64) -> String {
        const KB: u64 = 1024;
        const MB: u64 = KB * 1024;
        const GB: u64 = MB * 1024;

        if bytes >= GB {
            format!("{:.2} GiB", bytes as f64 / GB as f64)
        } else if bytes >= MB {
            format!("{:.1} MiB", bytes as f64 / MB as f64)
        } else if bytes >= KB {
            format!("{:.1} KiB", bytes as f64 / KB as f64)
        } else {
            format!("{} B", bytes)
        }
    }

    /// Format speed as human-readable
    fn format_speed(bytes_per_sec: u64) -> String {
        format!("{}/s", Self::format_size(bytes_per_sec))
    }

    /// Format ETA as MM:SS
    fn format_eta(seconds: u64) -> String {
        if seconds == 0 || seconds > 3600 * 24 {
            return "--:--".to_string();
        }
        let mins = seconds / 60;
        let secs = seconds % 60;
        format!("{:02}:{:02}", mins, secs)
    }

    fn style(&self, text: &str, color: &str, bold: bool) -> String {
        self.config
            .theme
            .style_text(text, color, bold, false, self.config.use_colors)
    }

    /// Format a single progress line in pacman style
    /// Format: name size speed time [bar] percent
    pub fn format_line(&self) -> String {
        let percent = if self.total > 0 {
            ((self.downloaded as f64 / self.total as f64) * 100.0) as u8
        } else {
            0
        };

        // Fixed-width name column (25 chars, left-aligned)
        let name = format!(
            "{:<25}",
            if self.name.len() > 25 {
                &self.name[..25]
            } else {
                &self.name
            }
        );

        // Size
        let size = Self::format_size(self.downloaded);

        // Speed
        let speed = if self.config.show_speed && self.speed > 0 {
            Self::format_speed(self.speed)
        } else {
            String::new()
        };

        // ETA
        let eta = if self.config.show_eta && self.speed > 0 {
            let remaining = self.total.saturating_sub(self.downloaded);
            let seconds = remaining / self.speed.max(1);
            Self::format_eta(seconds)
        } else {
            "--:--".to_string()
        };

        // Progress bar
        let filled = if self.total > 0 {
            (self.config.bar_length as f64 * (percent as f64 / 100.0)) as usize
        } else {
            0
        };
        let empty = self.config.bar_length.saturating_sub(filled);
        let bar = format!(
            "[{}{}]",
            self.config.bar_fill.to_string().repeat(filled),
            self.config.bar_empty.to_string().repeat(empty)
        );

        // Build the line
        let mut line = format!("{} {:>10}", name, size);

        if self.config.show_speed {
            line.push_str(&format!(" {:>12}", speed));
        }

        if self.config.show_eta {
            let eta_formatted = format!("{:>5}", eta);
            line.push(' ');
            line.push_str(&self.style(&eta_formatted, self.config.theme.dimmed, false));
        }

        line.push_str(&format!(" {} {:>3}%", bar, percent));

        if self.config.use_colors {
            self.style(&line, self.config.theme.progress, false)
        } else {
            line
        }
    }
}

impl fmt::Display for PacmanProgress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_line())
    }
}

/// Hybrid progress bar showing aggregate + individual downloads
#[derive(Debug)]
pub struct HybridProgress {
    downloads: Vec<PacmanProgress>,
    config: ProgressConfig,
    total_size: u64,
}

impl HybridProgress {
    pub fn new() -> Self {
        Self {
            downloads: Vec::new(),
            config: ProgressConfig::default(),
            total_size: 0,
        }
    }

    pub fn with_config(mut self, config: ProgressConfig) -> Self {
        self.config = config;
        self
    }

    pub fn with_theme(mut self, theme: ThemeConfig) -> Self {
        self.config.theme = theme;
        self
    }

    pub fn add_download(&mut self, name: impl Into<String>, size: u64) -> usize {
        let progress = PacmanProgress::new(name, size).with_config(self.config.clone());
        self.downloads.push(progress);
        self.total_size += size;
        self.downloads.len() - 1
    }

    pub fn update(&mut self, index: usize, downloaded: u64, speed: u64) {
        if let Some(progress) = self.downloads.get_mut(index) {
            progress.update(downloaded, speed);
        }
    }

    pub fn finish(&mut self, index: usize) {
        if let Some(progress) = self.downloads.get_mut(index) {
            progress.finish();
        }
    }

    pub fn fail(&mut self, index: usize, _error: &str) {
        if let Some(progress) = self.downloads.get_mut(index) {
            // Mark as failed - could add error state
            progress.finish();
        }
    }

    /// Calculate total speed across all downloads
    pub fn total_speed(&self) -> u64 {
        self.downloads.iter().map(|d| d.speed).sum()
    }

    /// Calculate total progress percentage
    pub fn total_percent(&self) -> u8 {
        if self.total_size == 0 {
            return 0;
        }
        let total_downloaded: u64 = self.downloads.iter().map(|d| d.downloaded).sum();
        ((total_downloaded as f64 / self.total_size as f64) * 100.0) as u8
    }

    /// Render aggregate progress line
    pub fn render_aggregate(&self) -> String {
        let total_downloaded: u64 = self.downloads.iter().map(|d| d.downloaded).sum();
        let speed = self.total_speed();

        let percent = self.total_percent();

        // Fixed-width label
        let label = format!("{:<25}", "Total");

        // Size
        let size = PacmanProgress::format_size(total_downloaded);

        // Speed
        let speed_str = if self.config.show_speed && speed > 0 {
            PacmanProgress::format_speed(speed)
        } else {
            String::new()
        };

        // ETA
        let eta = if self.config.show_eta && speed > 0 {
            let remaining = self.total_size.saturating_sub(total_downloaded);
            let seconds = remaining / speed.max(1);
            PacmanProgress::format_eta(seconds)
        } else {
            "--:--".to_string()
        };

        // Progress bar
        let filled = if self.total_size > 0 {
            (self.config.bar_length as f64 * (percent as f64 / 100.0)) as usize
        } else {
            0
        };
        let empty = self.config.bar_length.saturating_sub(filled);
        let bar = format!(
            "[{}{}]",
            self.config.bar_fill.to_string().repeat(filled),
            self.config.bar_empty.to_string().repeat(empty)
        );

        // Build the line
        let mut line = format!("{} {:>10}", label, size);

        if self.config.show_speed {
            line.push_str(&format!(" {:>12}", speed_str));
        }

        if self.config.show_eta {
            line.push_str(&format!(" {:>5}", eta));
        }

        line.push_str(&format!(" {} {:>3}%", bar, percent));

        if self.config.use_colors {
            self.config
                .theme
                .style_text(&line, self.config.theme.progress, true, false, true)
        } else {
            line
        }
    }

    /// Render all progress bars (aggregate + individual)
    pub fn render(&self) -> String {
        let mut output = String::new();

        // Aggregate line
        output.push_str(&self.render_aggregate());
        output.push('\n');

        // Individual download lines
        for progress in &self.downloads {
            output.push_str(&progress.format_line());
            output.push('\n');
        }

        output
    }

    /// Format a themed spinner line for long-running stages.
    pub fn spinner_line(&self, frame: char, message: &str) -> String {
        let line = format!("{} {}", frame, message);
        if self.config.use_colors {
            self.config
                .theme
                .style_text(&line, self.config.theme.primary, true, false, true)
        } else {
            line
        }
    }
}

impl Default for HybridProgress {
    fn default() -> Self {
        Self::new()
    }
}

/// Check if stdout is a TTY
pub fn is_tty() -> bool {
    use std::io::IsTerminal;
    std::io::stdout().is_terminal()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pacman_progress_format() {
        let progress = PacmanProgress::new("core/linux", 10_000_000)
            .with_config(ProgressConfig::default().use_colors(false));

        let line = progress.format_line();
        assert!(line.contains("core/linux"));
        assert!(line.contains("0%"));
    }

    #[test]
    fn test_pacman_progress_update() {
        let mut progress = PacmanProgress::new("vim", 1_000_000);
        progress.update(500_000, 100_000);

        let line = progress.format_line();
        assert!(line.contains("50%"));
    }

    #[test]
    fn test_hybrid_progress() {
        let mut progress =
            HybridProgress::new().with_config(ProgressConfig::default().use_colors(false));

        progress.add_download("vim", 1_000_000);
        progress.add_download("curl", 500_000);

        progress.update(0, 500_000, 100_000);
        progress.update(1, 250_000, 50_000);

        let output = progress.render();
        assert!(output.contains("Total"));
        assert!(output.contains("vim"));
        assert!(output.contains("curl"));
    }

    #[test]
    fn test_hybrid_progress_with_theme() {
        let mut progress = HybridProgress::new()
            .with_config(ProgressConfig::default().use_colors(true))
            .with_theme(ThemeConfig::dark_theme());
        progress.add_download("vim", 1_000_000);
        progress.update(0, 100_000, 25_000);

        let output = progress.render();
        assert!(output.contains("\x1b["));
        assert!(output.contains("vim"));
    }

    #[test]
    fn test_progress_config() {
        let config = ProgressConfig::new()
            .bar_style(BarStyle::Pacman)
            .bar_length(50)
            .bar_chars('=', '-')
            .show_speed(true)
            .show_eta(true)
            .use_colors(false)
            .theme(ThemeConfig::light_theme());

        assert_eq!(config.bar_length, 50);
        assert_eq!(config.bar_fill, '=');
        assert_eq!(config.bar_empty, '-');
        assert!(!config.use_colors);
        assert_eq!(config.theme.name, crate::cli::theme::ThemeName::Light);
    }

    #[test]
    fn test_spinner_line() {
        let progress = HybridProgress::new()
            .with_config(ProgressConfig::default().use_colors(true))
            .with_theme(ThemeConfig::default_theme());
        let line = progress.spinner_line('/', "Downloading metadata");
        assert!(line.contains("Downloading metadata"));
        assert!(line.contains("\x1b["));
    }
}

/// Format a progress line using the active output style.
pub fn download_line(
    name: &str,
    downloaded: u64,
    total: u64,
    speed: Option<&str>,
    eta: Option<&str>,
    polished: bool,
    terminal_width: usize,
) -> String {
    let percent = if total > 0 {
        ((downloaded.min(total) as f64 / total as f64) * 100.0) as u8
    } else {
        0
    };

    // Fixed-width name column (25 chars)
    let name_display: String = name.chars().take(25).collect();

    // Size
    let size = format_size(downloaded);

    // Progress bar (40 chars)
    let bar_len = terminal_width.saturating_sub(65).clamp(4, 40);
    let filled = if total > 0 {
        (bar_len as f64 * (percent as f64 / 100.0)) as usize
    } else {
        0
    };
    let filled = filled.min(bar_len);
    let empty = bar_len - filled;
    let bar = if polished {
        format!("{}{}", "━".repeat(filled), "·".repeat(empty))
    } else {
        format!("[{}{}]", "#".repeat(filled), "-".repeat(empty))
    };

    // Build the line
    let mut line = format!("{:<25} {:>10}", name_display, size);

    if let Some(s) = speed {
        line.push_str(&format!(" {:>12}", s));
    }

    if let Some(e) = eta {
        line.push_str(&format!(" {:>5}", e));
    }

    line.push_str(&format!(" {} {:>3}%", bar, percent));

    line
}

/// Format bytes as human-readable size
fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.2} GiB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MiB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KiB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

/// Render a bounded stage bar with the current output style.
pub fn stage_line(
    step: usize,
    total: usize,
    stage: &str,
    percent: u8,
    label_width: usize,
) -> String {
    const WIDTH: usize = 39;
    let bounded = percent.min(100);
    let filled = (WIDTH * bounded as usize) / 100;
    let bar = stage_bar(filled, WIDTH);
    format!(
        "[{}/{}] {:<width$} [{}] {:>3}%",
        step,
        total,
        stage,
        bar,
        bounded,
        width = label_width
    )
}

/// Render an AppImage stage with its existing prefix.
pub fn appimage_stage_line(stage: &str, percent: u8) -> String {
    const WIDTH: usize = 39;
    let filled = (WIDTH * percent as usize) / 100;
    let bar = stage_bar(filled, WIDTH);
    format!(":: {:<24} [{}] {:>3}%", stage, bar, percent)
}

/// Render the compact cross-install stage display.
pub fn compact_stage_line(step: usize, total: usize, stage: &str, percent: u8) -> String {
    format!("({}/{}) {}... {}%", step, total, stage, percent)
}

#[cfg(test)]
mod output_compatibility_tests {
    use super::*;

    #[test]
    fn download_lines_keep_existing_plain_and_polished_formats() {
        let plain = download_line("pkg", 512, 1024, Some("1 KiB/s"), Some("00:01"), false, 69);
        assert_eq!(
            plain,
            format!(
                "{:<25} {:>10} {:>12} {:>5} [##--]  50%",
                "pkg", "512 B", "1 KiB/s", "00:01"
            )
        );
        let polished = download_line("pkg", 512, 1024, None, None, true, 69);
        assert_eq!(polished, format!("{:<25} {:>10} ━━··  50%", "pkg", "512 B"));
    }

    #[test]
    fn stage_lines_preserve_label_width_and_bound_percentage() {
        let line = stage_line(1, 2, "Install", 120, 16);
        assert!(line.starts_with("[1/2] Install          ["));
        assert!(line.ends_with(" 100%"));
        assert_eq!(
            compact_stage_line(1, 2, "Download", 50),
            "(1/2) Download... 50%"
        );
    }
}
