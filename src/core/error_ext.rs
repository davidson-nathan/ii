//! Extension traits for ergonomic error conversion
//!
//! This module provides extension traits for common error conversions,
//! reducing boilerplate in error handling code.

use crate::core::errors::{IiError, Result};

/// Extension trait for [`rusqlite::Result`] to [`IiError::DatabaseError`] conversion
///
/// # Example
/// ```no_run
/// use ii::core::DbResultExt;
/// use rusqlite::Connection;
///
/// fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let conn = Connection::open_in_memory()?;
///     let stmt = conn.prepare("SELECT * FROM users").to_db_result()?;
///     Ok(())
/// }
/// ```
pub trait DbResultExt<T> {
    /// Convert a [`rusqlite::Result`] to [`crate::core::errors::Result`]
    ///
    /// This is a convenience method for `.to_db_result()?`
    fn to_db_result(self) -> Result<T>;
}

impl<T> DbResultExt<T> for rusqlite::Result<T> {
    fn to_db_result(self) -> Result<T> {
        self.map_err(IiError::DatabaseError)
    }
}

/// Extension trait for [`std::io::Result`] to [`IiError::IoError`] conversion
///
/// # Example
/// ```no_run
/// use ii::core::IoResultExt;
/// use std::fs;
///
/// fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let contents = fs::read_to_string("config.toml").to_io_result()?;
///     Ok(())
/// }
/// ```
pub trait IoResultExt<T> {
    /// Convert a [`std::io::Result`] to [`crate::core::errors::Result`]
    ///
    /// This is a convenience method for `.to_io_result()?`
    fn to_io_result(self) -> Result<T>;
}

impl<T> IoResultExt<T> for std::io::Result<T> {
    fn to_io_result(self) -> Result<T> {
        self.map_err(IiError::IoError)
    }
}

/// Extension trait for [`std::process::Output`] to error conversion
///
/// # Example
/// ```no_run
/// use ii::core::CmdResultExt;
/// use std::process::Command;
///
/// fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let output = Command::new("ls").output()?;
///     output.check_status("list files")?;
///     Ok(())
/// }
/// ```
pub trait CmdResultExt {
    /// Check if command succeeded and convert to error if not
    ///
    /// This is a convenience method for checking command exit status
    /// and returning a [`IiError::CommandFailed`] if the command failed.
    ///
    /// # Arguments
    /// * `context` - Description of what the command was doing (for error message)
    fn check_status(self, context: &str) -> Result<()>;
}

impl CmdResultExt for std::process::Output {
    fn check_status(self, context: &str) -> Result<()> {
        if self.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&self.stderr);
            let stdout = String::from_utf8_lossy(&self.stdout);
            let error_details = if !stderr.is_empty() {
                stderr.to_string()
            } else if !stdout.is_empty() {
                stdout.to_string()
            } else {
                "No error output".to_string()
            };
            Err(IiError::CommandFailed(format!(
                "{}: {}",
                context, error_details
            )))
        }
    }
}
