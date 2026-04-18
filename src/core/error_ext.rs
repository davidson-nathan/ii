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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_db_result_ext_ok() {
        let result: Result<i32> = Ok(42).to_db_result();
        assert_eq!(result.unwrap(), 42);
    }

    #[test]
    fn test_db_result_ext_err() {
        let rusqlite_err = rusqlite::Error::QueryReturnedNoRows;
        let result: Result<i32> = Err(rusqlite_err).to_db_result();
        assert!(result.is_err());
    }

    #[test]
    fn test_io_result_ext_ok() {
        let result: Result<String> = Ok("test".to_string()).to_io_result();
        assert_eq!(result.unwrap(), "test");
    }

    #[test]
    fn test_io_result_ext_err() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "not found");
        let result: Result<String> = Err(io_err).to_io_result();
        assert!(result.is_err());
    }

    #[test]
    #[cfg(unix)]
    fn test_cmd_result_ext_success() {
        use std::os::unix::process::ExitStatusExt;
        let output = std::process::Output {
            status: std::process::ExitStatus::from_raw(0),
            stdout: b"success".to_vec(),
            stderr: vec![],
        };
        let result = output.check_status("test command");
        assert!(result.is_ok());
    }

    #[test]
    #[cfg(unix)]
    fn test_cmd_result_ext_failure() {
        use std::os::unix::process::ExitStatusExt;
        let output = std::process::Output {
            status: std::process::ExitStatus::from_raw(1),
            stdout: vec![],
            stderr: b"error message".to_vec(),
        };
        let result = output.check_status("test command");
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("error message"));
    }
}
