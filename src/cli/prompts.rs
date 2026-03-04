//! Interactive Prompts for CLI Operations
//!
//! This module handles all user interaction, ensuring consistent formatting
//! and behavior across the application. Supports `-y` flag for auto-yes
//! and `--no-confirm` for skipping prompts.

use crate::core::errors::{IiError, Result};
use crate::core::IoResultExt;
use std::io::{self, IsTerminal, Write};

/// Default answer for prompts
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PromptDefault {
    Yes,
    No,
    #[default]
    None,
}

/// Interactive prompt for user confirmation
#[derive(Debug)]
pub struct Prompt {
    message: String,
    default: PromptDefault,
    use_colors: bool,
}

impl Prompt {
    /// Create a new prompt with a message
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            default: PromptDefault::None,
            use_colors: true,
        }
    }

    /// Set default to Yes
    pub fn default_yes(mut self) -> Self {
        self.default = PromptDefault::Yes;
        self
    }

    /// Set default to No
    pub fn default_no(mut self) -> Self {
        self.default = PromptDefault::No;
        self
    }

    /// Set default explicitly
    pub fn with_default(mut self, default: PromptDefault) -> Self {
        self.default = default;
        self
    }

    /// Enable or disable colors
    pub fn with_colors(mut self, use_colors: bool) -> Self {
        self.use_colors = use_colors;
        self
    }

    /// Check if stdin is a TTY
    pub fn is_tty() -> bool {
        io::stdin().is_terminal()
    }

    /// Get the prompt suffix based on default
    fn get_suffix(&self) -> &'static str {
        match self.default {
            PromptDefault::Yes => "[Y/n]",
            PromptDefault::No => "[y/N]",
            PromptDefault::None => "[y/n]",
        }
    }

    /// Ask the user for confirmation
    ///
    /// # Arguments
    /// * `auto_yes` - If true, automatically answer yes without prompting
    /// * `no_confirm` - If true, skip the prompt and return true (proceed)
    ///
    /// # Returns
    /// * `true` if the user confirmed or auto_yes/no_confirm is set
    /// * `false` if the user declined
    pub fn ask(&self, auto_yes: bool, no_confirm: bool) -> Result<bool> {
        // If no_confirm is set, skip the prompt and proceed
        if no_confirm {
            return Ok(true);
        }

        // If auto_yes is set, automatically answer yes
        if auto_yes {
            return Ok(true);
        }

        // Check if we're in a TTY
        if !Self::is_tty() {
            return Err(IiError::UnsupportedOperation(
                "Cannot prompt for confirmation in non-interactive mode. Use -y to auto-confirm or --no-confirm to skip.".to_string()
            ));
        }

        // Format the prompt
        let suffix = self.get_suffix();
        let prompt_str = if self.use_colors {
            format!("\x1b[1;36m::\x1b[0m {} {} ", self.message, suffix)
        } else {
            format!(":: {} {} ", self.message, suffix)
        };

        // Print the prompt
        print!("{}", prompt_str);
        io::stdout().flush().to_io_result()?;

        // Read input
        let mut input = String::new();
        io::stdin().read_line(&mut input).to_io_result()?;

        // Parse the input
        let input = input.trim().to_lowercase();

        // Handle empty input (use default)
        if input.is_empty() {
            return Ok(matches!(self.default, PromptDefault::Yes));
        }

        // Parse yes/no
        Ok(input == "y" || input == "yes")
    }

    /// Ask for confirmation with a simple interface
    pub fn confirm(&self) -> Result<bool> {
        self.ask(false, false)
    }

    /// Ask for numbered selection from a list
    ///
    /// # Arguments
    /// * `items` - List of items to choose from
    /// * `auto_yes` - If true, select the first item automatically
    /// * `no_confirm` - If true, select the first item automatically
    ///
    /// # Returns
    /// * The selected index (0-based)
    pub fn select<T: AsRef<str>>(
        &self,
        items: &[T],
        auto_yes: bool,
        no_confirm: bool,
    ) -> Result<usize> {
        // If no_confirm or auto_yes is set, select the first item
        if no_confirm || auto_yes {
            return Ok(0);
        }

        // Check if we're in a TTY
        if !Self::is_tty() {
            return Err(IiError::UnsupportedOperation(
                "Cannot prompt for selection in non-interactive mode. Use -y to auto-select or --no-confirm to skip.".to_string()
            ));
        }

        // Print the header
        if self.use_colors {
            println!("\x1b[1;36m::\x1b[0m {}", self.message);
        } else {
            println!(":: {}", self.message);
        }

        // Print the items
        for (i, item) in items.iter().enumerate() {
            println!("  {}) {}", i + 1, item.as_ref());
        }

        // Print the prompt
        let prompt_str = if self.use_colors {
            "\x1b[1;36m::\x1b[0m Enter a number (default=1): ".to_string()
        } else {
            ":: Enter a number (default=1): ".to_string()
        };

        print!("{}", prompt_str);
        io::stdout().flush().to_io_result()?;

        // Read input
        let mut input = String::new();
        io::stdin().read_line(&mut input).to_io_result()?;

        // Parse the input
        let input = input.trim();

        // Handle empty input (use first item)
        if input.is_empty() {
            return Ok(0);
        }

        // Parse the number
        match input.parse::<usize>() {
            Ok(n) if n > 0 && n <= items.len() => Ok(n - 1),
            _ => Err(IiError::InvalidPackageName(format!(
                "Invalid selection: {}. Please enter a number between 1 and {}",
                input,
                items.len()
            ))),
        }
    }
}

