//! CLI Theme and Styling
//!
//! Handles colors and symbols for output. No emojis used.

use colored::Colorize;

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
}
