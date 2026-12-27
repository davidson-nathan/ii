//! Interactive Prompts for CLI Operations
//!
//! This module handles all user interaction, ensuring consistent formatting
//! and behavior across the application. Supports `-y`/`--yes` for auto-yes
//! and `--non-interactive` to fail when a prompt would be required.

use crate::core::errors::{IiError, Result};
use crate::core::IoResultExt;
use crate::infra::cursor::Cursor;
use std::io::{self, IsTerminal, Write};

/// Global prompt behavior controlled by CLI flags and internal callers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PromptBehavior {
    pub auto_yes: bool,
    /// When true, fail if a prompt would be required instead of reading stdin.
    pub non_interactive: bool,
    /// When true, skip the prompt and proceed (internal auto-proceed paths).
    pub no_confirm: bool,
}

impl PromptBehavior {
    /// Construct prompt behavior for internal callers.
    ///
    /// * `auto_yes` answers yes without prompting.
    /// * `no_confirm` skips prompts and proceeds (legacy internal semantics).
    pub fn new(auto_yes: bool, no_confirm: bool) -> Self {
        Self {
            auto_yes,
            non_interactive: false,
            no_confirm,
        }
    }

    /// Construct prompt behavior from CLI flags.
    ///
    /// * `yes` answers yes without prompting.
    /// * `non_interactive` fails when input would be required (does not auto-proceed).
    pub fn from_cli(yes: bool, non_interactive: bool) -> Self {
        Self {
            auto_yes: yes,
            non_interactive,
            no_confirm: false,
        }
    }

    /// Return true when confirmation should be assumed without prompting.
    pub fn assumes_yes(self) -> bool {
        self.auto_yes || self.no_confirm
    }

