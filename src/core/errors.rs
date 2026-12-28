use std::io;
use std::path::PathBuf;

/// Centralized error type for all ii operations
#[derive(Debug, thiserror::Error)]
pub enum IiError {
    // --- NEW ARCHITECTURE ERRORS (Strict & Structured) ---

    // Security Actionable Errors
    #[error("Security Violation: {reason} (Context: {context})")]
    SecurityError { reason: String, context: String },

    #[error("Privilege Violation: {0}")]
    PrivilegeError(String),

    #[error("Privilege-separation tool '{tool}' not available: {context}")]
    PrivilegeToolMissing { tool: String, context: String },

    #[error("Failed to drop privileges: {reason} ({context})")]
    PrivilegeDropFailed { reason: String, context: String },

    #[error("Privilege violation in {operation}: {context}")]
    PrivilegeViolation { operation: String, context: String },

    #[error("Integrity Check Failed: {0}")]
    IntegrityError(String),

    #[error("Verification required for {origin}. {hint}")]
    MissingVerification { origin: String, hint: String },

    // --- LEGACY / EXISTING ERRORS (Maintained for compatibility) ---

    // Configuration errors
    #[error("Configuration not found at {}", .0.display())]
    ConfigNotFound(PathBuf),

    #[error("Failed to parse configuration: {0}")]
    ConfigParseError(String),

    #[error("Failed to save configuration: {0}")]
    ConfigSaveError(String),

    // Distribution detection errors
    #[error("Failed to detect Linux distribution")]
    DistroDetectionFailed,

    #[error("Unsupported distribution: {0}")]
    UnsupportedDistro(String),

    // Package manager errors
    #[error("Package manager not found for: {0}")]
    PackageManagerNotFound(String),

    #[error("Package operation failed: {0}")]
    PackageOperationFailed(String),

    #[error("Package {0} is not installed")]
    PackageNotInstalled(String),

    #[error("Language {0} is not installed")]
    LanguageNotInstalled(String),

    #[error("Language {0} is already installed")]
    LanguageAlreadyInstalled(String),

    #[error("Language operation failed: {0}")]
    LanguageOperationFailed(String),

    #[error("Executable '{0}' is unavailable for {1}")]
    LanguageExecutableMissing(String, String),

    #[error("{operation} failed for {target}: {detail}")]
    OperationFailed {
        operation: String,
        target: String,
        detail: String,
    },

    #[error("Program '{program}' exited with {status}")]
    ProgramFailed { program: String, status: String },

    #[error("Package {0} is already installed")]
    PackageAlreadyInstalled(String),

    #[error("Validation error: {0}")]
    ValidationError(String),

    /// Package or path blocked by operator policy (blocklist).
    ///
    /// Raised during install/update pre-flight before any system mutation.
    #[error("Blocked by package policy: {0}")]
    PolicyViolation(String),

    #[error("Invalid size value: {0}")]
    InvalidSize(String),

    #[error("Invalid duration value: {0}")]
    InvalidDuration(String),

    #[error("Invalid operation: {0}")]
    InvalidOperation(String),

    #[error("Invalid package name: {0}")]
    InvalidPackageName(String),

    #[error("Failed to execute sudo: {0}")]
    SudoExecutionFailed(String),

    #[error("Command '{0}' not in allowed list")]
    CommandNotAllowed(String),

    // Repository errors
    #[error("Repository not found: {0}")]
    RepoNotFound(String),

    #[error("Failed to parse repository: {0}")]
    RepoParseError(String),

    #[error("Failed to download repository metadata: {0}")]
    MetadataDownloadFailed(String),

    #[error("Package {0} not found in repository {1}")]
    PackageNotFoundInRepo(String, String),

    #[error("Repository already exists: {0}")]
    RepoAlreadyExists(String),

    #[error("Could not automatically detect GPG key for repository '{name}'.\n\nTo fix this, re-add the repository with the --key-url flag:\n\n  ii repo add {repo_type} {name} <url> --key-url <key-url>\n\nCommon key locations for this repository:\n- {base_url}/repository-key.asc\n- {base_url}/gpg-key\n- {base_url}/archive-key.asc")]
    KeyDetectionFailed {
        name: String,
        repo_type: String,
        base_url: String,
    },

    #[error("Invalid repository URL: {0}")]
    InvalidRepoUrl(String),

    #[error("Invalid .deb file: {0}")]
    InvalidDebFile(String),

    #[error("Invalid .rpm file: {0}")]
    InvalidRpmFile(String),

