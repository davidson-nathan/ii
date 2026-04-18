//! Shared command execution utilities
//!
//! This module provides reusable functions for executing system commands
//! with consistent error handling and output processing.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::core::errors::{IiError, Result};

/// Run command and return error with stdout/stderr on failure
///
/// This function executes a command and returns Ok(()) if successful.
/// If the command fails, it includes the stderr (or stdout if stderr is empty)
/// in the error message for debugging.
///
/// # Arguments
/// * `cmd` - The command to execute (mutable reference for std::process::Command API)
/// * `action` - Description of the action being performed (for error messages)
///
/// # Returns
/// * `Ok(())` if command succeeds
/// * `Err(IiError::CommandFailed)` with detailed error message if command fails
///
/// # Example
/// ```no_run
/// use std::process::Command;
/// use ii::infra::command::run_command_with_status;
///
/// fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let mut cmd = Command::new("apt-get");
///     cmd.args(["install", "-y", "package"]);
///     run_command_with_status(&mut cmd, "install package")?;
///     Ok(())
/// }
/// ```
pub fn run_command_with_status(cmd: &mut Command, action: &str) -> Result<()> {
    let output = cmd
        .output()
        .map_err(|e| IiError::CommandFailed(format!("{action} failed: {e}")))?;

    if output.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let details = if !stderr.is_empty() { stderr } else { stdout };

    Err(IiError::CommandFailed(format!(
        "{action} failed (exit {:?}){}",
        output.status.code(),
        if details.is_empty() {
            String::new()
        } else {
            format!(": {details}")
        }
    )))
}

/// Find package file with given suffix in directory
///
/// This function searches a directory for a file ending with the specified suffix
/// (or containing the suffix). It returns the last matching file alphabetically,
/// which is useful for finding the latest version of a package.
///
/// # Arguments
/// * `dir` - Directory to search
/// * `suffix` - File suffix to match (e.g., ".deb", ".rpm")
///
/// # Returns
/// * `Ok(PathBuf)` pointing to the found package file
/// * `Err(IiError::PackageOperationFailed)` if no matching file found
///
/// # Example
/// ```no_run
/// use std::path::Path;
/// use ii::infra::command::find_package_file;
///
/// fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let dir = Path::new("/tmp/build");
///     let package = find_package_file(dir, ".deb")?;
///     Ok(())
/// }
/// ```
pub fn find_package_file(dir: &Path, suffix: &str) -> Result<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| {
            IiError::PackageOperationFailed(format!(
                "Failed to read directory {}: {}",
                dir.display(),
                e
            ))
        })?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.ends_with(suffix) || n.contains(suffix))
                    .unwrap_or(false)
        })
        .collect();

    found.sort();
    found.pop().ok_or_else(|| {
        IiError::PackageOperationFailed(format!(
            "No generated package artifact ending with '{}' found in {}",
            suffix,
            dir.display()
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_run_command_success() {
        let mut cmd = Command::new("echo");
        cmd.arg("hello");
        assert!(run_command_with_status(&mut cmd, "test echo").is_ok());
    }

    #[test]
    fn test_run_command_failure() {
        let mut cmd = Command::new("false");
        let result = run_command_with_status(&mut cmd, "test false");
        assert!(result.is_err());
    }

    #[test]
    fn test_find_package_file_in_temp_dir() {
        use crate::infra::temp::create_temp_dir;

        let temp_dir = create_temp_dir().unwrap();
        let dir = temp_dir.path();

        // Create test files
        std::fs::File::create(dir.join("test-1.0-1.deb")).unwrap();
        std::fs::File::create(dir.join("test-1.0-2.deb")).unwrap();
        std::fs::File::create(dir.join("other.txt")).unwrap();

        let result = find_package_file(dir, ".deb").unwrap();
        assert!(result.to_string_lossy().contains("test-1.0-2.deb"));
    }

    #[test]
    fn test_find_package_file_not_found() {
        use crate::infra::temp::create_temp_dir;

        let temp_dir = create_temp_dir().unwrap();
        let dir = temp_dir.path();

        let result = find_package_file(dir, ".deb");
        assert!(result.is_err());
    }
}
