//! Security and privilege management.
//!
//! - [`identity`]: privilege and tool detection
//! - [`drop`]: user-switching / privilege dropping
//! - [`ownership`]: directory ownership repair

mod drop;
mod identity;
mod ownership;

/// Security and privilege management utilities.
///
/// Provides privilege detection, privilege dropping, tool availability checks,
/// and ownership management. See submodule documentation for details.
pub struct Security;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::errors::IiError;
    use std::env;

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
        let username = std::process::Command::new("id")
            .arg("-un")
            .output()
            .expect("id must be available");
        assert!(username.status.success());
        let username = String::from_utf8(username.stdout).unwrap();
        let username = username.trim();
        let (uid, gid) = Security::get_user_ids(username).unwrap();

        // Root legitimately has UID and GID zero in the native Docker jobs.
        for (flag, actual) in [("-u", uid), ("-g", gid)] {
            let expected = std::process::Command::new("id")
                .args([flag, username])
                .output()
                .expect("id must be available");
            assert!(expected.status.success());
            let expected: u32 = String::from_utf8(expected.stdout)
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn test_get_user_ids_nonexistent_user() {
        // Test with a definitely non-existent user
        let result = Security::get_user_ids("this_user_does_not_exist_12345");
        assert!(result.is_err());
    }
}
