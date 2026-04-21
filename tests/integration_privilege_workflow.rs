//! Integration tests for privilege handling workflow
//!
//! These tests verify the complete flow:
//! 1. Detect if running as root
//! 2. Decide whether to drop privileges
//! 3. Spawn workers with correct privileges
//! 4. Verify workers refuse to run as root

use ii::security::Security;
use std::path::PathBuf;

#[test]
fn test_privilege_detection() {
    // Test that privilege detection works
    let is_root = Security::is_root();
    println!("Running as root: {}", is_root);

    // SUDO_USER should be set if we're root via sudo
    if is_root {
        let sudo_user = Security::get_sudo_user();
        println!("SUDO_USER: {:?}", sudo_user);
    }
}

#[test]
fn test_verify_not_root_integration() {
    // Test that verify_not_root works correctly in the current context
    let is_root = Security::is_root();
    let result = Security::verify_not_root();

    if is_root {
        // When running as root, verify_not_root should fail
        assert!(
            result.is_err(),
            "verify_not_root should fail when running as root"
        );
        let err_msg = result.unwrap_err().to_string();
        assert!(
            err_msg.contains("must not run as root"),
            "Error message should explain the security check: {}",
            err_msg
        );
    } else {
        // When not running as root, verify_not_root should succeed
        assert!(
            result.is_ok(),
            "verify_not_root should succeed when not running as root"
        );
    }
}

#[test]
fn test_tool_availability() {
    // Verify required tools are available
    let result = Security::verify_tools_available();
    assert!(
        result.is_ok(),
        "Required tools should be available on normal systems: {:?}",
        result
    );

    let available = result.unwrap();
    println!("Available tools: {:?}", available);

    #[cfg(unix)]
    {
        assert!(
            available.contains("chown"),
            "chown should be available on Unix systems"
        );
    }
}

#[test]
fn test_command_available_integration() {
    // Test with commands that should exist on any Unix system
    assert!(Security::command_available("sh"));
    assert!(Security::command_available("ls"));

    // Test with command that shouldn't exist
    assert!(!Security::command_available("nonexistent-command-xyz-123"));
}

#[test]
fn test_directory_ownership_fix() {
    use std::fs;
    use tempfile::TempDir;

    let temp_dir = TempDir::new().unwrap();
    let test_path = temp_dir.path().join("test_dir");
    fs::create_dir(&test_path).unwrap();

    // Test when not root (should succeed but do nothing)
    if !Security::is_root() {
        let result = Security::fix_dir_ownership(&test_path, "nobody");
        assert!(
            result.is_ok(),
            "fix_dir_ownership should succeed when not root (no-op): {:?}",
            result
        );
    } else {
        // When root, test with a valid user
        let username = Security::get_sudo_user().unwrap_or_else(|| "root".to_string());
        let result = Security::fix_dir_ownership(&test_path, &username);
        assert!(
            result.is_ok(),
            "fix_dir_ownership should succeed when root and user exists: {:?}",
            result
        );
    }
}

#[test]
fn test_directory_ownership_fix_nonexistent_dir() {
    // Test that fix_dir_ownership handles nonexistent directories gracefully
    let nonexistent = PathBuf::from("/tmp/ii-test-nonexistent-dir-12345");

    let result = Security::fix_dir_ownership(&nonexistent, "nobody");
    assert!(
        result.is_ok(),
        "fix_dir_ownership should succeed for nonexistent directories (skip): {:?}",
        result
    );
}

#[test]
fn test_sandbox_no_privilege_drop() {
    use ii::sandbox::Sandbox;

    // Test that sandbox works without privilege dropping
    let sb = Sandbox::new("echo").arg("hello");
    let cmd = sb.into_command();

    // Command should be valid
    let _ = cmd;
}

#[test]
fn test_sandbox_with_privilege_drop() {
    use ii::sandbox::Sandbox;

    // Test that sandbox with privilege dropping produces a valid command
    // (either using bwrap, setpriv, or failing securely)
    let sb = Sandbox::new("echo").arg("hello").uid(1000).gid(1001);
    let cmd = sb.into_command();

    // Command should be valid (either the real command or 'false' for secure failure)
    let _ = cmd;
}

#[test]
fn test_spawn_as_user_current_user() {
    // Test spawning a process as the current user (should always work)
    let username = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "root".to_string());

    // Use 'true' command which always succeeds
    let result = Security::spawn_as_user("true", &[], &username, None);
    assert!(
        result.is_ok(),
        "spawn_as_user should succeed for current user: {:?}",
        result
    );
}

#[test]
fn test_spawn_as_user_nonexistent_user() {
    // Test spawning a process as a nonexistent user
    if Security::is_root() {
        // When root, runuser should fail for nonexistent user
        let result = Security::spawn_as_user("true", &[], "nonexistent_user_12345", None);
        // This should fail because the user doesn't exist
        assert!(result.is_err());
    } else {
        // When not root, spawn_as_user runs as current user regardless
        println!("Skipping test: not running as root");
    }
}

#[test]
fn test_get_user_ids() {
    // Test getting user IDs for the current user
    let username = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "root".to_string());

    let result = Security::get_user_ids(&username);
    assert!(result.is_ok(), "get_user_ids should work for current user");

    let (uid, gid) = result.unwrap();
    assert!(uid > 0, "UID should be positive");
    assert!(gid > 0, "GID should be positive");
}

#[test]
fn test_get_user_ids_nonexistent() {
    // Test getting user IDs for a nonexistent user
    let result = Security::get_user_ids("nonexistent_user_12345");
    assert!(
        result.is_err(),
        "get_user_ids should fail for nonexistent user"
    );
}
