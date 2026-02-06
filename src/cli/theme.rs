//! CLI Theme and Styling
//!
//! Handles colors and symbols for output.

use colored::Colorize;

pub struct Theme;

impl Theme {
    pub fn error(msg: &str) -> String {
        format!("{} {}", "✖".red().bold(), msg)
    }

    pub fn success(msg: &str) -> String {
        format!("{} {}", "✔".green().bold(), msg)
    }

    pub fn warning(msg: &str) -> String {
        format!("{} {}", "⚠".yellow().bold(), msg)
    }

    pub fn info(msg: &str) -> String {
        format!("{} {}", "ℹ".blue().bold(), msg)
    }

    pub fn step(step: usize, total: usize, msg: &str) -> String {
        format!("[{}/{}] {}", step, total, msg.bold())
    }
    
    pub fn package(name: &str) -> String {
    	name.cyan().to_string()
    }
    
    pub fn version(ver: &str) -> String {
    	ver.dimmed().to_string()
    }
}
