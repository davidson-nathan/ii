//! Integration tests for Chrome Sandbox Permission Detection and Fix System

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use tempfile::TempDir;

// Import the ii crate for testing
use ii::app::common::sandbox_fix;
use ii::cli::prompts::PromptBehavior;

/// Helper function to create a fake chrome-sandbox binary
fn create_fake_sandbox(temp_dir: &TempDir, name: &str) -> PathBuf {
    let sandbox_path = temp_dir.path().join(name);
    fs::File::create(&sandbox_path).unwrap();
    sandbox_path
}

/// Helper function to set permissions
fn set_permissions(path: &PathBuf, mode: u32) {
    let mut perms = fs::metadata(path).unwrap().permissions();
    perms.set_mode(mode);
    fs::set_permissions(path, perms).unwrap();
}

#[test]
fn test_detect_and_prompt_sandbox_fix_no_sandbox() {
    // When no sandbox exists, function should return Ok(()) without prompting
    let temp_dir = TempDir::new().unwrap();

    // This should not prompt (no sandbox found)
    let result =
        sandbox_fix::detect_and_prompt_sandbox_fix(temp_dir.path(), PromptBehavior::default());

    assert!(result.is_ok());
}

#[test]
fn test_check_sandbox_permissions_with_correct_mode() {
    // Test the lower-level check function directly
    let temp_dir = TempDir::new().unwrap();
    let sandbox_path = create_fake_sandbox(&temp_dir, "chrome-sandbox");

    // Set correct permissions (4755)
    set_permissions(&sandbox_path, 0o4755);

    // Check what the actual mode is (setuid may not work as non-root)
    let actual_mode = std::fs::metadata(&sandbox_path)
        .unwrap()
        .permissions()
        .mode();
    let mode_without_file_type = actual_mode & 0o7777;

    let needs_fix = sandbox_fix::check_sandbox_permissions(&sandbox_path).unwrap();

    if mode_without_file_type == 0o4755 {
        // setuid bit was set correctly
        assert!(!needs_fix, "Should not need fix when mode is 0o4755");
    } else {
        // Running as non-root, setuid bit couldn't be set
        // The function should report needs_fix = true
        assert!(needs_fix, "Should need fix when setuid bit is not set");
    }
}

#[test]
fn test_find_sandbox_binary_in_subdirectory() {
    // Test that sandbox is found in subdirectories
    let temp_dir = TempDir::new().unwrap();
    let sub_dir = temp_dir.path().join("app-dir");
    fs::create_dir(&sub_dir).unwrap();
    let sandbox_path = sub_dir.join("chrome-sandbox");
    fs::File::create(&sandbox_path).unwrap();

    let result = sandbox_fix::find_sandbox_binary(temp_dir.path());
    assert!(result.is_some());
    assert_eq!(result.unwrap(), sandbox_path);
}

#[test]
fn test_find_sandbox_binary_depth_limit() {
    // Test that search respects depth limit (MAX_SEARCH_DEPTH = 3)
    let temp_dir = TempDir::new().unwrap();

    // Create nested directory at depth 4 (should not be found)
    let deep_dir = temp_dir
        .path()
        .join("level1")
        .join("level2")
        .join("level3")
        .join("level4");
    fs::create_dir_all(&deep_dir).unwrap();
    let sandbox_path = deep_dir.join("chrome-sandbox");
    fs::File::create(&sandbox_path).unwrap();

    let result = sandbox_fix::find_sandbox_binary(temp_dir.path());
    assert!(result.is_none()); // Should not find at depth 4
}

#[test]
fn test_sandbox_names_variants() {
    // Test that all sandbox name variants are detected
    let temp_dir = TempDir::new().unwrap();

    for name in sandbox_fix::SANDBOX_NAMES {
        let sandbox_path = temp_dir.path().join(name);
        fs::File::create(&sandbox_path).unwrap();

        let result = sandbox_fix::find_sandbox_binary(temp_dir.path());
        assert!(result.is_some(), "Failed to find sandbox: {}", name);

        fs::remove_file(&sandbox_path).unwrap(); // Clean up for next iteration
    }
}
