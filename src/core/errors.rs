use std::error::Error as StdError;
use std::fmt;
use std::io;
use std::path::PathBuf;

/// Centralized error type for all ii operations
#[derive(Debug)]
pub enum IiError {
    // --- NEW ARCHITECTURE ERRORS (Strict & Structured) ---

    // Security Actionable Errors
    SecurityError {
        reason: String,
        context: String,
    },

    PrivilegeError(String),

    PrivilegeToolMissing {
        tool: String,
        context: String,
    },

    PrivilegeDropFailed {
        reason: String,
        context: String,
    },

    PrivilegeViolation {
        operation: String,
        context: String,
    },

    IntegrityError(String),

    MissingVerification {
        source: String,
        hint: String,
    },

    // --- LEGACY / EXISTING ERRORS (Maintained for compatibility) ---

    // Configuration errors
    ConfigNotFound(PathBuf),

    ConfigParseError(String),

    ConfigSaveError(String),

    // Distribution detection errors
    DistroDetectionFailed,

    UnsupportedDistro(String),

    // Package manager errors
    PackageManagerNotFound(String),

    PackageOperationFailed(String),

    PackageNotInstalled(String),

    PackageAlreadyInstalled(String),

    ValidationError(String),

    /// Package or path blocked by operator policy (blocklist).
    ///
    /// Raised during install/update pre-flight before any system mutation.
    PolicyViolation(String),

    InvalidSize(String),

    InvalidDuration(String),

    InvalidOperation(String),

    InvalidPackageName(String),

    SudoExecutionFailed(String),

    CommandNotAllowed(String),

    // Repository errors
    RepoNotFound(String),

    RepoParseError(String),

    MetadataDownloadFailed(String),

    PackageNotFoundInRepo(String, String),

    RepoAlreadyExists(String),

    KeyDetectionFailed {
        name: String,
        repo_type: String,
        base_url: String,
    },

    InvalidRepoUrl(String),

    InvalidDebFile(String),

    InvalidRpmFile(String),

    InvalidPackagePath(String),

    InvalidPath(PathBuf),

    UnsupportedOperation(String),

    // Smart User Mode errors
    NativePackageRequiresSudo(String),

    InvalidUserFlagForNative(String),

    SudoNotRecommended(String),

    AbortedByUser,

    PackageTypeDetectionFailed(String),

    // Download errors
    DownloadFailed(String),

    VersionCheckFailed(String),

    VerificationFailed(String),

    FileNotFound(PathBuf),

    // Build errors
    BuildFailed(String),

    MakepkgFailed(String),

    PkgbuildGenerationFailed(String),

    // Database errors
    DatabaseError(rusqlite::Error),

    // IO errors
    IoError(io::Error),

    // Other errors
    CommandFailed(String),

    JsonError(serde_json::Error),

    TomlParseError(toml::de::Error),

    HttpError(reqwest::Error),

    XmlParseError(quick_xml::Error),

    ThirdPartyToolError(String, String),

    Unknown(String),
}

