//! Unit tests for error handling

use ii::error::IiError;
use std::path::PathBuf;

#[test]
fn test_error_messages() {
    let config_not_found = IiError::ConfigNotFound(PathBuf::from("/nonexistent/config"));
    assert_eq!(
        format!("{}", config_not_found),
        "Configuration not found at /nonexistent/config"
    );

    let distro_error = IiError::UnsupportedDistro("UnknownOS".to_string());
    assert_eq!(
        format!("{}", distro_error),
        "Unsupported distribution: UnknownOS"
    );

    let package_not_found = IiError::PackageNotFoundInRepo("test-pkg".to_string(), "test-repo".to_string());
    assert_eq!(
        format!("{}", package_not_found),
        "Package test-pkg not found in repository test-repo"
    );
}

#[test]
fn test_file_not_found_error() {
    let file_not_found = IiError::FileNotFound(PathBuf::from("/nonexistent/file"));
    assert_eq!(
        format!("{}", file_not_found),
        "File not found: /nonexistent/file"
    );
}

#[test]
fn test_verification_failed_error() {
    let verify_error = IiError::VerificationFailed("checksum mismatch".to_string());
    assert_eq!(
        format!("{}", verify_error),
        "SHA256 verification failed for checksum mismatch"
    );
}
