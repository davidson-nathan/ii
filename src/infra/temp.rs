//! Temporary directory utilities
//!
//! This module provides convenience functions for creating temporary directories
//! with consistent error handling.

use crate::core::errors::{IiError, Result};
use std::path::Path;

/// Create a temporary directory
///
/// This is a convenience wrapper for [`tempfile::TempDir::new()`]
/// that converts [`std::io::Error`] to [`IiError::IoError`].
///
/// # Example
/// ```no_run
/// use ii::infra::temp::create_temp_dir;
///
/// fn main() -> Result<(), ii::core::errors::IiError> {
///     let temp_dir = create_temp_dir()?;
///     let path = temp_dir.path();
///     // Use temp directory...
///     // temp_dir is automatically deleted when it goes out of scope
///     Ok(())
/// }
/// ```
pub fn create_temp_dir() -> Result<tempfile::TempDir> {
    tempfile::TempDir::new().map_err(IiError::IoError)
}

/// Create a temporary directory with a prefix
///
/// This is a convenience wrapper for [`tempfile::TempDir::with_prefix()`]
/// that converts [`std::io::Error`] to [`IiError::IoError`].
///
/// # Arguments
/// * `prefix` - A prefix to use for the directory name
///
/// # Example
/// ```no_run
/// use ii::infra::temp::create_temp_dir_with_prefix;
///
/// fn main() -> Result<(), ii::core::errors::IiError> {
///     let temp_dir = create_temp_dir_with_prefix("myapp")?;
///     println!("Created: {:?}", temp_dir.path());
///     Ok(())
/// }
/// ```
pub fn create_temp_dir_with_prefix(prefix: &str) -> Result<tempfile::TempDir> {
    tempfile::TempDir::with_prefix(prefix).map_err(IiError::IoError)
}

/// Create a temporary directory inside a specific parent directory
///
/// This is a convenience wrapper for [`tempfile::TempDir::new_in()`]
/// that converts [`std::io::Error`] to [`IiError::IoError`].
///
/// # Arguments
/// * `parent` - The parent directory for the temporary directory
///
/// # Example
/// ```no_run
/// use ii::infra::temp::create_temp_dir_in;
/// use std::path::Path;
///
/// fn main() -> Result<(), ii::core::errors::IiError> {
///     let parent = Path::new("/tmp");
///     let temp_dir = create_temp_dir_in(parent)?;
///     println!("Created in /tmp: {:?}", temp_dir.path());
///     Ok(())
/// }
/// ```
pub fn create_temp_dir_in(parent: &Path) -> Result<tempfile::TempDir> {
    tempfile::TempDir::new_in(parent).map_err(IiError::IoError)
}

/// Create a temporary directory inside a specific parent directory with a prefix
///
/// This is a convenience wrapper for [`tempfile::TempDir::with_prefix_in()`]
/// that converts [`std::io::Error`] to [`IiError::IoError`].
///
/// # Arguments
/// * `prefix` - A prefix to use for the directory name
/// * `parent` - The parent directory for the temporary directory
///
/// # Example
/// ```no_run
/// use ii::infra::temp::create_temp_dir_with_prefix_in;
/// use std::path::Path;
///
/// fn main() -> Result<(), ii::core::errors::IiError> {
///     let parent = Path::new("/tmp");
///     let temp_dir = create_temp_dir_with_prefix_in("myapp", parent)?;
///     println!("Created in /tmp with prefix: {:?}", temp_dir.path());
///     Ok(())
/// }
/// ```
pub fn create_temp_dir_with_prefix_in(prefix: &str, parent: &Path) -> Result<tempfile::TempDir> {
    tempfile::TempDir::with_prefix_in(prefix, parent).map_err(IiError::IoError)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_temp_dir() {
        let temp_dir = create_temp_dir().unwrap();
        let path = temp_dir.path();
        assert!(path.exists());
        assert!(path.is_dir());
    }

    #[test]
    fn test_create_temp_dir_with_prefix() {
        let temp_dir = create_temp_dir_with_prefix("testprefix").unwrap();
        let path = temp_dir.path();
        assert!(path.exists());
        assert!(path.is_dir());
        // The directory name should contain our prefix
        let dir_name = path.file_name().unwrap().to_str().unwrap();
        assert!(dir_name.starts_with("testprefix"));
    }

    #[test]
    fn test_create_temp_dir_in() {
        let parent = std::env::temp_dir();
        let temp_dir = create_temp_dir_in(&parent).unwrap();
        let path = temp_dir.path();
        assert!(path.exists());
        assert!(path.is_dir());
        assert!(path.starts_with(&parent));
    }

    #[test]
    fn test_create_temp_dir_with_prefix_in() {
        let parent = std::env::temp_dir();
        let temp_dir = create_temp_dir_with_prefix_in("testprefix", &parent).unwrap();
        let path = temp_dir.path();
        assert!(path.exists());
        assert!(path.is_dir());
        assert!(path.starts_with(&parent));
        let dir_name = path.file_name().unwrap().to_str().unwrap();
        assert!(dir_name.starts_with("testprefix"));
    }
}
