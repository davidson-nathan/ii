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

    fn rendered_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(raw) = self.raw_error.as_deref().map(str::trim) {
            if !raw.is_empty() {
                lines.push(raw.to_string());
            }
        }
        if !self.title.is_empty() {
            let title = self
                .title
                .strip_prefix("Error: ")
                .unwrap_or(&self.title)
                .to_string();
            lines.push(format!("Error: {}", title));
        }
        if !self.description.is_empty() {
            lines.push(self.description.clone());
        }
        if let Some(suggestion) = self.suggestions.first() {
            lines.push(format!("Fix: {}", suggestion));
        }
        lines
    }

    /// Render the lines this error would emit, honoring the given output's
    /// style. Each tuple is `(to_stderr, formatted_line)`.
    ///
    /// All user-facing error transcript lines (raw backend text, the fatal
    /// `Error:` line, the detail/description, and the `Fix:` suggestion) are
    /// routed to stderr. This keeps stdout clean for scripting: a failed
    /// command emits its entire error transcript on a single stream.
    ///
    /// Backend raw text is preserved verbatim (commonly a lowercase `error:`
    /// prefix from the package manager). The final fatal line uses the
    /// style's casing: lowercase `error:` for `OutputStyle::Compact` and
    /// capitalized `Error:` for `OutputStyle::Polished`. The actionable
    /// `Fix:` label stays capitalized in both styles.
    pub fn display_lines(&self, out: &Output) -> Vec<(bool, String)> {
        let compact = out.style() == crate::cli::output::OutputStyle::Compact;
        let mut result = Vec::new();
        for line in self.rendered_lines() {
            if let Some(message) = line.strip_prefix("Error: ") {
                let prefix = if compact { "error: " } else { "Error: " };
                result.push((true, format!("{prefix}{message}")));
            } else {
                result.push((true, line));
            }
        }
        result
    }

    /// Display the error to the user in a compact format
    pub fn display(&self) {
        let out = Output::new();

        if let Some(raw) = self.raw_error.as_deref().map(str::trim) {
            if !raw.is_empty() {
                out.raw_error(raw);
            }
        }
        if !self.title.is_empty() {
            out.error(&self.title);
        }
        if !self.description.is_empty() {
            eprintln!("{}", self.description);
        }
        if let Some(suggestion) = self.suggestions.first() {
            eprintln!(
                "{} {}",
                out.theme()
                    .style_text("Fix:", out.theme().primary, true, false, out.uses_ansi()),
                suggestion
            );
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
    fn is_privilege_error(msg: &str) -> bool {
        let msg_lower = msg.to_lowercase();
        // Broader explicit root/permission phrases from real apt/dnf/pacman/
        // zypper/apk output seen when a privileged operation runs unprivileged.
        // Lock failures are handled separately (see is_lock_error).
        msg_lower.contains("you cannot perform this operation")
            || msg_lower.contains("permission denied")
            || msg_lower.contains("permissions denied")
            || msg_lower.contains("authentication required")
            || msg_lower.contains("must be root")
            || msg_lower.contains("are you root")
            || msg_lower.contains("access denied")
            || msg_lower.contains("need root")
            || msg_lower.contains("need to be root")
            || msg_lower.contains("insufficient permission")
    }

    /// Package-manager database lock failures (stale lock after Ctrl+C, or
    /// another PM process is running). Matched with verbatim phrases only so
    /// package names like `flock` and messages like `deadlock detected` do not
    /// false-positive.
    fn is_lock_error(msg: &str) -> bool {
        let msg_lower = msg.to_lowercase();
        msg_lower.contains("could not get lock")
            || msg_lower.contains("unable to lock")
            || msg_lower.contains("could not open lock")
            || msg_lower.contains("failed to lock")
            || msg_lower.contains("failed to synchronize all databases")
            || msg_lower.contains("lock-frontend")
            || msg_lower.contains("acquire the dpkg frontend lock")
            || msg_lower.contains("db.lck")
            || msg_lower.contains("unable to lock database")
            || msg_lower.contains("unable to lock the administration directory")
    }

    fn privilege_fix(command: Option<&str>) -> String {
        match command {
            Some("refresh") => "ii refresh sys:".to_string(),
            Some("install") => "sudo ii install <package>".to_string(),
            Some("remove") => "sudo ii remove <package>".to_string(),
            Some("update") => "sudo ii update".to_string(),
            Some("purge") => "sudo ii purge <package>".to_string(),
            Some("fix") => "sudo ii fix locks".to_string(),
            _ => "Run this system operation as root, for example: sudo ii <command>".to_string(),
        }
    }

    fn lock_fix() -> String {
        "sudo ii fix locks".to_string()
    }

    fn raw_backend_error(message: &str) -> Option<String> {
        let trimmed = message.trim();
        trimmed.lines().map(str::trim).find_map(|line| {
            line.strip_prefix("error:")
                .map(|detail| format!("error:{}", detail))
                .or_else(|| {
                    line.strip_prefix("E:")
                        .map(|detail| format!("error:{}", detail))
                })
        })
    }

    fn command_failure_title(message: &str, raw_error: Option<&str>) -> String {
        let context = message
            .lines()
            .map(str::trim)
            .filter(|line| {
                !line.is_empty()
                    && Some(*line) != raw_error
                    && !line.starts_with("error:")
                    && !line.starts_with("E:")
            })
            .collect::<Vec<_>>()
            .join(" ");

        if context.is_empty() {
            "Package manager command failed.".to_string()
        } else {
            context
        }
    }

    fn detailed_error(
        title: impl Into<String>,
        detail: impl Into<String>,
        suggestion: impl Into<String>,
        error: &IiError,
    ) -> UserError {
        UserError::new(title, detail)
            .with_suggestion(suggestion)
            .with_internal(error.to_string())
    }

    /// Transform an IiError into concise, actionable user output.
    pub fn report_error_for_command(error: &IiError, command: Option<&str>) -> UserError {
        match error {
            IiError::PrivilegeError(msg)
            | IiError::PrivilegeViolation { context: msg, .. }
            | IiError::PrivilegeDropFailed { context: msg, .. } => {
                let mut user_error = Self::detailed_error(
                    "This operation requires root privileges.",
                    error.to_string(),
                    Self::privilege_fix(command),
                    error,
                );
                if let Some(raw) = Self::raw_backend_error(msg) {
                    user_error = user_error.with_raw_error(raw);
                }
                user_error
            }
            IiError::CommandFailed(msg) => {
                if Self::is_lock_error(msg) {
                    let raw_error = Self::raw_backend_error(msg);
                    let title = Self::command_failure_title(msg, raw_error.as_deref());
                    let title = if title == "Package manager command failed." {
                        "Package manager database is locked.".to_string()
                    } else {
                        title
                    };
                    let mut user_error = UserError::new(
                        title,
                        "Another package manager process may be running, or a lock was left after an interrupted operation (for example Ctrl+C).",
                    )
                    .with_suggestion(Self::lock_fix())
                    .with_internal(error.to_string());
                    if let Some(raw) = raw_error {
                        user_error = user_error.with_raw_error(raw);
                    }
                    return user_error;
                }

                let fix = if Self::is_privilege_error(msg) {
                    Self::privilege_fix(command)
                } else {
                    "Resolve the package manager error shown above, then retry the command."
                        .to_string()
                };
                let raw_error = Self::raw_backend_error(msg);
                let title = Self::command_failure_title(msg, raw_error.as_deref());
                let mut user_error = UserError::new(title, "")
                    .with_suggestions(vec![fix])
                    .with_internal(error.to_string());
                if let Some(raw) = raw_error {
                    user_error = user_error.with_raw_error(raw);
                }
                user_error
            }
            IiError::PackageManagerNotFound(tool) | IiError::PrivilegeToolMissing { tool, .. } => {
                Self::detailed_error(
                    format!("Required tool is not available: {tool}"),
                    error.to_string(),
                    "Install the required package manager or select a supported source.",
                    error,
                )
            }
            IiError::SudoExecutionFailed(detail) => Self::detailed_error(
                "Required tool is not available: sudo",
                detail,
                "Install sudo or run ii from an administrator shell.",
                error,
            ),
            IiError::DownloadFailed(detail) | IiError::MetadataDownloadFailed(detail) => {
                Self::detailed_error(
                    "Download failed.",
                    detail,
                    "Check your network connection and retry.",
                    error,
                )
            }
            IiError::HttpError(detail) => Self::detailed_error(
                "HTTP request failed.",
                detail.to_string(),
                "Check your network connection, proxy settings, and source URL.",
                error,
            ),
            IiError::IoError(io_err) => {
                if io_err.kind() == std::io::ErrorKind::PermissionDenied {
                    return Self::detailed_error(
                        "Filesystem permission denied.",
                        io_err.to_string(),
                        Self::privilege_fix(command),
                        error,
                    );
                }
                Self::detailed_error(
                    "Filesystem operation failed.",
                    io_err.to_string(),
                    "Check the path, available disk space, and permissions.",
                    error,
                )
            }
            IiError::PackageNotInstalled(package) => {
                UserError::new(format!("Package is not installed: {}", package), "")
                    .with_suggestion(
                        "Check the package name or list installed packages.".to_string(),
                    )
                    .with_internal(error.to_string())
            }
            IiError::LanguageNotInstalled(language) => {
                UserError::new(format!("Language is not installed: {}", language), "")
                    .with_suggestion("Run ii lang list to see installed slots, or ii lang install <language>.".to_string())
                    .with_internal(error.to_string())
            }
            IiError::LanguageAlreadyInstalled(language) => {
                Self::detailed_error(format!("Language is already installed: {language}"), "",
                    "Run ii lang list or choose a different --slot.", error)
            }
            IiError::LanguageOperationFailed(detail) => Self::detailed_error(
                "Language operation failed.", detail,
                "Check the requested version and provider, then retry.", error),
            IiError::LanguageExecutableMissing(tool, language) => Self::detailed_error(
                format!("Language executable is unavailable: {tool}"), language,
                "Check the installed slot with ii lang list and verify the toolchain installation.", error),
            IiError::OperationFailed { operation, target, detail } => Self::detailed_error(
                format!("{operation} failed: {target}"), detail,
                "Review the failure details and retry when the source is available.", error),
            IiError::ProgramFailed { program, status } => Self::detailed_error(
                format!("Program failed: {program}"), status,
                "Review the program output before retrying.", error),
            IiError::PackageAlreadyInstalled(package) => {
                UserError::new(format!("Package is already installed: {}", package), "")
                    .with_suggestion(
                        "Use ii update, choose a different slot, or remove the existing package."
                            .to_string(),
                    )
                    .with_internal(error.to_string())
            }
            IiError::RepoNotFound(repo) => {
                UserError::new(format!("Repository was not found: {}", repo), "")
                    .with_suggestion("Check the repository name and configuration.".to_string())
                    .with_internal(error.to_string())
            }
            IiError::PackageNotFoundInRepo(package, repo) => UserError::new(
                format!("Package was not found: {} (repository: {})", package, repo),
                "",
            )
            .with_suggestion("Check the package name and enabled repositories.".to_string())
            .with_internal(error.to_string()),
            IiError::PackageOperationFailed(message) => {
                // Preserve per-package failure details (failed package names
                // and per-package reasons). A concise general title is paired
                // with the message body so the user sees what failed without
                // having to consult the log file.
                let description = message.trim();
                let user_error = if description.is_empty() {
                    UserError::new("Package operation failed.", "")
                } else {
                    UserError::new("Package operation failed.", description)
                };
                user_error
                    .with_suggestion(
                        "Review the failed package(s) above and retry the command.".to_string(),
                    )
                    .with_internal(error.to_string())
            }
            IiError::InvalidDebFile(detail) => Self::detailed_error(
                "Invalid DEB package.",
                detail,
                "Verify the file is a complete Debian package and retry.",
                error,
            ),
            IiError::InvalidRpmFile(detail) => Self::detailed_error(
                "Invalid RPM package.",
                detail,
                "Verify the file is a complete RPM package and retry.",
                error,
            ),
            IiError::InvalidPackagePath(detail) => Self::detailed_error(
                "Invalid package path.",
                detail,
                "Check that the path exists and points to the requested package.",
                error,
            ),
            IiError::InvalidPath(path) => {
                UserError::new("Invalid path.", path.display().to_string())
                    .with_suggestion("Check that the path exists and is accessible.".to_string())
                    .with_internal(error.to_string())
            }
            IiError::InvalidOperation(detail) => Self::detailed_error(
                "Invalid operation.",
                detail,
                "Check the command, package source, and slot arguments.",
                error,
            ),
            IiError::ValidationError(detail)
            | IiError::InvalidSize(detail)
            | IiError::InvalidDuration(detail)
            | IiError::InvalidPackageName(detail)
            | IiError::InvalidRepoUrl(detail) => Self::detailed_error(
                "Invalid command input.",
                detail,
                "Check the package name, source, and command arguments.",
                error,
            ),
            IiError::ConfigParseError(detail) | IiError::ConfigSaveError(detail) => {
                Self::detailed_error(
                    "Configuration error.",
                    detail,
                    "Correct the ii configuration file, then run ii config check.",
                    error,
                )
            }
            IiError::ConfigNotFound(path) => Self::detailed_error(
                "Configuration file was not found.",
                path.display().to_string(),
                "Create the configuration file or select the correct --user or --system mode.",
                error,
            ),
            IiError::PolicyViolation(detail) => {
                UserError::new("Package policy blocked this operation.", detail)
                    .with_suggestion(
                        "Review the [policy] configuration and choose an allowed package or path."
                            .to_string(),
                    )
                    .with_internal(error.to_string())
            }
            IiError::SecurityError { reason, context } => Self::detailed_error(
                "Security check failed.",
                format!("{reason}: {context}"),
                "Review the package source and policy settings before retrying.",
                error,
            ),
            IiError::MissingVerification { origin, hint } => Self::detailed_error(
                "Verification required.", origin, hint, error,
            ),
            IiError::IntegrityError(detail) | IiError::VerificationFailed(detail) => {
                Self::detailed_error(
                    "Integrity check failed.",
                    detail,
                    "Verify the package source and checksum before retrying.",
                    error,
                )
            }
            IiError::CommandNotAllowed(command) => Self::detailed_error(
                "Command is blocked by policy.",
                command,
                "Update the allowed command policy only if this command is trusted.",
                error,
            ),
            IiError::UnsupportedOperation(detail) => Self::detailed_error(
                "Operation is not supported.",
                detail,
                "Choose a supported source, distribution, or operation.",
                error,
            ),
            IiError::UnsupportedDistro(detail) | IiError::PackageTypeDetectionFailed(detail) => {
                Self::detailed_error(
                    "This system or package format is not supported.",
                    detail,
                    "Choose a supported package source or distribution.",
                    error,
                )
            }
            IiError::DistroDetectionFailed => Self::detailed_error(
                "Linux distribution could not be detected.",
                error.to_string(),
                "Run ii on a supported Linux distribution or configure a supported package source.",
                error,
            ),
            IiError::BuildFailed(detail) => UserError::new("Package build failed.", detail)
                .with_suggestion(
                    "Review the build output, fix the source or build requirements, and retry."
                        .to_string(),
                )
                .with_internal(error.to_string()),
            IiError::MakepkgFailed(detail) => UserError::new("makepkg failed.", detail)
                .with_suggestion("Review the makepkg output and PKGBUILD, then retry.".to_string())
                .with_internal(error.to_string()),
            IiError::PkgbuildGenerationFailed(detail) => {
                UserError::new("PKGBUILD generation failed.", detail)
                    .with_suggestion(
                        "Review the package metadata and retry with a supported source."
                            .to_string(),
                    )
                    .with_internal(error.to_string())
            }
            IiError::VersionCheckFailed(detail) => Self::detailed_error(
                "Version check failed.",
                detail,
                "Check the package source and network connection, then retry.",
                error,
            ),
            IiError::RepoParseError(detail) => Self::detailed_error(
                "Repository configuration is invalid.",
                detail,
                "Correct the repository configuration, then run ii config check.",
                error,
            ),
            IiError::RepoAlreadyExists(repo) => Self::detailed_error(
                "Repository already exists.",
                repo,
                "Use a different repository name or remove the existing repository first.",
                error,
            ),
            IiError::KeyDetectionFailed { .. } => Self::detailed_error(
                "Repository signing key could not be detected.",
                error.to_string(),
                "Re-add the repository with its explicit --key-url.",
                error,
            ),
            IiError::NativePackageRequiresSudo(detail) | IiError::InvalidUserFlagForNative(detail) => {
                Self::detailed_error(
                    "Native package operation requires administrator privileges.",
                    detail,
                    Self::privilege_fix(command),
                    error,
                )
            }
            IiError::SudoNotRecommended(detail) => Self::detailed_error(
                "System-wide installation is not recommended for this package.",
                detail,
                "Install it without sudo and use the --user option.",
                error,
            ),
            IiError::AbortedByUser => Self::detailed_error(
                "Operation cancelled.",
                "The operation was interrupted.",
                "Run the command again when you are ready.",
                error,
            ),
            IiError::FileNotFound(path) => Self::detailed_error(
                "Required file was not found.",
                path.display().to_string(),
                "Check the path and download or create the file before retrying.",
                error,
            ),
            IiError::DatabaseError(detail) => Self::detailed_error(
                "ii database operation failed.",
                detail.to_string(),
                "Check database directory permissions and available disk space, then run ii config check.",
                error,
            ),
            IiError::JsonError(detail) => Self::detailed_error(
                "JSON data could not be read.",
                detail.to_string(),
                "Check the source data or configuration that supplied this JSON.",
                error,
            ),
            IiError::TomlParseError(detail) => Self::detailed_error(
                "TOML configuration could not be read.",
                detail.to_string(),
                "Correct the TOML syntax, then run ii config check.",
                error,
            ),
            IiError::XmlParseError(detail) => Self::detailed_error(
                "XML data could not be read.",
                detail.to_string(),
                "Check the repository metadata source and retry.",
                error,
            ),
            IiError::ThirdPartyToolError(tool, output) => Self::detailed_error(
                format!("Third-party tool failed: {tool}"),
                output,
                "Resolve the tool error shown above, then retry the command.",
                error,
            ),
            IiError::Unknown(detail) => Self::detailed_error(
                "ii encountered an unexpected error.",
                detail,
                "Retry the command. If it persists, run ii --debug and report the displayed error.",
                error,
            ),
        }
    }

    /// Transform an error when no command context is available.
    pub fn report_error(error: &IiError) -> UserError {
        Self::report_error_for_command(error, None)
    }

    /// Display an error with automatic transformation
    pub fn show_error(error: &IiError) {
        let user_error = Self::report_error(error);
        user_error.display();
    }

    /// Display an error using the command that the user invoked.
    pub fn show_error_for_command(error: &IiError, command: Option<&str>) {
        let user_error = Self::report_error_for_command(error, command);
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
    fn missing_language_and_package_have_distinct_messages() {
        let language = ErrorReporter::report_error(&IiError::LanguageNotInstalled("go".into()));
        assert_eq!(language.title, "Language is not installed: go");
        assert!(language.suggestions[0].contains("ii lang list"));

        let package = ErrorReporter::report_error(&IiError::PackageNotInstalled("go".into()));
        assert_eq!(package.title, "Package is not installed: go");
    }

    #[test]
    fn contextual_failures_preserve_target_and_detail() {
        let error = IiError::OperationFailed {
            operation: "Search".into(),
            target: "example".into(),
            detail: "offline".into(),
        };
        let report = ErrorReporter::report_error(&error);
        assert_eq!(report.title, "Search failed: example");
        assert_eq!(report.description, "offline");
        assert_eq!(error.exit_code(), 1);
    }

    #[test]
    fn test_user_error_creation() {
        let error = UserError::new("Test Error", "This is a test error")
            .with_suggestion("Try again")
            .with_internal("Internal error details");

        assert_eq!(error.title, "Test Error");
        assert_eq!(error.description, "This is a test error");
        assert_eq!(error.suggestions.len(), 1);
        assert_eq!(
            error.internal_error,
            Some("Internal error details".to_string())
        );
        assert!(error.raw_error.is_none());
    }

    #[test]
    fn detailed_policy_and_build_errors_are_actionable() {
        let policy = ErrorReporter::report_error(&IiError::PolicyViolation(
            "package firefox is blocked".to_string(),
        ));
        assert!(policy.description.contains("firefox"));
        let build =
            ErrorReporter::report_error(&IiError::BuildFailed("compiler exited 1".to_string()));
        assert!(build.description.contains("compiler exited 1"));
        assert!(build.suggestions[0].contains("build output"));
    }

    #[test]
    fn test_privilege_error_transformation() {
        let ii_error = IiError::PrivilegeError("Test permission error".to_string());
        let user_error = ErrorReporter::report_error_for_command(&ii_error, Some("refresh"));

        assert_eq!(user_error.title, "This operation requires root privileges.");
        assert!(user_error.description.contains("Test permission error"));
        assert!(!user_error.suggestions.is_empty());
        assert!(user_error
            .suggestions
            .iter()
            .any(|s| s.contains("ii refresh sys:")));
    }

    #[test]
    fn test_command_failed_lock_error_routes_to_fix_locks() {
        // Lock-file failures from apt/dpkg/pacman after Ctrl+C (or a busy PM)
        // should suggest the safe unlock path, not a generic sudo install.
        let ii_error = IiError::CommandFailed(
            "E: Could not get lock /var/lib/dpkg/lock-frontend. Are you root?".to_string(),
        );
        let user_error = ErrorReporter::report_error_for_command(&ii_error, Some("install"));

        assert!(user_error.raw_error.is_some());
        assert_eq!(
            user_error.suggestions.first().map(String::as_str),
            Some("sudo ii fix locks")
        );
        assert!(
            user_error.description.contains("interrupted operation")
                || user_error.description.contains("Ctrl+C")
        );
    }

    #[test]
    fn test_io_permission_error() {
        let io_error = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "Access denied");
        let ii_error = IiError::IoError(io_error);
        let user_error = ErrorReporter::report_error_for_command(&ii_error, Some("refresh"));

        assert_eq!(user_error.title, "Filesystem permission denied.");
        assert_eq!(user_error.description, "Access denied");
        assert!(user_error
            .suggestions
            .iter()
            .any(|s| s.contains("ii refresh sys:")));
    }

    #[test]
    fn test_self_explanatory_permission_error() {
        let ii_error = IiError::CommandFailed(
            "error: you cannot perform this operation unless you are root.".to_string(),
        );
        let user_error = ErrorReporter::report_error_for_command(&ii_error, Some("refresh"));

        // Self-explanatory errors should have raw_error set with the message
        assert!(user_error.raw_error.is_some());
        assert!(user_error
            .suggestions
            .iter()
            .any(|s| s.contains("ii refresh sys:")));
    }

    #[test]
    fn refresh_privilege_transcript_preserves_backend_context() {
        let error = IiError::CommandFailed(
            "error: you cannot perform this operation unless you are root.\npacman exited with exit status: 1"
                .to_string(),
        );
        let user_error = ErrorReporter::report_error_for_command(&error, Some("refresh"));
        let rendered: Vec<String> = user_error.rendered_lines().into_iter().collect();

        assert_eq!(
            rendered,
            vec![
                "error: you cannot perform this operation unless you are root.",
                "Error: pacman exited with exit status: 1",
                "Fix: ii refresh sys:"
            ]
        );
    }

    #[test]
    fn command_failure_does_not_duplicate_error_prefix() {
        let error = IiError::CommandFailed("Error: apt exited with exit status: 1".to_string());
        let user_error = ErrorReporter::report_error_for_command(&error, Some("update"));
        assert_eq!(
            user_error.rendered_lines()[0],
            "Error: apt exited with exit status: 1"
        );
    }

    #[test]
    fn common_error_categories_have_specific_fixes() {
        let cases = [
            (
                IiError::PackageManagerNotFound("pacman".to_string()),
                "Install the required package manager",
            ),
            (
                IiError::DownloadFailed("connection timed out".to_string()),
                "Check your network connection",
            ),
            (
                IiError::ValidationError("bad package".to_string()),
                "Check the package name",
            ),
        ];

        for (error, expected_fix) in cases {
            let user_error = ErrorReporter::report_error(&error);
            assert!(user_error.suggestions[0].contains(expected_fix));
        }
    }

    #[test]
    fn install_privilege_fix_uses_install_context() {
        let error = IiError::PrivilegeError("permission denied".to_string());
        let user_error = ErrorReporter::report_error_for_command(&error, Some("install"));

        assert_eq!(user_error.suggestions, vec!["sudo ii install <package>"]);
    }

    #[test]
    fn refresh_recognizes_common_privilege_phrases() {
        // Each phrase comes from real-world backend output (apt, dnf,
        // pacman, zypper) seen when a refresh is run without root.
        // Lock phrases (could not get lock / lock-frontend) are covered by
        // dedicated lock-routing tests; they take priority over privilege.
        let phrases = [
            "error: you cannot perform this operation unless you are root.",
            "Error: Failed to load repositories: access denied",
            "you must be root to run this command",
            "Are you root?",
            "Need root privileges to update repositories",
            "Need to be root to perform this action",
            "insufficient permissions to write repository cache",
            "Permission denied: cannot open /var/cache/apt",
        ];

        for phrase in phrases {
            let error = IiError::CommandFailed(phrase.to_string());
            let user_error = ErrorReporter::report_error_for_command(&error, Some("refresh"));
            assert_eq!(
                user_error.suggestions.first().map(String::as_str),
                Some("ii refresh sys:"),
                "phrase not recognized as privilege error: {}",
                phrase,
            );
        }
    }

    #[test]
    fn refresh_lock_error_routes_to_fix_locks() {
        let error =
            IiError::CommandFailed("E: Could not get lock /var/lib/dpkg/lock-frontend".to_string());
        let user_error = ErrorReporter::report_error_for_command(&error, Some("refresh"));
        assert_eq!(
            user_error.suggestions.first().map(String::as_str),
            Some("sudo ii fix locks"),
        );
        assert!(user_error.raw_error.is_some());
    }

    #[test]
    fn captured_lock_diagnostic_keeps_context_and_fix_locks() {
        let error = IiError::CommandFailed(
            "apt exited with exit status: 100\nE: Could not get lock /var/lib/dpkg/lock-frontend. Are you root?"
                .to_string(),
        );
        let user_error = ErrorReporter::report_error_for_command(&error, Some("refresh"));

        assert_eq!(
            user_error.raw_error.as_deref(),
            Some("error: Could not get lock /var/lib/dpkg/lock-frontend. Are you root?")
        );
        assert_eq!(user_error.title, "apt exited with exit status: 100");
        assert_eq!(
            user_error.suggestions.first().map(String::as_str),
            Some("sudo ii fix locks")
        );
    }

    #[test]
    fn pacman_unable_to_lock_database_routes_to_fix_locks() {
        let error = IiError::CommandFailed(
            "pacman exited with exit status: 1\nerror: failed to synchronize all databases (unable to lock database)"
                .to_string(),
        );
        let user_error = ErrorReporter::report_error_for_command(&error, Some("refresh"));
        assert_eq!(
            user_error.suggestions.first().map(String::as_str),
            Some("sudo ii fix locks")
        );
        assert!(user_error.raw_error.as_deref().is_some_and(|r| {
            r.contains("unable to lock") || r.contains("failed to synchronize")
        }));
    }

    #[test]
    fn remove_privilege_fix_uses_remove_context() {
        let error = IiError::PrivilegeError("permission denied".to_string());
        let user_error = ErrorReporter::report_error_for_command(&error, Some("remove"));

        // Remove must never fall back to a ii refresh sys: default.
        assert_eq!(user_error.suggestions, vec!["sudo ii remove <package>"]);
        assert!(!user_error.suggestions[0].contains("refresh"));
    }

    #[test]
    fn missing_tool_error_names_tool_and_suggests_install() {
        let error = IiError::PackageManagerNotFound("pacman".to_string());
        let user_error = ErrorReporter::report_error(&error);

        assert_eq!(
            user_error.rendered_lines(),
            vec![
                "Error: Required tool is not available: pacman".to_string(),
                "Package manager not found for: pacman".to_string(),
                "Fix: Install the required package manager or select a supported source."
                    .to_string(),
            ]
        );
    }

    #[test]
    fn network_error_suggests_checking_connection() {
        let error = IiError::DownloadFailed("connection timed out".to_string());
        let user_error = ErrorReporter::report_error(&error);

        assert_eq!(
            user_error.rendered_lines(),
            vec![
                "Error: Download failed.".to_string(),
                "connection timed out".to_string(),
                "Fix: Check your network connection and retry.".to_string(),
            ]
        );
    }

    #[test]
    fn validation_error_suggests_checking_input() {
        let error = IiError::ValidationError("bad package name".to_string());
        let user_error = ErrorReporter::report_error(&error);

        assert_eq!(
            user_error.rendered_lines(),
            vec![
                "Error: Invalid command input.".to_string(),
                "bad package name".to_string(),
                "Fix: Check the package name, source, and command arguments.".to_string(),
            ]
        );
    }

    #[test]
    fn command_failure_renders_context_once() {
        let error = IiError::CommandFailed("apt exited with exit status: 1".to_string());
        let user_error = ErrorReporter::report_error_for_command(&error, Some("update"));

        assert_eq!(
            user_error.rendered_lines(),
            vec![
                "Error: apt exited with exit status: 1".to_string(),
                "Fix: Resolve the package manager error shown above, then retry the command."
                    .to_string(),
            ]
        );
    }

    #[test]
    fn unexpected_error_keeps_its_cause_and_next_step() {
        let error = IiError::Unknown("database migration is incomplete".to_string());
        let user_error = ErrorReporter::report_error(&error);

        assert_eq!(user_error.title, "ii encountered an unexpected error.");
        assert_eq!(user_error.description, "database migration is incomplete");
        assert!(user_error.suggestions[0].contains("ii --debug"));
    }

    #[test]
    fn repository_parse_error_keeps_configuration_detail() {
        let error = IiError::RepoParseError("missing url for repo tools".to_string());
        let user_error = ErrorReporter::report_error(&error);

        assert_eq!(user_error.title, "Repository configuration is invalid.");
        assert_eq!(user_error.description, "missing url for repo tools");
        assert!(user_error.suggestions[0].contains("ii config check"));
    }

    #[test]
    fn package_not_found_reports_the_package_not_the_repository() {
        let error = IiError::PackageNotFoundInRepo("missing".to_string(), "core".to_string());
        let user_error = ErrorReporter::report_error(&error);

        assert_eq!(
            user_error.title,
            "Package was not found: missing (repository: core)"
        );
        assert!(user_error.suggestions[0].contains("package name"));
    }

    #[test]
    fn polished_style_keeps_capital_error_label() {
        let out = Output::with_style(crate::cli::output::OutputStyle::Polished);
        let user_error = UserError::new("install failed", "").with_suggestion("check inputs");

        let lines: Vec<String> = user_error
            .display_lines(&out)
            .into_iter()
            .map(|(_, line)| line)
            .collect();

        assert_eq!(
            lines,
            vec![
                "Error: install failed".to_string(),
                "Fix: check inputs".to_string(),
            ]
        );
    }

    #[test]
    fn compact_style_uses_lowercase_error_label() {
        let out = Output::with_style(crate::cli::output::OutputStyle::Compact);
        let user_error = UserError::new("install failed", "").with_suggestion("check inputs");

        let lines: Vec<String> = user_error
            .display_lines(&out)
            .into_iter()
            .map(|(_, line)| line)
            .collect();

        assert_eq!(
            lines,
            vec![
                "error: install failed".to_string(),
                "Fix: check inputs".to_string(),
            ]
        );
    }

    #[test]
    fn compact_refresh_transcript_keeps_raw_backend_text_lowercase() {
        // Raw backend text stays lowercase in both styles; only the ii fatal
        // line swaps casing with the output style. The actionable Fix label
        // stays capitalized.
        let error = IiError::CommandFailed(
            "error: you cannot perform this operation unless you are root.\npacman exited with exit status: 1"
                .to_string(),
        );
        let user_error = ErrorReporter::report_error_for_command(&error, Some("refresh"));
        let out = Output::with_style(crate::cli::output::OutputStyle::Compact);

        let lines: Vec<String> = user_error
            .display_lines(&out)
            .into_iter()
            .map(|(_, line)| line)
            .collect();

        assert_eq!(
            lines,
            vec![
                "error: you cannot perform this operation unless you are root.".to_string(),
                "error: pacman exited with exit status: 1".to_string(),
                "Fix: ii refresh sys:".to_string(),
            ]
        );
    }

    #[test]
    fn polished_refresh_transcript_preserves_capital_execution_context() {
        let error = IiError::CommandFailed(
            "error: you cannot perform this operation unless you are root.\npacman exited with exit status: 1"
                .to_string(),
        );
        let user_error = ErrorReporter::report_error_for_command(&error, Some("refresh"));
        let out = Output::with_style(crate::cli::output::OutputStyle::Polished);

        let lines: Vec<String> = user_error
            .display_lines(&out)
            .into_iter()
            .map(|(_, line)| line)
            .collect();

        assert_eq!(
            lines,
            vec![
                "error: you cannot perform this operation unless you are root.".to_string(),
                "Error: pacman exited with exit status: 1".to_string(),
                "Fix: ii refresh sys:".to_string(),
            ]
        );
    }

    // Regression: a normal "lock" substring that is NOT a package-manager
    // lock-file failure must not trigger the sudo privilege fix. Common
    // real-world examples are the `flock`/`lockfile` packages, `deadlock
    // detected`, and `block` (substring of `lock`).
    #[test]
    fn normal_messages_with_lock_substring_are_not_privilege_errors() {
        let cases = [
            "Package 'flock' not found in core",
            "deadlock detected while resolving dependencies",
            "File is already locked by another process",
        ];
        for case in cases {
            let error = IiError::CommandFailed(case.to_string());
            let user_error = ErrorReporter::report_error_for_command(&error, Some("install"));
            assert_ne!(
                user_error.suggestions.first().map(String::as_str),
                Some("sudo ii install <package>"),
                "message incorrectly routed to sudo fix: {}",
                case,
            );
            assert_ne!(
                user_error.suggestions.first().map(String::as_str),
                Some("sudo ii fix locks"),
                "message incorrectly routed to lock fix: {}",
                case,
            );
        }
    }

    // Regression: the documented package-manager lock phrases (apt/dpkg/pacman)
    // route to `sudo ii fix locks`, not a generic privilege install fix.
    #[test]
    fn recognized_lock_phrases_route_to_fix_locks() {
        let phrases = [
            "E: Could not get lock /var/lib/dpkg/lock-frontend",
            "Unable to lock the administration directory (/var/lib/dpkg/)",
            "Could not open lock file /var/lib/dpkg/lock-frontend",
            "Failed to lock /var/lib/pacman/db.lck",
            "dpkg was interrupted, you must manually run lock-frontend",
            "Could not acquire the dpkg frontend lock",
            "error: failed to synchronize all databases (unable to lock database)",
        ];
        for phrase in phrases {
            let error = IiError::CommandFailed(phrase.to_string());
            let user_error = ErrorReporter::report_error_for_command(&error, Some("install"));
            assert_eq!(
                user_error.suggestions.first().map(String::as_str),
                Some("sudo ii fix locks"),
                "phrase not recognized as lock failure: {}",
                phrase,
            );
        }
    }

    #[test]
    fn fix_command_privilege_error_suggests_sudo_fix_locks() {
        let error = IiError::PrivilegeError(
            "Removing package manager locks requires root privileges.".to_string(),
        );
        let user_error = ErrorReporter::report_error_for_command(&error, Some("fix"));
        assert_eq!(
            user_error.suggestions.first().map(String::as_str),
            Some("sudo ii fix locks"),
        );
    }

    // Regression: failed remove detail must remain visible after the
    // error-boundary unification. The reporter exposes the message body
    // (failed package names + reasons) so the user does not have to consult
    // the log file.
    #[test]
    fn package_operation_failed_remove_keeps_detail_visible() {
        let error = IiError::PackageOperationFailed(
            "Failed to remove: firefox (requires root (run with sudo))".to_string(),
        );
        let user_error = ErrorReporter::report_error_for_command(&error, Some("remove"));

        assert_eq!(user_error.title, "Package operation failed.");
        assert_eq!(
            user_error.description,
            "Failed to remove: firefox (requires root (run with sudo))"
        );
        assert!(user_error
            .suggestions
            .first()
            .map(|s| s.contains("retry"))
            .unwrap_or(false));

        let rendered: Vec<String> = user_error.rendered_lines().into_iter().collect();
        assert!(rendered
            .iter()
            .any(|line| line.contains("Failed to remove: firefox")));
    }

    // Regression: failed install multi-package detail must remain visible
    // (mirrors the remove case). The reporter exposes the failed package
    // list so the user sees what went wrong.
    #[test]
    fn package_operation_failed_install_keeps_detail_visible() {
        let error = IiError::PackageOperationFailed(
            "Failed to install: missing-pkg (PackageType::Git), other-pkg (tarball)".to_string(),
        );
        let user_error = ErrorReporter::report_error_for_command(&error, Some("install"));

        assert_eq!(user_error.title, "Package operation failed.");
        assert!(user_error
            .description
            .contains("Failed to install: missing-pkg"));
        assert!(user_error.description.contains("other-pkg"));

        let rendered: Vec<String> = user_error.rendered_lines().into_iter().collect();
        assert!(rendered
            .iter()
            .any(|line| line.contains("Failed to install: missing-pkg")));
    }

    // Regression: empty PackageOperationFailed messages do not produce a
    // blank description line.
    #[test]
    fn package_operation_failed_empty_message_omits_description() {
        let error = IiError::PackageOperationFailed("   ".to_string());
        let user_error = ErrorReporter::report_error(&error);

        assert_eq!(user_error.title, "Package operation failed.");
        assert_eq!(user_error.description, "");
        let rendered: Vec<String> = user_error.rendered_lines().into_iter().collect();
        assert_eq!(
            rendered,
            vec![
                "Error: Package operation failed.".to_string(),
                "Fix: Review the failed package(s) above and retry the command.".to_string(),
            ]
        );
    }

    // Regression: the entire user-facing error transcript routes to stderr so
    // scripts can capture clean stdout. Every display_lines() tuple must
    // carry `to_stderr = true`, including the Fix: suggestion line.
    #[test]
    fn display_lines_route_entire_transcript_to_stderr() {
        let error =
            IiError::PackageOperationFailed("Failed to install: bad-pkg (network)".to_string());
        let user_error = ErrorReporter::report_error_for_command(&error, Some("install"));
        let out = Output::with_style(crate::cli::output::OutputStyle::Polished);

        let routed = user_error.display_lines(&out);
        assert!(!routed.is_empty(), "expected at least one rendered line");
        for (to_stderr, line) in &routed {
            assert!(*to_stderr, "line not routed to stderr: {}", line);
        }

        // Sanity: the transcript still includes the title, detail, and Fix.
        let lines: Vec<&String> = routed.iter().map(|(_, line)| line).collect();
        assert!(lines
            .iter()
            .any(|line| line.starts_with("Error: Package operation failed.")));
        assert!(lines
            .iter()
            .any(|line| line.contains("Failed to install: bad-pkg")));
        assert!(lines.iter().any(|line| line.starts_with("Fix:")));
    }

    // Regression: stderr routing also holds for the compact style and for a
    // plain UserError (title + Fix only) used directly by callers.
    #[test]
    fn compact_style_full_transcript_routes_to_stderr() {
        let out = Output::with_style(crate::cli::output::OutputStyle::Compact);
        let user_error = UserError::new("install failed", "").with_suggestion("check inputs");

        for (to_stderr, _line) in user_error.display_lines(&out) {
            assert!(to_stderr, "compact line not routed to stderr");
        }
    }
}
