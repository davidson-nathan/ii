//! Identity and privilege detection.

use super::Security;
use crate::core::errors::{IiError, Result};
use std::process::Command;

impl Security {
    pub fn is_root() -> bool {
        crate::infra::unix::effective_uid() == 0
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

    /// When running as root, refuse hook scripts not owned by root:root.
    /// Prevents unprivileged users from escalating via `sudo ii` hook paths.
    pub fn ensure_script_trusted_for_root(script: &std::path::Path) -> Result<()> {
        use std::os::unix::fs::MetadataExt;
        let meta = std::fs::metadata(script).map_err(IiError::IoError)?;
        if meta.uid() != 0 || meta.gid() != 0 {
            return Err(IiError::PrivilegeViolation {
                operation: "hook execution".to_string(),
                context: format!(
                    "Hook script {:?} is not owned by root:root (uid={}, gid={}). \
                     Refusing to execute under sudo.",
                    script,
                    meta.uid(),
                    meta.gid()
                ),
            });
        }
        Ok(())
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
}
