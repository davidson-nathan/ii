//! CLI Theme and Styling
//!
//! Handles colors and symbols for output. No emojis used.
//! Supports multiple themes: Default, Dark, Light, Monochrome.

use colored::Colorize;
use std::env;

/// Theme name enum
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ThemeName {
    #[default]
    Default,
    Dark,
    Light,
    Monochrome,
}

impl std::str::FromStr for ThemeName {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "default" => Ok(ThemeName::Default),
            "dark" => Ok(ThemeName::Dark),
            "light" => Ok(ThemeName::Light),
            "monochrome" | "mono" => Ok(ThemeName::Monochrome),
            _ => Err(format!("Unknown theme: {}", s)),
        }
    }
}

impl std::fmt::Display for ThemeName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ThemeName::Default => write!(f, "default"),
            ThemeName::Dark => write!(f, "dark"),
            ThemeName::Light => write!(f, "light"),
            ThemeName::Monochrome => write!(f, "monochrome"),
        }
    }
}

/// Color support level
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorSupport {
    None,
    Basic,
    Color256,
    TrueColor,
}

/// Theme configuration with all color fields
#[derive(Debug, Clone)]
pub struct ThemeConfig {
    pub name: ThemeName,
    pub primary: &'static str,
    pub secondary: &'static str,
    pub success: &'static str,
    pub error: &'static str,
    pub warning: &'static str,
    pub info: &'static str,
    pub highlight: &'static str,
    pub dimmed: &'static str,
}

impl ThemeConfig {
    /// Create default theme (cyan/green)
    pub fn default_theme() -> Self {
        Self {
            name: ThemeName::Default,
            primary: "cyan",
            secondary: "blue",
            success: "green",
            error: "red",
            warning: "yellow",
            info: "cyan",
            highlight: "white",
            dimmed: "bright black",
        }
    }

    /// Create dark theme (purple/blue tones)
    pub fn dark_theme() -> Self {
        Self {
            name: ThemeName::Dark,
            primary: "magenta",
            secondary: "blue",
            success: "green",
            error: "red",
            warning: "yellow",
            info: "magenta",
            highlight: "white",
            dimmed: "bright black",
        }
    }

    /// Create light theme (bright colors)
    pub fn light_theme() -> Self {
        Self {
            name: ThemeName::Light,
            primary: "blue",
            secondary: "cyan",
            success: "green",
            error: "red",
            warning: "yellow",
            info: "blue",
            highlight: "black",
            dimmed: "bright black",
        }
    }

    /// Create monochrome theme (no colors)
    pub fn monochrome_theme() -> Self {
        Self {
            name: ThemeName::Monochrome,
            primary: "white",
            secondary: "white",
            success: "white",
            error: "white",
            warning: "white",
            info: "white",
            highlight: "white",
            dimmed: "bright black",
        }
    }

    /// Load theme by name
    pub fn load(name: ThemeName) -> Self {
        match name {
            ThemeName::Default => Self::default_theme(),
            ThemeName::Dark => Self::dark_theme(),
            ThemeName::Light => Self::light_theme(),
            ThemeName::Monochrome => Self::monochrome_theme(),
        }
    }

    /// Load theme from environment variable II_THEME
    pub fn from_env() -> Self {
        env::var("II_THEME")
            .ok()
            .and_then(|s| s.parse::<ThemeName>().ok())
            .map(Self::load)
            .unwrap_or_default()
    }

    /// Detect terminal color support
    pub fn detect_color_support() -> ColorSupport {
        // Check NO_COLOR environment variable
        if env::var("NO_COLOR").is_ok() {
            return ColorSupport::None;
        }

        // Check COLORTERM for true color support
        if let Ok(colorterm) = env::var("COLORTERM") {
            if colorterm == "truecolor" || colorterm == "24bit" {
                return ColorSupport::TrueColor;
            }
        }

        // Check TERM for 256 color support
        if let Ok(term) = env::var("TERM") {
            if term.contains("256color") {
                return ColorSupport::Color256;
            }
            if term.contains("xterm") || term.contains("screen") {
                return ColorSupport::Basic;
            }
        }

        ColorSupport::Basic
    }

    /// Check if colors should be used
    pub fn should_use_colors() -> bool {
        Self::detect_color_support() != ColorSupport::None
    }
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self::default_theme()
    }
}

/// Theme helper functions for styling output
pub struct Theme;

impl Theme {
    /// Error message (no emoji)
    pub fn error(msg: &str) -> String {
        format!("{} {}", "error:".red().bold(), msg)
    }

    /// Success message (no emoji)
    pub fn success(msg: &str) -> String {
        format!("{} {}", "success:".green().bold(), msg)
    }

