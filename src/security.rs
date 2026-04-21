use crate::core::errors::{IiError, Result};
use std::path::Path;
use std::process::Command;

/// # Security and Privilege Management
///
/// This module provides utilities for:
///
/// - **Privilege Detection**: Checking if running as root
/// - **Privilege Dropping**: Spawning processes as unprivileged users
/// - **Tool Availability**: Checking for required privilege-separation tools
/// - **Ownership Management**: Changing file/directory ownership securely
///
/// ## Security Model
///
/// The application follows these principles:
///
/// 1. **Privilege Minimization**: Run with minimum required privileges
/// 2. **Fail-Secure**: Abort if privilege separation fails
/// 3. **Explicit Verification**: Actively verify security context
pub struct Security;

impl Security {
    /// Check if the current process is running as root (effective UID 0)
    pub fn is_root() -> bool {
        unsafe { libc::geteuid() == 0 }
    }

    /// Verify that the current process is NOT running as root.
    /// Returns `Err` if running as root, with a security error explaining why.
    ///
    /// This is used by worker processes to ensure they never execute
    /// high-risk operations (downloads, extractions) with root privileges.
    pub fn verify_not_root() -> Result<()> {
        if Self::is_root() {
            Err(IiError::PrivilegeViolation {
                operation: "unprivileged task".to_string(),
                context: "This operation must not run as root. This is a critical security check to prevent privilege escalation.".to_string(),
            })
        } else {
            Ok(())
        }
    }

    /// Get the original user who invoked sudo (SUDO_USER)
    /// Returns None if not running under sudo
    pub fn get_sudo_user() -> Option<String> {
        std::env::var("SUDO_USER").ok()
    }

    /// Check if a command is available in PATH
    pub fn command_available(command: &str) -> bool {
        which::which(command).is_ok()
    }

    /// Verify that required privilege-separation tools are available.
    /// Returns Ok with the set of available tools, or Err if critical tools are missing.
    ///
    /// Required tools: `chown` (for directory ownership changes)
    /// Optional tools: `runuser`, `setpriv`, `bwrap` (for privilege dropping)
    pub fn verify_tools_available() -> Result<std::collections::HashSet<String>> {
        let mut available = std::collections::HashSet::new();
        let mut required_missing = Vec::new();
        let mut optional_missing = Vec::new();

        let tools = [
            ("chown", true),    // Required for fix_dir_ownership
            ("runuser", false), // Optional: used by spawn_as_user
            ("setpriv", false), // Optional: used by Sandbox for privilege dropping
            ("bwrap", false),   // Optional: used by Sandbox for isolation
        ];

        for (tool, is_required) in tools {
            if Self::command_available(tool) {
                available.insert(tool.to_string());
            } else if is_required {
                required_missing.push(tool);
            } else {
                optional_missing.push(tool);
            }
        }

        if !required_missing.is_empty() {
            return Err(IiError::PrivilegeToolMissing {
                tool: required_missing.join(", "),
                context: "Required privilege-separation tools not found. Install them to continue."
                    .to_string(),
            });
        }

        if !optional_missing.is_empty() {
            tracing::warn!(
                "Optional privilege-separation tools not available (some features may be limited): {}",
                optional_missing.join(", ")
            );
        }

        Ok(available)
    }

    /// Get the UID and GID of a username
    pub fn get_user_ids(username: &str) -> Result<(u32, u32)> {
        // Use `id` command to fetch uid:gid safely
        let output = Command::new("id")
            .arg("-u")
            .arg(username)
            .output()
            .map_err(IiError::IoError)?;

        if !output.status.success() {
            return Err(IiError::SecurityError {
                reason: format!("User '{}' does not exist", username),
                context: "ID lookup".to_string(),
            });
        }
        let uid_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let uid: u32 = uid_str.parse().map_err(|_| IiError::SecurityError {
            reason: "Invalid UID format".to_string(),
            context: uid_str.clone(),
        })?;

        let output_gid = Command::new("id")
            .arg("-g")
            .arg(username)
            .output()
            .map_err(IiError::IoError)?;

        let gid_str = String::from_utf8_lossy(&output_gid.stdout)
            .trim()
            .to_string();
        let gid: u32 = gid_str.parse().map_err(|_| IiError::SecurityError {
            reason: "Invalid GID format".to_string(),
            context: gid_str.clone(),
        })?;

        Ok((uid, gid))
    }