    #[error("Invalid package path: {0}")]
    InvalidPackagePath(String),

    #[error("Invalid path (non-UTF8): {}", .0.display())]
    InvalidPath(PathBuf),

    #[error("Unsupported operation: {0}")]
    UnsupportedOperation(String),

    // Smart User Mode errors
    #[error("Native packages (apt/pacman/dnf) require root privileges.\n\nTo install {0}, run:\n  sudo ii {0}\n\nOr use the --system flag:\n  sudo ii {0} --system")]
    NativePackageRequiresSudo(String),

    #[error("--user flag is not valid for native packages. Native packages are always system-wide.\n\nTo install {0}, run:\n  sudo ii {0}\n\nOr use the --system flag:\n  sudo ii {0} --system")]
    InvalidUserFlagForNative(String),

    #[error("WARNING: {0} is designed for user-local installation. System-wide installation may cause issues.\n\nConsider using:\n  ii {0} --user")]
    SudoNotRecommended(String),

    #[error("Operation aborted by user")]
    AbortedByUser,

    #[error("Failed to detect package type for: {0}")]
    PackageTypeDetectionFailed(String),

    // Download errors
    #[error("Download failed: {0}")]
    DownloadFailed(String),

    #[error("Version check failed: {0}")]
    VersionCheckFailed(String),

    #[error("SHA256 verification failed for {0}")]
    VerificationFailed(String),

    #[error("File not found: {}", .0.display())]
    FileNotFound(PathBuf),

    // Build errors
    #[error("Build failed: {0}")]
    BuildFailed(String),

    #[error("makepkg failed: {0}")]
    MakepkgFailed(String),

    #[error("PKGBUILD generation failed: {0}")]
    PkgbuildGenerationFailed(String),

