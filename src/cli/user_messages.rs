//! User-facing message formatting and display
//!
//! This module provides a clean, user-friendly interface for displaying
//! errors, warnings, and informational messages. It transforms internal
//! Rust errors into pretty, actionable messages for end users.

use crate::cli::output::Output;
use crate::core::errors::IiError;
use std::fmt;

/// Severity level for user messages
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageSeverity {
    Error,
    Warning,
    Info,
    Success,
}

impl fmt::Display for MessageSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MessageSeverity::Error => write!(f, "Error"),
            MessageSeverity::Warning => write!(f, "Warning"),
            MessageSeverity::Info => write!(f, "Info"),
            MessageSeverity::Success => write!(f, "Success"),
        }
    }
}

/// User-facing error with context and suggested actions
#[derive(Debug, Clone)]
pub struct UserError {
    /// User-friendly error title
    pub title: String,
    /// Detailed error description
    pub description: String,
    /// Suggested actions to resolve the error
    pub suggestions: Vec<String>,
    /// Raw error output from package manager (to display with Error: prefix)
    pub raw_error: Option<String>,
    /// Internal error (for debugging/logs)
    pub internal_error: Option<String>,
}

impl UserError {
    /// Create a new user error
    pub fn new(title: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            description: description.into(),
            suggestions: Vec::new(),
            raw_error: None,
            internal_error: None,
        }
    }

    /// Add a suggestion to the error
    pub fn with_suggestion(mut self, suggestion: impl Into<String>) -> Self {
        self.suggestions.push(suggestion.into());
        self
    }

    /// Add multiple suggestions to the error
    pub fn with_suggestions(mut self, suggestions: Vec<String>) -> Self {
        self.suggestions.extend(suggestions);
        self
    }

    /// Attach the internal error for debugging
    pub fn with_internal(mut self, error: impl Into<String>) -> Self {
        self.internal_error = Some(error.into());
        self
    }

    /// Attach raw error output from package manager
    pub fn with_raw_error(mut self, error: impl Into<String>) -> Self {
        self.raw_error = Some(error.into());
        self
    }

    /// Display the error to the user in a compact format
    pub fn display(&self) {
        let out = Output::new();

        // Show the raw package manager error with Error: prefix in red
        if let Some(ref raw) = self.raw_error {
            let cleaned = raw.trim();
            if !cleaned.is_empty() {
                // Strip leading "error: " / "Error: " / "E: " prefix from package manager output
                let message = cleaned
                    .strip_prefix("error: ")
                    .or_else(|| cleaned.strip_prefix("Error: "))
                    .or_else(|| cleaned.strip_prefix("E: "))
                    .or_else(|| cleaned.strip_prefix("W: "))
                    .unwrap_or(cleaned);
                out.error(message);
            }
        }

        // Only show the Fix line
        if !self.suggestions.is_empty() {
            out.print(format!("Fix: {}", self.suggestions[0]));
        }
    }
}

/// User-facing warning with optional suggestions
#[derive(Debug, Clone)]
pub struct UserWarning {
    /// User-friendly warning title
    pub title: String,
    /// Detailed warning description
    pub description: String,
    /// Suggested actions (optional)
    pub suggestions: Vec<String>,
}

impl UserWarning {
    /// Create a new user warning
    pub fn new(title: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            description: description.into(),
            suggestions: Vec::new(),
        }
    }

    /// Add a suggestion to the warning
    pub fn with_suggestion(mut self, suggestion: impl Into<String>) -> Self {
        self.suggestions.push(suggestion.into());
        self
    }

    /// Display the warning to the user
    pub fn display(&self) {
        let out = Output::new();

        // Display warning header
        out.blank();
        out.warning(format!("⚠ {}", self.title));

        // Display description
        if !self.description.is_empty() {
            out.blank();
            out.print(&self.description);
        }

        // Display suggestions if available
        if !self.suggestions.is_empty() {
            out.blank();
            out.print("Suggestions:");
            for (i, suggestion) in self.suggestions.iter().enumerate() {
                out.print(format!("  {}. {}", i + 1, suggestion));
            }
        }

        out.blank();
    }
}

/// Error reporter that transforms internal errors into user-friendly messages
pub struct ErrorReporter;

impl ErrorReporter {
    /// Check if the error message is self-explanatory (doesn't need additional [FAIL] message)
    fn is_self_explanatory_error(msg: &str) -> bool {
        let msg_lower = msg.to_lowercase();
        msg_lower.contains("you cannot perform this operation")
            || msg_lower.contains("permission denied")
            || msg_lower.contains("authentication required")
    }

