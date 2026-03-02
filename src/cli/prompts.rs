//! Interactive prompts for CLI operations
//!
//! This module handles all user interaction, ensuring consistent formatting
//! and behavior across the application.

use crate::cli::theme::Theme;
use crate::core::errors::Result;
use crate::core::IoResultExt;
use std::io::{self, Write};

/// Prompt the user for confirmation (y/N)
pub fn confirm(message: &str) -> Result<bool> {
    print!("{} [y/N]: ", Theme::info(message));
    io::stdout().flush().to_io_result()?;

    let mut input = String::new();
    io::stdin().read_line(&mut input).to_io_result()?;

    let input = input.trim().to_lowercase();
    Ok(input == "y" || input == "yes")
}

/// Prompt the user for a string input
pub fn input(message: &str, default: Option<&str>) -> Result<String> {
    if let Some(def) = default {
        print!("{} [{}]: ", Theme::info(message), def);
    } else {
        print!("{}: ", Theme::info(message));
    }
    io::stdout().flush().to_io_result()?;

    let mut input = String::new();
    io::stdin().read_line(&mut input).to_io_result()?;

    let trimmed = input.trim();
    if trimmed.is_empty() {
        if let Some(def) = default {
            return Ok(def.to_string());
        }
    }

    Ok(trimmed.to_string())
}

/// Prompt for password (masked input) -> Placeholder for now, simple input
pub fn password(message: &str) -> Result<String> {
    // In a real implementation we would use rpassword or similar crate
    // For now, just warn and take input
    print!("{} (input visible): ", Theme::warning(message));
    io::stdout().flush().to_io_result()?;

    let mut input = String::new();
    io::stdin().read_line(&mut input).to_io_result()?;

    Ok(input.trim().to_string())
}

/// Read a single line of input from stdin
pub fn read_line() -> Result<String> {
    let mut input = String::new();
    io::stdin().read_line(&mut input).to_io_result()?;
    Ok(input.trim().to_string())
}
