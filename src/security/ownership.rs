//! Ownership repair for privilege-separated directories.

use super::Security;
use crate::core::errors::{IiError, Result};
use std::path::Path;
use std::process::Command;

impl Security {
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
}