impl fmt::Display for IiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IiError::SecurityError { reason, context } => {
                write!(
                    f,
                    "Security Violation: {} (Context: {})",
                    reason, context
                )
            }
            IiError::PrivilegeError(msg) => write!(f, "Privilege Violation: {}", msg),
            IiError::PrivilegeToolMissing { tool, context } => write!(
                f,
                "Privilege-separation tool '{}' not available: {}",
                tool, context
            ),
            IiError::PrivilegeDropFailed { reason, context } => {
                write!(f, "Failed to drop privileges: {} ({})", reason, context)
            }
            IiError::PrivilegeViolation { operation, context } => {
                write!(
                    f,
                    "Privilege violation in {}: {}",
                    operation, context
                )
            }
            IiError::IntegrityError(msg) => write!(f, "Integrity Check Failed: {}", msg),
            IiError::MissingVerification { source, hint } => write!(f, "Verification required for {source}. {hint}"),
            IiError::ConfigNotFound(path) => {
                write!(f, "Configuration not found at {}", path.display())
            }
            IiError::ConfigParseError(msg) => write!(f, "Failed to parse configuration: {}", msg),
            IiError::ConfigSaveError(msg) => write!(f, "Failed to save configuration: {}", msg),
            IiError::DistroDetectionFailed => {
                write!(f, "Failed to detect Linux distribution")
            }
            IiError::UnsupportedDistro(msg) => write!(f, "Unsupported distribution: {}", msg),
            IiError::PackageManagerNotFound(msg) => {
                write!(f, "Package manager not found for: {}", msg)
            }
            IiError::PackageOperationFailed(msg) => {
                write!(f, "Package operation failed: {}", msg)
            }
            IiError::PackageNotInstalled(name) => write!(f, "Package {} is not installed", name),
            IiError::PackageAlreadyInstalled(name) => {
                write!(f, "Package {} is already installed", name)
            }
            IiError::ValidationError(msg) => write!(f, "Validation error: {}", msg),
            IiError::PolicyViolation(msg) => write!(f, "Blocked by package policy: {}", msg),
            IiError::InvalidSize(msg) => write!(f, "Invalid size value: {}", msg),
            IiError::InvalidDuration(msg) => write!(f, "Invalid duration value: {}", msg),
            IiError::InvalidOperation(msg) => write!(f, "Invalid operation: {}", msg),
            IiError::InvalidPackageName(msg) => write!(f, "Invalid package name: {}", msg),
            IiError::SudoExecutionFailed(msg) => write!(f, "Failed to execute sudo: {}", msg),
            IiError::CommandNotAllowed(cmd) => {
                write!(f, "Command '{}' not in allowed list", cmd)
            }
            IiError::RepoNotFound(msg) => write!(f, "Repository not found: {}", msg),
            IiError::RepoParseError(msg) => write!(f, "Failed to parse repository: {}", msg),
            IiError::MetadataDownloadFailed(msg) => {
                write!(f, "Failed to download repository metadata: {}", msg)
            }
            IiError::PackageNotFoundInRepo(pkg, repo) => {
                write!(f, "Package {} not found in repository {}", pkg, repo)
            }
            IiError::RepoAlreadyExists(msg) => write!(f, "Repository already exists: {}", msg),
            IiError::KeyDetectionFailed {
                name,
                repo_type,
                base_url,
            } => write!(
                f,
                "Could not automatically detect GPG key for repository '{}'.\n\n\
           To fix this, re-add the repository with the --key-url flag:\n\
           \n  ii repo add {} {} <url> --key-url <key-url>\n\n\
           Common key locations for this repository:\n\
           - {}/repository-key.asc\n\
           - {}/gpg-key\n\
           - {}/archive-key.asc",
                name, repo_type, name, base_url, base_url, base_url
            ),
            IiError::InvalidRepoUrl(msg) => write!(f, "Invalid repository URL: {}", msg),
            IiError::InvalidDebFile(msg) => write!(f, "Invalid .deb file: {}", msg),
            IiError::InvalidRpmFile(msg) => write!(f, "Invalid .rpm file: {}", msg),
            IiError::InvalidPackagePath(msg) => write!(f, "Invalid package path: {}", msg),
            IiError::InvalidPath(path) => {
                write!(f, "Invalid path (non-UTF8): {}", path.display())
            }
            IiError::UnsupportedOperation(msg) => write!(f, "Unsupported operation: {}", msg),
            IiError::NativePackageRequiresSudo(name) => write!(
                f,
                "Native packages (apt/pacman/dnf) require root privileges.\n\nTo install {}, run:\n  sudo ii {}\n\nOr use the --system flag:\n  sudo ii {} --system",
                name, name, name
            ),
            IiError::InvalidUserFlagForNative(name) => write!(
                f,
                "--user flag is not valid for native packages. Native packages are always system-wide.\n\nTo install {}, run:\n  sudo ii {}\n\nOr use the --system flag:\n  sudo ii {} --system",
                name, name, name
            ),
            IiError::SudoNotRecommended(name) => write!(
                f,
                "WARNING: {} is designed for user-local installation. System-wide installation may cause issues.\n\nConsider using:\n  ii {} --user",
                name, name
            ),
            IiError::AbortedByUser => write!(f, "Operation aborted by user"),
            IiError::PackageTypeDetectionFailed(msg) => {
                write!(f, "Failed to detect package type for: {}", msg)
            }
            IiError::DownloadFailed(msg) => write!(f, "Download failed: {}", msg),
            IiError::VersionCheckFailed(msg) => write!(f, "Version check failed: {}", msg),
            IiError::VerificationFailed(name) => {
                write!(f, "SHA256 verification failed for {}", name)
            }
            IiError::FileNotFound(path) => write!(f, "File not found: {}", path.display()),
            IiError::BuildFailed(msg) => write!(f, "Build failed: {}", msg),
            IiError::MakepkgFailed(msg) => write!(f, "makepkg failed: {}", msg),
            IiError::PkgbuildGenerationFailed(msg) => {
                write!(f, "PKGBUILD generation failed: {}", msg)
            }
            IiError::DatabaseError(e) => write!(f, "Database error: {}", e),
            IiError::IoError(e) => write!(f, "IO error: {}", e),
            IiError::CommandFailed(msg) => write!(f, "Command execution failed: {}", msg),
            IiError::JsonError(e) => write!(f, "JSON error: {}", e),
            IiError::TomlParseError(e) => write!(f, "TOML parsing error: {}", e),
            IiError::HttpError(e) => write!(f, "HTTP request error: {}", e),
            IiError::XmlParseError(e) => write!(f, "XML parsing error: {}", e),
            IiError::ThirdPartyToolError(tool, output) => {
                write!(f, "Third party tool error: {}\nOutput: {}", tool, output)
            }
            IiError::Unknown(msg) => write!(f, "Unknown error: {}", msg),
        }
    }
}

impl StdError for IiError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            IiError::DatabaseError(e) => Some(e),
            IiError::IoError(e) => Some(e),
            IiError::JsonError(e) => Some(e),
            IiError::TomlParseError(e) => Some(e),
            IiError::HttpError(e) => Some(e),
            IiError::XmlParseError(e) => Some(e),
            _ => None,
        }
    }
}

impl From<rusqlite::Error> for IiError {
    fn from(error: rusqlite::Error) -> Self {
        Self::DatabaseError(error)
    }
}

impl From<io::Error> for IiError {
    fn from(error: io::Error) -> Self {
        Self::IoError(error)
    }
}

impl From<serde_json::Error> for IiError {
    fn from(error: serde_json::Error) -> Self {
        Self::JsonError(error)
    }
}

impl From<toml::de::Error> for IiError {
    fn from(error: toml::de::Error) -> Self {
        Self::TomlParseError(error)
    }
}

impl From<reqwest::Error> for IiError {
    fn from(error: reqwest::Error) -> Self {
        Self::HttpError(error)
    }
}

impl From<quick_xml::Error> for IiError {
    fn from(error: quick_xml::Error) -> Self {
        Self::XmlParseError(error)
    }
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
