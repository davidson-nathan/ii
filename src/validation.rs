use regex::Regex;
use lazy_static::lazy_static;
use crate::core::errors::{IiError, Result};

lazy_static! {
    /// Whitelist for package names: alphanumeric, -, _, +, .
    static ref PACKAGE_NAME_REGEX: Regex = Regex::new(r"^[a-zA-Z0-9\-_+\.]+$").unwrap();
    
    /// Whitelist for version numbers: alphanumeric, -, _, ., +, ~, :
    static ref VERSION_REGEX: Regex = Regex::new(r"^[a-zA-Z0-9\-_+\.:~]+$").unwrap();
    
    /// Basic validation for URLs (very permissive but ensures protocol)
    static ref URL_REGEX: Regex = Regex::new(r"^(https?|ftp|git)://[^\s/$.?#].[^\s]*$").unwrap();
}

/// Security validator for external inputs
pub struct InputValidator;

impl InputValidator {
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

        if !PACKAGE_NAME_REGEX.is_match(name) {
             return Err(IiError::SecurityError {
                reason: format!("Package name '{}' contains invalid characters. Allowed: [a-zA-Z0-9-_+.]", name),
                context: "Input Validation".to_string(),
            });
        }

        Ok(())
    }

    /// Validate a version string
    #[allow(dead_code)]
    pub fn validate_version(version: &str) -> Result<()> {
        if version.is_empty() {
            return Ok(()); // Empty version is sometimes valid (unspecified)
        }

        if !VERSION_REGEX.is_match(version) {
             return Err(IiError::SecurityError {
                reason: format!("Version string '{}' contains invalid characters", version),
                context: "Input Validation".to_string(),
            });
        }
        Ok(())
    }

    /// Validate a URL strictly
    #[allow(dead_code)]
    pub fn validate_url(url: &str) -> Result<()> {
         if !URL_REGEX.is_match(url) {
             return Err(IiError::SecurityError {
                reason: format!("Invalid or unsafe URL format: {}", url),
                context: "Input Validation".to_string(),
            });
        }
        Ok(())
    }

    /// Sanitize a filename to be safe for filesystem operations
    /// Returns the sanitized string
    #[allow(dead_code)]
    pub fn sanitize_filename(filename: &str) -> String {
        // Replace invalid chars with underscore
        filename.chars()
            .map(|c| if c.is_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn test_urls() {
        assert!(InputValidator::validate_url("https://example.com/file.tar.gz").is_ok());
        assert!(InputValidator::validate_url("javascript:alert(1)").is_err());
    }
}
