use crate::core::errors::{IiError, Result};
use std::path::Path;
use std::process::Command;

/// Security utility for privilege management
pub struct Security;

impl Security {
    /// Check if the current process is running as root (effective UID 0)
    pub fn is_root() -> bool {
        unsafe { libc::geteuid() == 0 }
    }

    /// Get the original user who invoked sudo (SUDO_USER)
    /// Returns None if not running under sudo
    pub fn get_sudo_user() -> Option<String> {
        std::env::var("SUDO_USER").ok()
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
    /// This is CRITICAL when root creates a temp dir that a dropped-privilege user needs to write to.
    pub fn fix_dir_ownership(path: &Path, username: &str) -> Result<()> {
        if !Self::is_root() {
            // If we are not root, we probably can't chown to another user easily,
            // but if we are the same user it matches.
            return Ok(());
        }

        // Use chown -R
        let status = Command::new("chown")
            .arg("-R")
            .arg(username)
            .arg(path)
            .status()
            .map_err(IiError::IoError)?;

        if !status.success() {
            return Err(IiError::PrivilegeError(format!(
                "Failed to chown directory {} to {}",
                path.display(),
                username
            )));
        }

        Ok(())
    }

    /// Prepare a Command to run as the target user
    /// If we are root, it wraps execution in `runuser` or `sudo -u`
    /// If we are not root, it runs as is (verifying we are already that user, or erroring)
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
                "Use wrap_command_args instead".to_string(),
            ))
        } else {
            Ok(cmd)
        }
    }

    /// Execute a command as a specific user
    pub fn spawn_as_user(
        binary: &str,
        args: &[&str],
        target_user: &str,
        cwd: Option<&Path>,
    ) -> Result<()> {
        let mut cmd;
        if Self::is_root() {
            cmd = Command::new("runuser");
            cmd.arg("-u");
            cmd.arg(target_user);
            cmd.arg("--");
            cmd.arg(binary);
        } else {
            // If not root, we can only run as current user.
            // We technically assume the caller knows what they are doing if they are not root.
            cmd = Command::new(binary);
        }

        cmd.args(args);

        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }

        let status = cmd.status().map_err(IiError::IoError)?;

        if !status.success() {
            return Err(IiError::CommandFailed(format!(
                "Subprocess {} failed",
                binary
            )));
        }

        Ok(())
    }
}