    // Database errors
    #[error("Database error: {0}")]
    DatabaseError(#[from] rusqlite::Error),

    // IO errors
    #[error("IO error: {0}")]
    IoError(#[from] io::Error),

    // Other errors
    #[error("Command execution failed: {0}")]
    CommandFailed(String),

    #[error("JSON error: {0}")]
    JsonError(#[from] serde_json::Error),

    #[error("TOML parsing error: {0}")]
    TomlParseError(#[from] toml::de::Error),

    #[error("HTTP request error: {0}")]
    HttpError(#[from] reqwest::Error),

    #[error("XML parsing error: {0}")]
    XmlParseError(#[from] quick_xml::Error),

    #[error("Third party tool error: {0}\nOutput: {1}")]
    ThirdPartyToolError(String, String),

    #[error("Unknown error: {0}")]
    Unknown(String),
}

// Helper constructors for better ergonomics
impl IiError {
    pub fn security(reason: impl Into<String>, context: impl Into<String>) -> Self {
        IiError::SecurityError {
            reason: reason.into(),
            context: context.into(),
        }
    }

    pub fn integrity(msg: impl Into<String>) -> Self {
        IiError::IntegrityError(msg.into())
    }

    /// Map an error category to a stable process exit code.
    ///
    /// | Code | Meaning |
    /// | 0 | Success (not used here) |
    /// | 1 | General error |
    /// | 2 | Invalid usage / validation |
    /// | 3 | Package not found |
    /// | 4 | Build failed |
    /// | 5 | Download failed |
    /// | 6 | Verification failed |
    pub fn exit_code(&self) -> i32 {
        match self {
            IiError::ValidationError(_)
            | IiError::InvalidOperation(_)
            | IiError::InvalidPackageName(_)
            | IiError::InvalidSize(_)
            | IiError::InvalidDuration(_)
            | IiError::InvalidPath(_)
            | IiError::InvalidPackagePath(_)
            | IiError::InvalidRepoUrl(_)
            | IiError::InvalidDebFile(_)
            | IiError::InvalidRpmFile(_)
            | IiError::ConfigParseError(_)
            | IiError::UnsupportedOperation(_)
            | IiError::CommandNotAllowed(_)
            | IiError::AbortedByUser => 2,

            IiError::PackageNotInstalled(_)
            | IiError::LanguageNotInstalled(_)
            | IiError::PackageNotFoundInRepo(_, _)
            | IiError::RepoNotFound(_)
            | IiError::FileNotFound(_)
            | IiError::ConfigNotFound(_) => 3,

            IiError::BuildFailed(_)
            | IiError::MakepkgFailed(_)
            | IiError::PkgbuildGenerationFailed(_) => 4,

            IiError::DownloadFailed(_)
            | IiError::MetadataDownloadFailed(_)
            | IiError::HttpError(_) => 5,

            IiError::VerificationFailed(_) | IiError::IntegrityError(_) => 6,
            IiError::MissingVerification { .. } => 26,

            _ => 1,
        }
    }
}

/// Result type alias for ii operations
pub type Result<T> = std::result::Result<T, IiError>;

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error as StdError;

    #[test]
    fn display_matches_legacy_messages() {
        let cases = [
            (IiError::DistroDetectionFailed, "Failed to detect Linux distribution"),
            (IiError::AbortedByUser, "Operation aborted by user"),
            (IiError::PrivilegeError("VALUE".into()), "Privilege Violation: VALUE"),
            (IiError::IntegrityError("VALUE".into()), "Integrity Check Failed: VALUE"),
            (IiError::ConfigParseError("VALUE".into()), "Failed to parse configuration: VALUE"),
            (IiError::ConfigSaveError("VALUE".into()), "Failed to save configuration: VALUE"),
            (IiError::UnsupportedDistro("VALUE".into()), "Unsupported distribution: VALUE"),
            (IiError::PackageManagerNotFound("VALUE".into()), "Package manager not found for: VALUE"),
            (IiError::PackageOperationFailed("VALUE".into()), "Package operation failed: VALUE"),
            (IiError::PackageNotInstalled("VALUE".into()), "Package VALUE is not installed"),
            (IiError::PackageAlreadyInstalled("VALUE".into()), "Package VALUE is already installed"),
            (IiError::ValidationError("VALUE".into()), "Validation error: VALUE"),
            (IiError::PolicyViolation("VALUE".into()), "Blocked by package policy: VALUE"),
            (IiError::InvalidSize("VALUE".into()), "Invalid size value: VALUE"),
            (IiError::InvalidDuration("VALUE".into()), "Invalid duration value: VALUE"),
            (IiError::InvalidOperation("VALUE".into()), "Invalid operation: VALUE"),
            (IiError::InvalidPackageName("VALUE".into()), "Invalid package name: VALUE"),
            (IiError::SudoExecutionFailed("VALUE".into()), "Failed to execute sudo: VALUE"),
            (IiError::CommandNotAllowed("VALUE".into()), "Command 'VALUE' not in allowed list"),
            (IiError::RepoNotFound("VALUE".into()), "Repository not found: VALUE"),
            (IiError::RepoParseError("VALUE".into()), "Failed to parse repository: VALUE"),
            (IiError::MetadataDownloadFailed("VALUE".into()), "Failed to download repository metadata: VALUE"),
            (IiError::RepoAlreadyExists("VALUE".into()), "Repository already exists: VALUE"),
            (IiError::InvalidRepoUrl("VALUE".into()), "Invalid repository URL: VALUE"),
            (IiError::InvalidDebFile("VALUE".into()), "Invalid .deb file: VALUE"),
            (IiError::InvalidRpmFile("VALUE".into()), "Invalid .rpm file: VALUE"),
            (IiError::InvalidPackagePath("VALUE".into()), "Invalid package path: VALUE"),
            (IiError::UnsupportedOperation("VALUE".into()), "Unsupported operation: VALUE"),
            (IiError::NativePackageRequiresSudo("VALUE".into()), "Native packages (apt/pacman/dnf) require root privileges.\n\nTo install VALUE, run:\n  sudo ii VALUE\n\nOr use the --system flag:\n  sudo ii VALUE --system"),
            (IiError::InvalidUserFlagForNative("VALUE".into()), "--user flag is not valid for native packages. Native packages are always system-wide.\n\nTo install VALUE, run:\n  sudo ii VALUE\n\nOr use the --system flag:\n  sudo ii VALUE --system"),
            (IiError::SudoNotRecommended("VALUE".into()), "WARNING: VALUE is designed for user-local installation. System-wide installation may cause issues.\n\nConsider using:\n  ii VALUE --user"),
            (IiError::PackageTypeDetectionFailed("VALUE".into()), "Failed to detect package type for: VALUE"),
            (IiError::DownloadFailed("VALUE".into()), "Download failed: VALUE"),
            (IiError::VersionCheckFailed("VALUE".into()), "Version check failed: VALUE"),
            (IiError::VerificationFailed("VALUE".into()), "SHA256 verification failed for VALUE"),
            (IiError::BuildFailed("VALUE".into()), "Build failed: VALUE"),
            (IiError::MakepkgFailed("VALUE".into()), "makepkg failed: VALUE"),
            (IiError::PkgbuildGenerationFailed("VALUE".into()), "PKGBUILD generation failed: VALUE"),
            (IiError::CommandFailed("VALUE".into()), "Command execution failed: VALUE"),
            (IiError::Unknown("VALUE".into()), "Unknown error: VALUE"),
            (IiError::PackageNotFoundInRepo("FIRST".into(), "SECOND".into()), "Package FIRST not found in repository SECOND"),
            (IiError::ThirdPartyToolError("FIRST".into(), "SECOND".into()), "Third party tool error: FIRST\nOutput: SECOND"),
            (IiError::SecurityError { reason: "REASON".into(), context: "CONTEXT".into() }, "Security Violation: REASON (Context: CONTEXT)"),
            (IiError::PrivilegeToolMissing { tool: "TOOL".into(), context: "CONTEXT".into() }, "Privilege-separation tool 'TOOL' not available: CONTEXT"),
            (IiError::PrivilegeDropFailed { reason: "REASON".into(), context: "CONTEXT".into() }, "Failed to drop privileges: REASON (CONTEXT)"),
            (IiError::PrivilegeViolation { operation: "OPERATION".into(), context: "CONTEXT".into() }, "Privilege violation in OPERATION: CONTEXT"),
            (IiError::KeyDetectionFailed { name: "NAME".into(), repo_type: "REPO_TYPE".into(), base_url: "BASE_URL".into() }, "Could not automatically detect GPG key for repository 'NAME'.\n\nTo fix this, re-add the repository with the --key-url flag:\n\n  ii repo add REPO_TYPE NAME <url> --key-url <key-url>\n\nCommon key locations for this repository:\n- BASE_URL/repository-key.asc\n- BASE_URL/gpg-key\n- BASE_URL/archive-key.asc"),
            (IiError::MissingVerification { origin: "SRC".into(), hint: "HINT".into() }, "Verification required for SRC. HINT"),
            (IiError::ConfigNotFound("path".into()), "Configuration not found at path"),
            (IiError::InvalidPath("path".into()), "Invalid path (non-UTF8): path"),
            (IiError::FileNotFound("path".into()), "File not found: path"),
        ];
        for (error, expected) in cases {
            assert_eq!(error.to_string(), expected, "{error:?}");
            assert!(error.source().is_none(), "{error:?}");
        }
    }

    #[test]
    fn wrapped_errors_preserve_sources_and_conversions() {
        fn check<E: StdError + 'static>(error: E, prefix: &str)
        where
            IiError: From<E>,
        {
            let expected = error.to_string();
            let wrapped = IiError::from(error);
            assert_eq!(wrapped.to_string(), format!("{prefix}: {expected}"));
            assert!(wrapped.source().unwrap().is::<E>());
        }

        check(rusqlite::Error::InvalidQuery, "Database error");
        check(io::Error::other("io"), "IO error");
        check(
            serde_json::from_str::<serde_json::Value>("{").unwrap_err(),
            "JSON error",
        );
        check(
            toml::from_str::<toml::Value>("=").unwrap_err(),
            "TOML parsing error",
        );
        check(
            quick_xml::Error::from(io::Error::other("xml")),
            "XML parsing error",
        );
    }

    #[tokio::test]
    async fn http_error_preserves_source_and_conversion() {
        let error = reqwest::Client::new().get("not a url").build().unwrap_err();
        let expected = error.to_string();
        let wrapped: IiError = error.into();
        assert_eq!(
            wrapped.to_string(),
            format!("HTTP request error: {expected}")
        );
        assert!(wrapped.source().unwrap().is::<reqwest::Error>());
    }

    #[test]
    fn display_security_and_key_detection() {
        let err = IiError::security("bad", "ctx");
        assert_eq!(err.to_string(), "Security Violation: bad (Context: ctx)");

        let key = IiError::KeyDetectionFailed {
            name: "repo".into(),
            repo_type: "apt".into(),
            base_url: "https://example.com".into(),
        };
        let s = key.to_string();
        assert!(s.contains("Could not automatically detect GPG key for repository 'repo'"));
        assert!(s.contains("ii repo add apt repo <url> --key-url <key-url>"));
        assert!(s.contains("https://example.com/repository-key.asc"));
    }

    #[test]
    fn from_io_preserves_source() {
        let io_err = io::Error::new(io::ErrorKind::NotFound, "missing");
        let err: IiError = io_err.into();
        assert!(matches!(err, IiError::IoError(_)));
        assert!(err.source().is_some());
    }
}
