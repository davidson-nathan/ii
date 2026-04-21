use std::io;
use std::path::PathBuf;
use thiserror::Error;

/// Centralized error type for all ii operations
#[derive(Error, Debug)]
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

    // --- LEGACY / EXISTING ERRORS (Maintained for compatibility) ---

    // Configuration errors
    #[error("Configuration not found at {0}")]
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

    #[error("Package {0} is already installed")]
    PackageAlreadyInstalled(String),

    #[error("Validation error: {0}")]
    ValidationError(String),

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

    #[error(
        "Could not automatically detect GPG key for repository '{name}'.\n\n\
           To fix this, re-add the repository with the --key-url flag:\n\
           \n  ii repo add {repo_type} {name} <url> --key-url <key-url>\n\n\
           Common key locations for this repository:\n\
           - {base_url}/repository-key.asc\n\
           - {base_url}/gpg-key\n\
           - {base_url}/archive-key.asc"
    )]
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

    #[error("Invalid path (non-UTF8): {0}")]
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

    #[error("File not found: {0}")]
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

    #[error("JSON parsing error: {0}")]
    JsonParseError(#[from] serde_json::Error),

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
}

/// Result type alias for ii operations
pub type Result<T> = std::result::Result<T, IiError>;

#[cfg(test)]
mod tests {
    use super::IiError;
    use std::path::PathBuf;

    #[test]
    fn error_messages_cover_common_project_contracts() {
        assert_eq!(
            IiError::ConfigNotFound(PathBuf::from("/nonexistent/config")).to_string(),
            "Configuration not found at /nonexistent/config"
        );
        assert_eq!(
            IiError::UnsupportedDistro("UnknownOS".to_string()).to_string(),
            "Unsupported distribution: UnknownOS"
        );
        assert_eq!(
            IiError::PackageNotFoundInRepo("test-pkg".to_string(), "test-repo".to_string())
                .to_string(),
            "Package test-pkg not found in repository test-repo"
        );
    }

    #[test]
    fn error_messages_cover_file_and_verification_failures() {
        assert_eq!(
            IiError::FileNotFound(PathBuf::from("/nonexistent/file")).to_string(),
            "File not found: /nonexistent/file"
        );
        assert_eq!(
            IiError::VerificationFailed("checksum mismatch".to_string()).to_string(),
            "SHA256 verification failed for checksum mismatch"
        );
    }
}