    /// Transform an IiError into a user-friendly error and display it
    pub fn report_error(error: &IiError) -> UserError {
        match error {
            IiError::PrivilegeError(_msg) => UserError::new(
                "",
                "",
            )
            .with_suggestion("sudo ii refresh".to_string())
            .with_internal(error.to_string()),

            IiError::CommandFailed(msg) => {
                let msg_lower = msg.to_lowercase();

                // Check for lock errors first - these need "Permission denied" message
                if msg_lower.contains("lock")
                    || msg_lower.contains("could not get")
                    || msg_lower.contains("unable to acquire")
                    || msg_lower.contains("being held by another process")
                {
                    return UserError::new(
                        "Permission denied",
                        "",
                    )
                    .with_raw_error(msg.clone())
                    .with_suggestion("sudo ii refresh".to_string())
                    .with_internal(error.to_string());
                }

                // Check if it's a self-explanatory permission error
                if Self::is_self_explanatory_error(msg) {
                    return UserError::new(
                        "",
                        "",
                    )
                    .with_raw_error(msg.clone())
                    .with_suggestion("sudo ii refresh".to_string())
                    .with_internal(error.to_string());
                }

                // Check for other permission errors
                if msg_lower.contains("permission")
                    || msg_lower.contains("denied")
                    || msg_lower.contains("root")
                    || msg_lower.contains("must be privileged")
                    || msg_lower.contains("are you root")
                    || msg_lower.contains("must be root")
                {
                    return UserError::new(
                        "Permission denied",
                        "",
                    )
                    .with_raw_error(msg.clone())
                    .with_suggestion("sudo ii refresh".to_string())
                    .with_internal(error.to_string());
                }

                // Generic command error
                UserError::new(
                    "Refresh failed",
                    "",
                )
                .with_raw_error(msg.clone())
                .with_suggestion("sudo ii refresh".to_string())
                .with_internal(error.to_string())
            }

            IiError::SudoExecutionFailed(_msg) => UserError::new(
                "Sudo not found",
                "",
            )
            .with_suggestion("Install sudo: apt install sudo | pacman -S sudo".to_string())
            .with_internal(error.to_string()),

            IiError::DownloadFailed(_msg) => UserError::new(
                "Refresh failed — download error",
                "",
            )
            .with_suggestion("Check internet connection".to_string())
            .with_internal(error.to_string()),

            IiError::IoError(io_err) => {
                // Check for permission-related IO errors
                if io_err.kind() == std::io::ErrorKind::PermissionDenied {
                    return UserError::new(
                        "Permission denied",
                        "",
                    )
                    .with_suggestion("sudo ii refresh".to_string())
                    .with_internal(error.to_string());
                }

                UserError::new(
                    "Refresh failed — file system error",
                    "",
                )
                .with_suggestion("Check file permissions".to_string())
                .with_internal(error.to_string())
            }

            IiError::PackageOperationFailed(_msg) => UserError::new(
                "Package operation failed",
                "",
            )
            .with_suggestion("sudo ii refresh".to_string())
            .with_internal(error.to_string()),

            IiError::MetadataDownloadFailed(_msg) => UserError::new(
                "Refresh failed — metadata download error",
                "",
            )
            .with_suggestion("Check internet connection".to_string())
            .with_internal(error.to_string()),

            _ => UserError::new(
                "Refresh failed",
                "",
            )
            .with_suggestion("sudo ii refresh".to_string())
            .with_internal(error.to_string()),
        }
    }

    /// Display an error with automatic transformation
    pub fn show_error(error: &IiError) {
        let user_error = Self::report_error(error);
        user_error.display();
    }

    /// Display a warning message
    pub fn show_warning(title: &str, description: &str) {
        let warning = UserWarning::new(title, description);
        warning.display();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_user_error_creation() {
        let error = UserError::new("Test Error", "This is a test error")
            .with_suggestion("Try again")
            .with_internal("Internal error details");

        assert_eq!(error.title, "Test Error");
        assert_eq!(error.description, "This is a test error");
        assert_eq!(error.suggestions.len(), 1);
        assert_eq!(error.internal_error, Some("Internal error details".to_string()));
        assert!(error.raw_error.is_none());
    }

    #[test]
    fn test_privilege_error_transformation() {
        let ii_error = IiError::PrivilegeError("Test permission error".to_string());
        let user_error = ErrorReporter::report_error(&ii_error);

        assert_eq!(user_error.title, "");
        assert!(!user_error.suggestions.is_empty());
        assert!(user_error
            .suggestions
            .iter()
            .any(|s| s.contains("sudo ii refresh")));
    }

    #[test]
    fn test_command_failed_permission_error() {
        let ii_error = IiError::CommandFailed(
            "E: Could not get lock /var/lib/dpkg/lock-frontend. Are you root?".to_string(),
        );
        let user_error = ErrorReporter::report_error(&ii_error);

        // Lock errors should have raw_error set
        assert!(user_error.raw_error.is_some());
        assert!(user_error
            .suggestions
            .iter()
            .any(|s| s.contains("sudo ii refresh")));
    }

    #[test]
    fn test_io_permission_error() {
        let io_error = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "Access denied");
        let ii_error = IiError::IoError(io_error);
        let user_error = ErrorReporter::report_error(&ii_error);

        assert_eq!(user_error.title, "Permission denied");
        assert!(user_error
            .suggestions
            .iter()
            .any(|s| s.contains("sudo ii refresh")));
    }

    #[test]
    fn test_self_explanatory_permission_error() {
        let ii_error = IiError::CommandFailed(
            "error: you cannot perform this operation unless you are root.".to_string(),
        );
        let user_error = ErrorReporter::report_error(&ii_error);

        // Self-explanatory errors should have raw_error set with the message
        assert!(user_error.raw_error.is_some());
        assert!(user_error
            .suggestions
            .iter()
            .any(|s| s.contains("sudo ii refresh")));
    }

    #[test]
    fn test_raw_error_strips_prefix() {
        let error = UserError::new("", "")
            .with_raw_error("error: you cannot perform this operation unless you are root.");

        let cleaned = error.raw_error.as_ref().unwrap().trim();
        let message = cleaned
            .strip_prefix("error: ")
            .or_else(|| cleaned.strip_prefix("Error: "))
            .or_else(|| cleaned.strip_prefix("E: "))
            .unwrap_or(cleaned);

        assert_eq!(message, "you cannot perform this operation unless you are root.");
    }
}