    /// Warning message (no emoji)
    pub fn warning(msg: &str) -> String {
        format!("{} {}", "warning:".yellow().bold(), msg)
    }

    /// Info message (no emoji)
    pub fn info(msg: &str) -> String {
        format!("{} {}", "info:".blue().bold(), msg)
    }

    /// Section header with :: prefix (pacman-style)
    pub fn header(msg: &str) -> String {
        format!("{} {}", "::".cyan().bold(), msg)
    }

    /// Step indicator [x/y]
    pub fn step(step: usize, total: usize, msg: &str) -> String {
        format!("[{}/{}] {}", step, total, msg.bold())
    }

    /// Package name styling
    pub fn package(name: &str) -> String {
        name.cyan().to_string()
    }

    /// Version styling
    pub fn version(ver: &str) -> String {
        ver.dimmed().to_string()
    }

    /// Key (label) styling
    pub fn key(key: &str) -> String {
        key.bold().to_string()
    }

    /// Value styling
    pub fn value(val: &str) -> String {
        val.white().to_string()
    }

    /// URL styling
    pub fn url(url: &str) -> String {
        url.underline().to_string()
    }

    /// Highlight text
    pub fn highlight(text: &str) -> String {
        text.bold().to_string()
    }

    /// Dim text
    pub fn dim(text: &str) -> String {
        text.dimmed().to_string()
    }

    /// Format size with appropriate unit
    pub fn size(bytes: u64) -> String {
        const KB: u64 = 1024;
        const MB: u64 = KB * 1024;
        const GB: u64 = MB * 1024;

        let size_str = if bytes >= GB {
            format!("{:.2} GiB", bytes as f64 / GB as f64)
        } else if bytes >= MB {
            format!("{:.1} MiB", bytes as f64 / MB as f64)
        } else if bytes >= KB {
            format!("{:.1} KiB", bytes as f64 / KB as f64)
        } else {
            format!("{} B", bytes)
        };

        size_str.dimmed().to_string()
    }

    /// Format a progress percentage
    pub fn percent(value: u8) -> String {
        format!("{}%", value).bold().to_string()
    }

    /// Format a download speed
    pub fn speed(bytes_per_sec: u64) -> String {
        format!("{}/s", Self::size(bytes_per_sec))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_theme_name_from_str() {
        assert_eq!("default".parse::<ThemeName>(), Ok(ThemeName::Default));
        assert_eq!("dark".parse::<ThemeName>(), Ok(ThemeName::Dark));
        assert_eq!("light".parse::<ThemeName>(), Ok(ThemeName::Light));
        assert_eq!("monochrome".parse::<ThemeName>(), Ok(ThemeName::Monochrome));
        assert_eq!("mono".parse::<ThemeName>(), Ok(ThemeName::Monochrome));
    }

    #[test]
    fn test_theme_name_display() {
        assert_eq!(ThemeName::Default.to_string(), "default");
        assert_eq!(ThemeName::Dark.to_string(), "dark");
        assert_eq!(ThemeName::Light.to_string(), "light");
        assert_eq!(ThemeName::Monochrome.to_string(), "monochrome");
    }

    #[test]
    fn test_theme_config_load() {
        let default = ThemeConfig::load(ThemeName::Default);
        assert_eq!(default.name, ThemeName::Default);

        let dark = ThemeConfig::load(ThemeName::Dark);
        assert_eq!(dark.name, ThemeName::Dark);
    }

    #[test]
    fn test_theme_error() {
        let msg = Theme::error("something failed");
        assert!(msg.contains("error:"));
        assert!(msg.contains("something failed"));
    }

    #[test]
    fn test_theme_success() {
        let msg = Theme::success("it worked");
        assert!(msg.contains("success:"));
        assert!(msg.contains("it worked"));
    }

    #[test]
    fn test_theme_warning() {
        let msg = Theme::warning("be careful");
        assert!(msg.contains("warning:"));
        assert!(msg.contains("be careful"));
    }

    #[test]
    fn test_theme_header() {
        let msg = Theme::header("Synchronizing package databases...");
        assert!(msg.contains("::"));
        assert!(msg.contains("Synchronizing"));
    }

    #[test]
    fn test_theme_size() {
        let size = Theme::size(1024);
        assert!(size.contains("KiB"));

        let size = Theme::size(1024 * 1024);
        assert!(size.contains("MiB"));

        let size = Theme::size(1024 * 1024 * 1024);
        assert!(size.contains("GiB"));
    }

    #[test]
    fn test_detect_color_support() {
        // This test just verifies the function doesn't panic
        let _ = ThemeConfig::detect_color_support();
    }

    #[test]
    fn test_should_use_colors() {
        // This test just verifies the function doesn't panic
        let _ = ThemeConfig::should_use_colors();
    }
}
