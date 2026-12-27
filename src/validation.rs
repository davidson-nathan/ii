use crate::core::errors::{IiError, Result};
use crate::infra::download::validate_download_url;
/// Security validator for external inputs
pub struct InputValidator;

impl InputValidator {
    /// Validate a network download URL (HTTPS only by default; see `II_ALLOW_HTTP`).
    pub fn validate_download_url(url: &str) -> Result<()> {
        validate_download_url(url)
    }

    /// Strictly validate a package name against a whitelist regex
    pub fn validate_package_name(name: &str) -> Result<()> {
        if name.is_empty() {
            return Err(IiError::SecurityError {
                reason: "Package name cannot be empty".to_string(),
                context: "Input Validation".to_string(),
            });
        }

        // Block path traversal explicitly (redundant with regex but good for depth)
        if name.contains("..") || name.contains('/') || name.contains('\\') {
            return Err(IiError::SecurityError {
                reason: "Package name contains invalid path characters".to_string(),
                context: name.to_string(),
            });
        }

        if !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'+' | b'.'))
        {
            return Err(IiError::SecurityError {
                reason: format!(
                    "Package name '{}' contains invalid characters. Allowed: [a-zA-Z0-9-_+.]",
                    name
                ),
                context: "Input Validation".to_string(),
            });
        }

        Ok(())
    }

    /// Sanitize a filename to be safe for filesystem operations
    /// Returns the sanitized string
    pub fn sanitize_filename(filename: &str) -> String {
        // Replace invalid chars with underscore
        filename
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '.' || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::download::validate_download_url_with_allow_http;

    #[test]
    fn test_valid_names() {
        assert!(InputValidator::validate_package_name("package-name").is_ok());
        assert!(InputValidator::validate_package_name("pkg_1.2").is_ok());
        assert!(InputValidator::validate_package_name("cpp+").is_ok());
    }

    #[test]
    fn test_invalid_names() {
        assert!(InputValidator::validate_package_name("pkg name").is_err()); // space
        assert!(InputValidator::validate_package_name("pkg/name").is_err()); // slash
        assert!(InputValidator::validate_package_name("pkg;rm").is_err()); // injection
        assert!(InputValidator::validate_package_name("..").is_err()); // traversal
    }

    #[test]
    fn download_url_validator_rejects_http_by_default() {
        let result = validate_download_url_with_allow_http("http://example.com/a", false);
        assert!(result.is_err());
    }
}