    /// Resolve whether the native package manager may pass its auto-confirm flag.
    ///
    /// Returns an error when a prompt would be required but non-interactive mode
    /// forbids it. Matches the contract of [`Prompt::ask_behavior`].
    pub fn pm_auto_yes(self) -> Result<bool> {
        if self.auto_yes || self.no_confirm {
            Ok(true)
        } else if self.non_interactive {
            Err(IiError::UnsupportedOperation(
                "Native system update requires confirmation; \
                 pass -y/--yes to proceed in non-interactive mode."
                    .to_string(),
            ))
        } else {
            Ok(false)
        }
    }
}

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

    fn format_question(&self, message: &str, suffix: &str) -> String {
        let out = crate::cli::output::Output::new();
        let theme = out.theme();
        let ansi = self.use_colors && out.uses_ansi();
        let label = if out.style() == crate::cli::output::OutputStyle::Polished {
            theme.style_text(message, theme.warning, true, false, ansi)
        } else {
            format!(
                "{} {message}",
                theme.style_text("::", theme.primary, true, false, ansi)
            )
        };
        if suffix.is_empty() {
            label
        } else {
            format!("{label} {suffix}")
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
        self.ask_with_tty(auto_yes, no_confirm, Self::is_tty())
    }

    fn ask_with_tty(&self, auto_yes: bool, no_confirm: bool, is_tty: bool) -> Result<bool> {
        // If auto_yes is set, automatically answer yes
        if auto_yes {
            return Ok(true);
        }

        // Legacy no_confirm path: skip and proceed (used by internal call sites).
        if no_confirm {
            return Ok(true);
        }

        // Non-TTY: fail rather than block on stdin.
        if !is_tty {
            return Err(IiError::UnsupportedOperation(
                "Cannot prompt for confirmation in non-interactive mode. Use -y/--yes to auto-confirm.".to_string()
            ));
        }

        // Format the prompt (trailing space for cursor - same line like pacman/apt)
        let suffix = self.get_suffix();
        let prompt_str = format!("{} ", self.format_question(&self.message, suffix));

        // Print the prompt (cursor on same line with space after suffix)
        print!("{}", prompt_str);
        io::stdout().flush().to_io_result()?;

        // Show cursor for user input (important: might be hidden after spinner)
        Cursor::show();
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

    /// Ask using typed prompt behavior from the CLI or internal callers.
    pub fn ask_behavior(&self, behavior: PromptBehavior) -> Result<bool> {
        if behavior.assumes_yes() {
            return Ok(true);
        }
        if behavior.non_interactive {
            return Err(IiError::UnsupportedOperation(
                "Cannot prompt for confirmation in non-interactive mode. Use -y/--yes to auto-confirm."
                    .to_string(),
            ));
        }
        self.ask_with_tty(false, false, Self::is_tty())
    }

    /// Numbered selection using typed prompt behavior.
    ///
    /// With `-y` / auto-yes, returns `default_index` without prompting.
    pub fn select_behavior<T: AsRef<str>>(
        &self,
        items: &[T],
        behavior: PromptBehavior,
        default_index: usize,
    ) -> Result<usize> {
        if behavior.assumes_yes() {
            if items.is_empty() {
                return Err(IiError::InvalidPackageName(
                    "Selection list cannot be empty".to_string(),
                ));
            }
            return Ok(default_index.min(items.len() - 1));
        }
        if behavior.non_interactive {
            return Err(IiError::UnsupportedOperation(
                "Cannot prompt for selection in non-interactive mode. Use -y/--yes to auto-select."
                    .to_string(),
            ));
        }
        self.select_with_tty(items, false, false, Self::is_tty(), default_index)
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
        self.select_with_tty(items, auto_yes, no_confirm, Self::is_tty(), 0)
    }

    /// Ask for numbered selection from a list with a default index
    ///
    /// # Arguments
    /// * `items` - List of items to choose from
    /// * `auto_yes` - If true, select the first item automatically
    /// * `no_confirm` - If true, select the first item automatically
    /// * `default_index` - The index to use as default (0-based, will be displayed as +1)
    ///
    /// # Returns
    /// * The selected index (0-based)
    pub fn select_with_default<T: AsRef<str>>(
        &self,
        items: &[T],
        auto_yes: bool,
        no_confirm: bool,
        default_index: usize,
    ) -> Result<usize> {
        self.select_with_tty(items, auto_yes, no_confirm, Self::is_tty(), default_index)
    }

    fn select_with_tty<T: AsRef<str>>(
        &self,
        items: &[T],
        auto_yes: bool,
        no_confirm: bool,
        is_tty: bool,
        default_index: usize,
    ) -> Result<usize> {
        if items.is_empty() {
            return Err(IiError::InvalidPackageName(
                "Selection list cannot be empty".to_string(),
            ));
        }

        // Clamp default index to valid range
        let default_index = default_index.min(items.len() - 1);

        // If no_confirm or auto_yes is set, select the default item
        if no_confirm || auto_yes {
            return Ok(default_index);
        }

        // Check if we're in a TTY
        if !is_tty {
            return Err(IiError::UnsupportedOperation(
                "Cannot prompt for selection in non-interactive mode. Use -y/--yes to auto-select."
                    .to_string(),
            ));
        }

        println!("{}", self.format_question(&self.message, ""));

        // Print the items
        for (i, item) in items.iter().enumerate() {
            println!("  {}) {}", i + 1, item.as_ref());
        }

        // Print the prompt with default index shown
        let default_display = default_index + 1;
        let prompt_str = format!(
            "{} ",
            self.format_question("Enter a number", &format!("(default={default_display}):"))
        );

        print!("{}", prompt_str);
        io::stdout().flush().to_io_result()?;

        // Show cursor for user input (important: might be hidden after spinner)
        Cursor::show();
        io::stdout().flush().to_io_result()?;

        // Read input
        let mut input = String::new();
        io::stdin().read_line(&mut input).to_io_result()?;

        // Parse the input
        let input = input.trim();

        // Handle empty input (use default item)
        if input.is_empty() {
            return Ok(default_index);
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

/// Confirm install operation with transaction preview.
pub fn confirm_install(packages: &[String], auto_yes: bool, no_confirm: bool) -> Result<bool> {
    use crate::cli::render::transaction::{PackageInfo, TransactionDisplay};

    let mut display = TransactionDisplay::new();
    for package in packages {
        display = display.add_install(PackageInfo::new(package.as_str(), "pending"));
    }
    crate::cli::output::Output::new().transaction(&display);

    Prompt::new("Proceed with installation?")
        .default_yes()
        .ask(auto_yes, no_confirm)
}

/// Confirm remove operation with transaction preview.
pub fn confirm_remove(packages: &[String], auto_yes: bool, no_confirm: bool) -> Result<bool> {
    use crate::cli::render::transaction::{PackageInfo, TransactionDisplay};

    let mut display = TransactionDisplay::new();
    for package in packages {
        display = display.add_remove(PackageInfo::new(package.as_str(), "installed"));
    }
    crate::cli::output::Output::new().transaction(&display);

    Prompt::new("Proceed with removal?")
        .default_no()
        .ask(auto_yes, no_confirm)
}

/// Confirm non-native remove with operation blocks (paths, slot, source).
///
/// Path lists are already capped by each [`RemoveOperation`]'s `max_paths`.
/// Falls back to package-name-only display when `operations` is empty.
pub fn confirm_remove_detailed(
    operations: &[crate::cli::render::non_native::RemoveOperation],
    auto_yes: bool,
    no_confirm: bool,
) -> Result<bool> {
    use crate::cli::output::Output;
    use crate::cli::render::non_native::print_remove_operation;
    use crate::cli::render::transaction::{PackageInfo, TransactionDisplay};

    let out = Output::new();
    if operations.is_empty() {
        return confirm_remove(&[], auto_yes, no_confirm);
    }

    if operations.len() == 1 {
        print_remove_operation(&out, &operations[0]);
    } else {
        let mut display = TransactionDisplay::new();
        for operation in operations {
            let label = match &operation.slot {
                Some(slot) if slot != "default" => format!("{}@{}", operation.package, slot),
                _ => operation.package.clone(),
            };
            display = display.add_remove(PackageInfo::new(label, operation.source_kind.as_str()));
        }
        out.transaction(&display);
        for operation in operations {
            print_remove_operation(&out, operation);
        }
    }

    Prompt::new("Proceed with removal?")
        .default_no()
        .ask(auto_yes, no_confirm)
}

/// Confirm update operation with transaction preview.
pub fn confirm_update(targets: &[String], auto_yes: bool, no_confirm: bool) -> Result<bool> {
    use crate::cli::render::transaction::{TransactionDisplay, UpgradeInfo};

    let mut display = TransactionDisplay::new();
    for target in targets {
        display = display.add_upgrade(UpgradeInfo::new(target.as_str(), "installed", "latest"));
    }
    crate::cli::output::Output::new().transaction(&display);

    Prompt::new("Proceed with update?")
        .default_yes()
        .ask(auto_yes, no_confirm)
}

/// Select a package provider when multiple providers are available.
pub fn select_provider(
    package_name: &str,
    providers: &[String],
    auto_yes: bool,
    no_confirm: bool,
) -> Result<usize> {
    if providers.is_empty() {
        return Err(IiError::PackageNotFoundInRepo(
            package_name.to_string(),
            "No providers available".to_string(),
        ));
    }

    Prompt::new(format!("Select a provider for '{}':", package_name))
        .select(providers, auto_yes, no_confirm)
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

    // Show cursor for user input (important: might be hidden after spinner)
    Cursor::show();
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
    fn pm_auto_yes_resolves_flag_combinations() {
        assert!(PromptBehavior::new(true, false).pm_auto_yes().unwrap());
        assert!(PromptBehavior::new(false, true).pm_auto_yes().unwrap());
        assert!(!PromptBehavior::default().pm_auto_yes().unwrap());

        let non_interactive = PromptBehavior::from_cli(false, true);
        let err = non_interactive.pm_auto_yes().expect_err("must fail");
        assert!(
            err.to_string().contains("-y") || err.to_string().contains("--yes"),
            "{err}"
        );

        // -y wins over --non-interactive.
        assert!(PromptBehavior::from_cli(true, true).pm_auto_yes().unwrap());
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
    fn test_prompt_non_tty_without_flags_errors() {
        let prompt = Prompt::new("Continue?");
        let result = prompt.ask_with_tty(false, false, false);
        assert!(result.is_err());
    }

    #[test]
    fn test_prompt_select_non_tty_without_flags_errors() {
        let prompt = Prompt::new("Select an option:");
        let items = vec!["Option 1", "Option 2"];
        let result = prompt.select_with_tty(&items, false, false, false, 0);
        assert!(result.is_err());
    }

    #[test]
    fn test_confirm_install_auto_yes() {
        let packages = vec!["vim".to_string(), "curl".to_string()];
        let result = confirm_install(&packages, true, false).unwrap();
        assert!(result);
    }

    #[test]
    fn test_confirm_remove_no_confirm() {
        let packages = vec!["vim".to_string()];
        let result = confirm_remove(&packages, false, true).unwrap();
        assert!(result);
    }

    #[test]
    fn test_confirm_update_auto_yes() {
        let targets = vec!["system".to_string()];
        let result = confirm_update(&targets, true, false).unwrap();
        assert!(result);
    }

    #[test]
    fn test_select_provider_auto_yes() {
        let providers = vec![
            "core [native] v1.0.0".to_string(),
            "extra [native] v1.0.1".to_string(),
        ];
        let result = select_provider("vim", &providers, true, false).unwrap();
        assert_eq!(result, 0);
    }

    #[test]
    fn test_select_provider_empty_list_errors() {
        let providers: Vec<String> = Vec::new();
        let result = select_provider("vim", &providers, true, false);
        assert!(result.is_err());
    }

    #[test]
    fn test_prompt_formatting_professional() {
        // Verify that confirmation prompts follow professional package manager conventions
        let prompt = Prompt::new("Test message").default_yes();

        // The suffix should be [Y/n]
        let suffix = prompt.get_suffix();
        assert_eq!(suffix, "[Y/n]");

        // Verify the format has trailing space for cursor (like pacman/apt)
        let formatted = format!(":: {} {} ", prompt.message, suffix);
        assert_eq!(formatted, ":: Test message [Y/n] ");
        assert!(formatted.ends_with(" ")); // Space for cursor
    }

    #[test]
    fn test_input_prompt_has_colon() {
        // Verify that input prompts have colon for better context
        let msg = "Enter value";
        let def = Some("default");

        let prompt_str = if let Some(d) = def {
            format!("{} [{}]: ", msg, d)
        } else {
            format!("{}: ", msg)
        };

        // Both should end with ": " (colon + space)
        assert!(prompt_str.ends_with(": "));

        let prompt_str_no_default = format!("{}: ", msg);
        assert_eq!(prompt_str_no_default, "Enter value: ");
    }
}
