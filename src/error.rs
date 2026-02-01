use std::io;
use std::path::PathBuf;
use thiserror::Error;

/// Centralized error type for all ii operations
#[derive(Error, Debug)]
pub enum IiError {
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

    #[error("Invalid repository URL: {0}")]
    InvalidRepoUrl(String),

    // Smart User Mode errors
    #[error("Native packages (apt/pacman/dnf) require root privileges. Run: sudo ii install {0}")]
    NativePackageRequiresSudo(String),

    #[error("--user flag is not valid for native packages. Native packages are always system-wide. Run: sudo ii install {0}")]
    InvalidUserFlagForNative(String),

    #[error("WARNING: {0} is designed for user-local installation. System-wide installation may cause issues.")]
    SudoNotRecommended(String),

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

    #[error("Unknown error: {0}")]
    Unknown(String),
}

/// Result type alias for ii operations
pub type Result<T> = std::result::Result<T, IiError>;
