//! Shared path manipulation utilities
//!
//! This module provides reusable functions for common path operations
//! such as expanding home directory tilde notation.

use std::path::{Path, PathBuf};

/// Expand leading ~ to home directory (String version)
///
/// This function converts a path string that starts with ~/ to the user's
/// home directory. If the HOME environment variable is not set, the path
/// is returned unchanged.
///
/// # Arguments
/// * `path` - The path string to expand
///
/// # Returns
/// * Expanded path string with ~ replaced by home directory
///
/// # Example
/// ```no_run
/// use crate::infra::path::expand_tilde;
///
/// let path = expand_tilde("~/Documents");
/// assert!(path.contains("/home/"));
/// ```
pub fn expand_tilde(path: &str) -> String {
    if let Some(stripped) = path.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(stripped)
                .to_string_lossy()
                .to_string();
        }
    }
    path.to_string()
}

/// Expand leading ~ to home directory (PathBuf version)
///
/// This function converts a path that starts with ~ to the user's home
/// directory. If the HOME environment variable is not set, the path is
/// returned unchanged.
///
/// # Arguments
/// * `path` - The path to expand
///
/// # Returns
/// * Expanded PathBuf with ~ replaced by home directory
///
/// # Example
/// ```no_run
/// use std::path::Path;
/// use crate::infra::path::expand_tilde_path;
///
/// let path = Path::new("~/Documents");
/// let expanded = expand_tilde_path(path);
/// assert!(expanded.to_string_lossy().contains("/home/"));
/// ```
pub fn expand_tilde_path(path: &Path) -> PathBuf {
    if path.starts_with("~") {
        if let Some(home) = std::env::var_os("HOME") {
            // Convert to string, strip ~, then join
            let path_str = path.to_string_lossy();
            if path_str.len() > 1 {
                return PathBuf::from(home).join(&path_str[1..]);
            } else {
                return PathBuf::from(home);
            }
        }
    }
    path.to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_expand_tilde_with_home() {
        // This test requires HOME to be set
        if std::env::var("HOME").is_ok() {
            let result = expand_tilde("~/test");
            assert!(!result.starts_with("~/"));
            assert!(result.contains("test"));
        }
    }

    #[test]
    fn test_expand_tilde_without_tilde() {
        let result = expand_tilde("/absolute/path");
        assert_eq!(result, "/absolute/path");
    }

    #[test]
    fn test_expand_tilde_relative() {
        let result = expand_tilde("relative/path");
        assert_eq!(result, "relative/path");
    }

    #[test]
    fn test_expand_tilde_path() {
        if std::env::var("HOME").is_ok() {
            let path = Path::new("~/test");
            let result = expand_tilde_path(path);
            assert!(!result.starts_with("~"));
            assert!(result.to_string_lossy().contains("test"));
        }
    }
}