/// Prompt the user for confirmation (y/N)
pub fn confirm(message: &str) -> Result<bool> {
    Prompt::new(message).default_no().confirm()
}

/// Prompt the user for confirmation (Y/n)
pub fn confirm_yes(message: &str) -> Result<bool> {
    Prompt::new(message).default_yes().confirm()
}

/// Prompt the user for a string input
pub fn input(message: &str, default: Option<&str>) -> Result<String> {
    // Check if we're in a TTY
    if !Prompt::is_tty() {
        return Err(IiError::UnsupportedOperation(
            "Cannot prompt for input in non-interactive mode.".to_string(),
        ));
    }

    // Format the prompt
    let prompt_str = if let Some(def) = default {
        format!("{} [{}]: ", message, def)
    } else {
        format!("{}: ", message)
    };

    print!("{}", prompt_str);
    io::stdout().flush().to_io_result()?;

    // Read input
    let mut input = String::new();
    io::stdin().read_line(&mut input).to_io_result()?;

    // Trim and return
    let trimmed = input.trim();
    if trimmed.is_empty() {
        if let Some(def) = default {
            return Ok(def.to_string());
        }
    }

    Ok(trimmed.to_string())
}

/// Prompt for password (masked input)
pub fn password(message: &str) -> Result<String> {
    // Check if we're in a TTY
    if !Prompt::is_tty() {
        return Err(IiError::UnsupportedOperation(
            "Cannot prompt for password in non-interactive mode.".to_string(),
        ));
    }

    // For now, just warn and take visible input
    // In a real implementation, use rpassword or similar crate
    println!("warning: Password input will be visible");
    print!("{}: ", message);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_prompt_creation() {
        let prompt = Prompt::new("Continue?");
        assert_eq!(prompt.message, "Continue?");
        assert_eq!(prompt.default, PromptDefault::None);
    }

    #[test]
    fn test_prompt_default_yes() {
        let prompt = Prompt::new("Continue?").default_yes();
        assert_eq!(prompt.default, PromptDefault::Yes);
        assert_eq!(prompt.get_suffix(), "[Y/n]");
    }

    #[test]
    fn test_prompt_default_no() {
        let prompt = Prompt::new("Continue?").default_no();
        assert_eq!(prompt.default, PromptDefault::No);
        assert_eq!(prompt.get_suffix(), "[y/N]");
    }

    #[test]
    fn test_prompt_auto_yes() {
        let prompt = Prompt::new("Continue?");
        let result = prompt.ask(true, false).unwrap();
        assert!(result);
    }

    #[test]
    fn test_prompt_no_confirm() {
        let prompt = Prompt::new("Continue?");
        let result = prompt.ask(false, true).unwrap();
        assert!(result);
    }

    #[test]
    fn test_prompt_select_auto_yes() {
        let items = vec!["Option 1", "Option 2", "Option 3"];
        let prompt = Prompt::new("Select an option:");
        let result = prompt.select(&items, true, false).unwrap();
        assert_eq!(result, 0);
    }

    #[test]
    fn test_prompt_select_no_confirm() {
        let items = vec!["Option 1", "Option 2", "Option 3"];
        let prompt = Prompt::new("Select an option:");
        let result = prompt.select(&items, false, true).unwrap();
        assert_eq!(result, 0);
    }

    #[test]
    fn test_is_tty() {
        // This test just verifies the function doesn't panic
        let _ = Prompt::is_tty();
    }
}
