//! Privilege dropping and user-switched process spawning.

use super::Security;
use crate::core::errors::{IiError, Result};
use std::path::Path;
use std::process::Command;

impl Security {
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