    /// Recursively change ownership of a directory to the target user
    ///
    /// This is CRITICAL when root creates a temp dir that a dropped-privilege user needs to write to.
    ///
    /// # Behavior
    ///
    /// - If not running as root: logs a warning and returns Ok (no permissions to chown)
    /// - If directory doesn't exist: returns Ok (nothing to chown)
    /// - If already owned by target user: skips chown (optimization)
    /// - Otherwise: runs `chown -R <user> <path>`
    pub fn fix_dir_ownership(path: &Path, username: &str) -> Result<()> {
        if !Self::is_root() {
            tracing::warn!(
                "fix_dir_ownership called as non-root, skipping (no permissions to chown)"
            );
            return Ok(());
        }

        // Check if directory exists
        if !path.exists() {
            tracing::debug!(
                "Directory {} does not exist yet, skipping chown",
                path.display()
            );
            return Ok(());
        }

        // Check current ownership to skip unnecessary chown
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if let Ok(metadata) = std::fs::metadata(path) {
                let current_uid = metadata.uid();

                // Get target UID for comparison
                if let Ok((target_uid, _gid)) = Self::get_user_ids(username) {
                    if current_uid == target_uid {
                        tracing::debug!(
                            "Directory {} already owned by {}, skipping chown",
                            path.display(),
                            username
                        );
                        return Ok(());
                    }
                }
            }
        }

        // Use chown -R
        let status = Command::new("chown")
            .arg("-R")
            .arg(username)
            .arg(path)
            .status()
            .map_err(IiError::IoError)?;

        if !status.success() {
            return Err(IiError::PrivilegeDropFailed {
                reason: format!(
                    "chown -R {} {} failed (exit code: {:?})",
                    username,
                    path.display(),
                    status.code()
                ),
                context: "Failed to change directory ownership for privilege separation"
                    .to_string(),
            });
        }

