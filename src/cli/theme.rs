//! CLI Theme and Styling
//!
//! Handles colors and symbols for output. No emojis used.
//! Supports multiple themes: Default, Dark, Light, Monochrome.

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

/// Theme configuration with all color and style fields
#[derive(Debug, Clone, Copy)]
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
    pub progress: &'static str,
    pub table_header: &'static str,
    pub package: &'static str,
    pub version: &'static str,
    pub bold_labels: bool,
    pub bold_headers: bool,
    pub bold_highlight: bool,
    pub underline_urls: bool,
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
            progress: "cyan",
            table_header: "cyan",
            package: "cyan",
            version: "bright black",
            bold_labels: true,
            bold_headers: true,
            bold_highlight: true,
            underline_urls: true,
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
            highlight: "bright white",
            dimmed: "bright black",
            progress: "magenta",
            table_header: "blue",
            package: "blue",
            version: "bright black",
            bold_labels: true,
            bold_headers: true,
            bold_highlight: true,
            underline_urls: true,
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
            progress: "blue",
            table_header: "blue",
            package: "magenta",
            version: "bright black",
            bold_labels: true,
            bold_headers: true,
            bold_highlight: true,
            underline_urls: true,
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
            dimmed: "white",
            progress: "white",
            table_header: "white",
            package: "white",
            version: "white",
            bold_labels: true,
            bold_headers: true,
            bold_highlight: true,
            underline_urls: true,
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
        Self::detect_color_support_with(|key| env::var(key).ok())
    }

    fn detect_color_support_with<F>(lookup: F) -> ColorSupport
    where
        F: Fn(&str) -> Option<String>,
    {
        if lookup("NO_COLOR").is_some() {
            return ColorSupport::None;
        }

        if let Some(colorterm) = lookup("COLORTERM") {
            let lowered = colorterm.to_lowercase();
            if lowered.contains("truecolor") || lowered.contains("24bit") {
                return ColorSupport::TrueColor;
            }
        }

        if let Some(term) = lookup("TERM") {
            let lowered = term.to_lowercase();
            if lowered == "dumb" {
                return ColorSupport::None;
            }
            if lowered.contains("256color") {
                return ColorSupport::Color256;
            }
            if lowered.contains("xterm")
                || lowered.contains("screen")
                || lowered.contains("tmux")
                || lowered.contains("linux")
            {
                return ColorSupport::Basic;
            }
        }

        ColorSupport::Basic
    }

    /// Check if colors should be used
    pub fn should_use_colors() -> bool {
        Self::detect_color_support() != ColorSupport::None
    }

    pub fn is_monochrome(&self) -> bool {
        self.name == ThemeName::Monochrome
    }

    /// Apply ANSI styles to text. In monochrome mode, style is kept but color is omitted.
    pub fn style_text(
        &self,
        text: &str,
        color: &str,
        bold: bool,
        underline: bool,
        use_ansi: bool,
    ) -> String {
        if !use_ansi {
            return text.to_string();
        }

        let mut codes = Vec::with_capacity(3);
        if bold {
            codes.push("1");
        }
        if underline {
            codes.push("4");
        }
        if !self.is_monochrome() {
            if let Some(color_code) = Self::ansi_color_code(color) {
                codes.push(color_code);
            }
        }

        if codes.is_empty() {
            return text.to_string();
        }

        format!("\x1b[{}m{}\x1b[0m", codes.join(";"), text)
    }

    fn ansi_color_code(name: &str) -> Option<&'static str> {
        match name {
            "black" => Some("30"),
            "red" => Some("31"),
            "green" => Some("32"),
            "yellow" => Some("33"),
            "blue" => Some("34"),
            "magenta" => Some("35"),
            "cyan" => Some("36"),
            "white" => Some("37"),
            "bright black" => Some("90"),
            "bright red" => Some("91"),
            "bright green" => Some("92"),
            "bright yellow" => Some("93"),
            "bright blue" => Some("94"),
            "bright magenta" => Some("95"),
            "bright cyan" => Some("96"),
            "bright white" => Some("97"),
            _ => None,
        }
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
    fn default_config() -> ThemeConfig {
        ThemeConfig::default_theme()
    }

    fn use_ansi() -> bool {
        ThemeConfig::should_use_colors()
    }

    /// Error message (no emoji)
    pub fn error(msg: &str) -> String {
        let config = Self::default_config();
        let label = config.style_text(
            "error:",
            config.error,
            config.bold_labels,
            false,
            Self::use_ansi(),
        );
        format!("{} {}", label, msg)
    }

    /// Success message (no emoji)
    pub fn success(msg: &str) -> String {
        let config = Self::default_config();
        let label = config.style_text(
            "success:",
            config.success,
            config.bold_labels,
            false,
            Self::use_ansi(),
        );
        format!("{} {}", label, msg)
    }

    /// Warning message (no emoji)
    pub fn warning(msg: &str) -> String {
        let config = Self::default_config();
        let label = config.style_text(
            "warning:",
            config.warning,
            config.bold_labels,
            false,
            Self::use_ansi(),
        );
        format!("{} {}", label, msg)
    }

    /// Info message (no emoji)
    pub fn info(msg: &str) -> String {
        let config = Self::default_config();
        let label = config.style_text(
            "info:",
            config.info,
            config.bold_labels,
            false,
            Self::use_ansi(),
        );
        format!("{} {}", label, msg)
    }

    /// Section header with :: prefix (pacman-style)
    pub fn header(msg: &str) -> String {
        let config = Self::default_config();
        let prefix = config.style_text(
            "::",
            config.primary,
            config.bold_headers,
            false,
            Self::use_ansi(),
        );
        format!("{} {}", prefix, msg)
    }

    /// Step indicator [x/y]
    pub fn step(step: usize, total: usize, msg: &str) -> String {
        let config = Self::default_config();
        let decorated = config.style_text(
            msg,
            config.highlight,
            config.bold_highlight,
            false,
            Self::use_ansi(),
        );
        format!("[{}/{}] {}", step, total, decorated)
    }

    /// Package name styling
    pub fn package(name: &str) -> String {
        let config = Self::default_config();
        config.style_text(name, config.package, false, false, Self::use_ansi())
    }

    /// Version styling
    pub fn version(ver: &str) -> String {
        let config = Self::default_config();
        config.style_text(ver, config.version, false, false, Self::use_ansi())
    }

    /// Key (label) styling
    pub fn key(key: &str) -> String {
        let config = Self::default_config();
        config.style_text(key, config.highlight, true, false, Self::use_ansi())
    }

    /// Value styling
    pub fn value(val: &str) -> String {
        val.to_string()
    }

    /// URL styling
    pub fn url(url: &str) -> String {
        let config = Self::default_config();
        config.style_text(
            url,
            config.info,
            false,
            config.underline_urls,
            Self::use_ansi(),
        )
    }

    /// Highlight text
    pub fn highlight(text: &str) -> String {
        let config = Self::default_config();
        config.style_text(
            text,
            config.highlight,
            config.bold_highlight,
            false,
            Self::use_ansi(),
        )
    }

    /// Dim text
    pub fn dim(text: &str) -> String {
        let config = Self::default_config();
        config.style_text(text, config.dimmed, false, false, Self::use_ansi())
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

        Self::dim(&size_str)
    }

    /// Format a progress percentage
    pub fn percent(value: u8) -> String {
        let config = Self::default_config();
        config.style_text(
            &format!("{}%", value),
            config.highlight,
            config.bold_highlight,
            false,
            Self::use_ansi(),
        )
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
        assert_eq!(default.progress, "cyan");
        assert_eq!(default.table_header, "cyan");

        let dark = ThemeConfig::load(ThemeName::Dark);
        assert_eq!(dark.name, ThemeName::Dark);
        assert_eq!(dark.primary, "magenta");
        assert_eq!(dark.progress, "magenta");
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
    fn test_theme_style_text_with_color() {
        let theme = ThemeConfig::default_theme();
        let styled = theme.style_text("hello", theme.primary, true, false, true);
        assert!(styled.contains("\x1b["));
        assert!(styled.contains("hello"));
    }

    #[test]
    fn test_theme_style_text_monochrome_has_no_color_codes() {
        let theme = ThemeConfig::monochrome_theme();
        let styled = theme.style_text("hello", theme.primary, true, false, true);
        assert!(styled.contains("\x1b[1m"));
        assert!(!styled.contains("\x1b[31m"));
        assert!(!styled.contains("\x1b[36m"));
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
    fn test_detect_color_support_no_color_priority() {
        let support = ThemeConfig::detect_color_support_with(|key| match key {
            "NO_COLOR" => Some("1".to_string()),
            "COLORTERM" => Some("truecolor".to_string()),
            "TERM" => Some("xterm-256color".to_string()),
            _ => None,
        });
        assert_eq!(support, ColorSupport::None);
    }

    #[test]
    fn test_detect_color_support_truecolor() {
        let support = ThemeConfig::detect_color_support_with(|key| match key {
            "COLORTERM" => Some("24bit".to_string()),
            _ => None,
        });
        assert_eq!(support, ColorSupport::TrueColor);
    }

    #[test]
    fn test_detect_color_support_256() {
        let support = ThemeConfig::detect_color_support_with(|key| match key {
            "TERM" => Some("screen-256color".to_string()),
            _ => None,
        });
        assert_eq!(support, ColorSupport::Color256);
    }

    #[test]
    fn test_detect_color_support_basic() {
        let support = ThemeConfig::detect_color_support_with(|key| match key {
            "TERM" => Some("xterm".to_string()),
            _ => None,
        });
        assert_eq!(support, ColorSupport::Basic);
    }

    #[test]
    fn test_detect_color_support() {
        let _ = ThemeConfig::detect_color_support();
    }

    #[test]
    fn test_should_use_colors() {
        let _ = ThemeConfig::should_use_colors();
    }
}