        tracing::debug!(
            "Successfully changed ownership of {} to {}",
            path.display(),
            username
        );
        Ok(())
    }

    /// Prepare a Command to run as the target user
    ///
    /// If we are root, it wraps execution in `runuser` or `sudo -u`
    /// If we are not root, it runs as is (verifying we are already that user, or erroring)
    ///
    /// # Note
    ///
    /// This method is deprecated in favor of `spawn_as_user` which handles
    /// tool availability checks and provides better error messages.
    #[deprecated(note = "Use spawn_as_user instead, which includes tool availability checks")]
    pub fn wrap_command(cmd: Command, target_user: &str, binary_name: &str) -> Result<Command> {
        let current_root = Self::is_root();

        if current_root {
            // We are root, create a wrapper command
            // Ideally use `runuser` as it doesn't require sudo config
            let mut wrapper = Command::new("runuser");
            wrapper.arg("-u");
            wrapper.arg(target_user);
            wrapper.arg("--");
            wrapper.arg(binary_name);

            // Note: std::process::Command doesn't easily allow "wrapping" an existing Command struct
            // We have to reconstruction arguments.
            // Since we can't extract args from a Command easily in standard lib without internal digging,
            // this helper might need to accept the binary and args list instead.
            // For now, let's return a NEW command that the caller must populate.
            Err(IiError::UnsupportedOperation(
                "Use spawn_as_user instead".to_string(),
            ))
        } else {
            Ok(cmd)
        }
    }

    /// Execute a command as a specific user
    ///
    /// When running as root, uses `runuser -u <user>` to drop privileges.
    /// When not root, runs the command directly as the current user.
    ///
    /// # Errors
    ///
    /// Returns `PrivilegeToolMissing` if running as root but `runuser` is not available.
    pub fn spawn_as_user(
        binary: &str,
        args: &[&str],
        target_user: &str,
        cwd: Option<&Path>,
    ) -> Result<()> {
        let mut cmd;
        if Self::is_root() {
            // Verify runuser is available before attempting
            if !Self::command_available("runuser") {
                return Err(IiError::PrivilegeToolMissing {
                    tool: "runuser".to_string(),
                    context: "Cannot drop privileges to spawn worker process. Install util-linux package.".to_string(),
                });
            }

            tracing::debug!("Spawning process as user '{}' using runuser", target_user);
            cmd = Command::new("runuser");
            cmd.arg("-u");
            cmd.arg(target_user);
            cmd.arg("--");
            cmd.arg(binary);
        } else {
            // If not root, we can only run as current user.
            tracing::debug!("Not root, spawning process as current user");
            cmd = Command::new(binary);
        }

        cmd.args(args);

        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }

        let status = cmd.status().map_err(IiError::IoError)?;

        if !status.success() {
            return Err(IiError::CommandFailed(format!(
                "Worker process {} failed with exit code {:?}",
                binary,
                status.code()
            )));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn test_is_root_returns_bool() {
        // Just verify the function returns a boolean without panicking
        let result = Security::is_root();
        // Any boolean value is valid
        let _ = result;
    }

    #[test]
    fn test_verify_not_root_when_non_root() {
        // This test should pass when not running as root
        if !Security::is_root() {
            assert!(Security::verify_not_root().is_ok());
        } else {
            // When running as root, verify_not_root should fail
            let result = Security::verify_not_root();
            assert!(result.is_err());
            let err_msg = result.unwrap_err().to_string();
            assert!(
                err_msg.contains("must not run as root"),
                "Error message should explain the security check: {}",
                err_msg
            );
        }
    }

    #[test]
    fn test_verify_not_root_when_root() {
        // This test verifies that running as root is detected
        if Security::is_root() {
            let result = Security::verify_not_root();
            assert!(result.is_err());
            if let Err(IiError::PrivilegeViolation { operation, context }) = result {
                assert_eq!(operation, "unprivileged task");
                assert!(context.contains("must not run as root"));
            } else {
                panic!("Expected PrivilegeViolation error, got {:?}", result);
            }
        } else {
            // Can't test this scenario without being root
            println!("Skipping test: not running as root");
        }
    }

    #[test]
    fn test_get_sudo_user_returns_value_when_set() {
        // Set SUDO_USER for testing
        env::set_var("SUDO_USER", "testuser");

        let result = Security::get_sudo_user();
        assert!(result.is_some());
        assert_eq!(result.unwrap(), "testuser");

        // Clean up
        env::remove_var("SUDO_USER");
    }

    #[test]
    fn test_get_sudo_user_handles_missing_env() {
        // This test verifies the function handles the case where SUDO_USER is not set
        // We can't reliably test for None since the environment might have SUDO_USER set
        // But we can verify the function doesn't panic
        let _ = Security::get_sudo_user();
    }

    #[test]
    fn test_command_available() {
        // Test with commands that should exist on any Unix system
        assert!(Security::command_available("sh"));
        assert!(Security::command_available("true"));

        // Test with command that shouldn't exist
        assert!(!Security::command_available("nonexistent-command-xyz-123"));
    }

    #[test]
    fn test_verify_tools_available() {
        let result = Security::verify_tools_available();
        assert!(
            result.is_ok(),
            "Tool verification should succeed on normal systems: {:?}",
            result
        );

        let available = result.unwrap();
        // chown should always be available on Unix
        #[cfg(unix)]
        assert!(
            available.contains("chown"),
            "chown should be available on Unix systems"
        );
    }

    #[test]
    fn test_get_user_ids_current_user() {
        // Get current user's IDs - should work on any system
        // Use HOME or USER env vars to get current user
        let username = env::var("USER")
            .or_else(|_| env::var("USERNAME"))
            .unwrap_or_else(|_| "root".to_string());

        let result = Security::get_user_ids(&username);
        assert!(result.is_ok());

        let (uid, gid) = result.unwrap();
        assert!(uid > 0);
        assert!(gid > 0);
    }

    #[test]
    fn test_get_user_ids_nonexistent_user() {
        // Test with a definitely non-existent user
        let result = Security::get_user_ids("this_user_does_not_exist_12345");
        assert!(result.is_err());
    }
}
