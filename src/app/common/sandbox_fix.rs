//! Chrome/Electron Sandbox Permission Detection and Fix System
//!
//! This module provides utilities to detect Chrome/Electron apps with
//! incorrect sandbox permissions and interactively prompt the user
//! to fix them during installation.

use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::core::errors::{IiError, Result};

/// Sandbox binary names to search for
pub const SANDBOX_NAMES: &[&str] = &[
    "chrome-sandbox",
    "chrome-sandbox-bin",
    "chromium-sandbox",
    "google-chrome-sandbox",
];

/// Default maximum recursion depth for sandbox search.
///
/// This is intentionally conservative to avoid expensive deep traversals in
/// large extracted trees while still handling common archive layouts where
/// binaries are nested a few levels down.
const DEFAULT_MAX_SEARCH_DEPTH: usize = 3;
const SANDBOX_PERMISSIONS_MODE: u32 = 0o4755;

/// Recursively search for a chrome-sandbox binary in the install directory.
///
/// Searches up to DEFAULT_MAX_SEARCH_DEPTH levels deep to handle archives that
/// extract into subdirectories (e.g., VSCode extracts to VSCode-linux-x64/).
pub fn find_sandbox_binary(install_dir: &Path) -> Option<PathBuf> {
    find_sandbox_binary_with_depth(install_dir, DEFAULT_MAX_SEARCH_DEPTH)
}

/// Search for a chrome-sandbox binary with an explicit max recursion depth.
pub fn find_sandbox_binary_with_depth(install_dir: &Path, max_depth: usize) -> Option<PathBuf> {
    if max_depth == 0 {
        return None;
    }
    find_sandbox_recursive(install_dir, SANDBOX_NAMES, max_depth)
}

fn find_sandbox_recursive(dir: &Path, names: &[&str], depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }

    // Check directly in this directory
    for name in names {
        let path = dir.join(name);
        if path.exists() {
            return Some(path);
        }
    }

    // Recurse into subdirectories
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = find_sandbox_recursive(&path, names, depth - 1) {
                    return Some(found);
                }
            }
        }
    }

    None
}

/// Check if the chrome-sandbox binary has correct permissions.
///
/// Correct permissions for chrome-sandbox are:
/// - Owned by root
/// - setuid bit set (0o4000)
/// - Mode 4755 (setuid + rwxr-xr-x)
///
/// Returns:
/// - Ok(true): Permissions are incorrect, need fixing
/// - Ok(false): Permissions are correct, no action needed
/// - Err(e): Failed to check permissions
pub fn check_sandbox_permissions(sandbox_path: &Path) -> Result<bool> {
    let metadata = std::fs::metadata(sandbox_path).map_err(IiError::IoError)?;

    let perms = metadata.permissions();
    let mode = perms.mode();

    // Mask out file type bits (top 4 bits) to get permission bits only
    let permission_bits = mode & 0o7777;

    // Check if setuid bit is set and mode is 4755
    let expected_mode = SANDBOX_PERMISSIONS_MODE;
    let mode_correct = permission_bits == expected_mode;

    // Check if owned by root (uid 0)
    // On linux, use nix to check the uid
    #[cfg(unix)]
    let owner_is_root = {
        use std::os::unix::fs::MetadataExt;
        metadata.uid() == 0
    };
    #[cfg(not(unix))]
    let owner_is_root = true; // non-unix: skip ownership check

    let needs_fix = !mode_correct || !owner_is_root;

    if needs_fix {
        tracing::debug!(
            "Sandbox permissions incorrect: mode={:o} (expected {:o}), owner_is_root={}",
            permission_bits,
            expected_mode,
            owner_is_root
        );
    }

    Ok(needs_fix)
}

/// Fix chrome-sandbox permissions to 4755 (setuid + rwxr-xr-x) and ownership to root.
///
/// Chrome/Electron requires the sandbox binary to be:
/// - Owned by root
/// - Have mode 4755 (setuid + rwxr-xr-x)
///
/// If running as root, directly sets ownership and permissions.
/// If not root, uses sudo to escalate privileges when needed.
///
/// Returns:
/// - Ok(()) if permissions were fixed successfully
/// - Err(e) if the fix failed
pub fn fix_sandbox_permissions(sandbox_path: &Path) -> Result<()> {
    use crate::security::Security;

    let is_root = Security::is_root();

    if is_root {
        // Direct fix: setuid root ownership and mode
        use std::os::unix::fs::PermissionsExt;

        // chown root:root
        let status = std::process::Command::new("chown")
            .arg("root:root")
            .arg(sandbox_path.as_os_str())
            .status()
            .map_err(IiError::IoError)?;
        if !status.success() {
            return Err(IiError::PackageOperationFailed(format!(
                "chown root:root {} failed",
                sandbox_path.display()
            )));
        }

        // chmod 4755
        let mut perms = std::fs::metadata(sandbox_path)
            .map_err(IiError::IoError)?
            .permissions();
        perms.set_mode(SANDBOX_PERMISSIONS_MODE);
        std::fs::set_permissions(sandbox_path, perms).map_err(IiError::IoError)?;
        tracing::info!(
            "Fixed sandbox permissions (direct): {}",
            sandbox_path.display()
        );
    } else {
        // Check if sudo is available
        if !crate::security::Security::command_available("sudo") {
            return Err(IiError::PrivilegeToolMissing {
                tool: "sudo".to_string(),
                context:
                    "Cannot fix sandbox permissions without sudo. Install sudo or run ii as root."
                        .to_string(),
            });
        }

        // Use sudo: chown root:root + chmod 4755
        let chown_status = std::process::Command::new("sudo")
            .arg("chown")
            .arg("root:root")
            .arg(sandbox_path.as_os_str())
            .status()
            .map_err(IiError::IoError)?;

        if !chown_status.success() {
            return Err(IiError::SudoExecutionFailed(format!(
                "sudo chown root:root {} failed (exit code: {:?})",
                sandbox_path.display(),
                chown_status.code()
            )));
        }

        let chmod_status = std::process::Command::new("sudo")
            .arg("chmod")
            .arg("4755")
            .arg(sandbox_path.as_os_str())
            .status()
            .map_err(IiError::IoError)?;

        if !chmod_status.success() {
            return Err(IiError::SudoExecutionFailed(format!(
                "sudo chmod 4755 {} failed (exit code: {:?})",
                sandbox_path.display(),
                chmod_status.code()
            )));
        }

        tracing::info!(
            "Fixed sandbox permissions (via sudo): {}",
            sandbox_path.display()
        );
    }

    Ok(())
}

/// Detect chrome-sandbox issues and interactively prompt user to fix.
///
/// This is the main entry point that should be called at the end of
/// tar: and git: installation flows.
///
/// Flow:
/// 1. Find chrome-sandbox binary
/// 2. If found, check if permissions are incorrect
/// 3. If incorrect, show interactive prompt (default YES, since without fix the app crashes)
/// 4. If user confirms, fix permissions (with sudo if needed)
///
/// # Arguments
/// * `install_dir` - The installation directory to scan
/// * `prompt_behavior` - Controls auto-yes and no-confirm behavior
///
/// # Returns
/// * `Ok(())` - Either no issue found, user declined, or fix succeeded
/// * `Err(e)` - Detection or fix failed
pub fn detect_and_prompt_sandbox_fix(
    install_dir: &Path,
    prompt_behavior: crate::cli::prompts::PromptBehavior,
) -> Result<()> {
    let sandbox_path = match find_sandbox_binary(install_dir) {
        Some(path) => path,
        None => {
            tracing::debug!("No chrome-sandbox found in {}", install_dir.display());
            return Ok(());
        }
    };
    prompt_and_fix_sandbox(&sandbox_path, prompt_behavior)
}

/// Detect chrome-sandbox from files owned by an installed package (PM inventory).
///
/// Used after native / cross-format installs where files land under system paths
/// rather than an ii extract tree. Silent when the package owns no sandbox binary.
///
/// Tries each candidate package name until inventory succeeds.
pub fn detect_and_prompt_sandbox_for_package(
    package_names: &[&str],
    pkg_type_hint: Option<&str>,
    prompt_behavior: crate::cli::prompts::PromptBehavior,
) {
    for name in package_names {
        if name.is_empty() {
            continue;
        }
        if let Some(sandbox_path) = find_sandbox_in_package_files(name, pkg_type_hint) {
            let _ = prompt_and_fix_sandbox(&sandbox_path, prompt_behavior);
            return;
        }
    }
}

fn find_sandbox_in_package_files(
    package_name: &str,
    pkg_type_hint: Option<&str>,
) -> Option<PathBuf> {
    for stdout in package_file_list_stdout(package_name, pkg_type_hint) {
        for line in String::from_utf8_lossy(&stdout).lines() {
            let path_str = normalize_pm_file_line(line);
            let path = Path::new(path_str);
            let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if SANDBOX_NAMES.contains(&file_name) && path.is_file() {
                return Some(path.to_path_buf());
            }
        }
    }
    None
}

/// List package files via dpkg / rpm / pacman (same strategy as service detection).
fn package_file_list_stdout(package_name: &str, pkg_type_hint: Option<&str>) -> Vec<Vec<u8>> {
    let mut cmds: Vec<(&str, Vec<String>)> = Vec::new();
    let name = package_name.to_string();

    match pkg_type_hint {
        Some("deb") => {
            cmds.push(("dpkg", vec!["-L".into(), name.clone()]));
            cmds.push(("pacman", vec!["-Ql".into(), name.clone()]));
        }
        Some("rpm") => {
            cmds.push(("rpm", vec!["-ql".into(), name.clone()]));
            cmds.push(("pacman", vec!["-Ql".into(), name.clone()]));
        }
        Some("zst") => cmds.push(("pacman", vec!["-Ql".into(), name.clone()])),
        _ => {
            cmds.push(("dpkg", vec!["-L".into(), name.clone()]));
            cmds.push(("rpm", vec!["-ql".into(), name.clone()]));
            cmds.push(("pacman", vec!["-Ql".into(), name]));
        }
    }

    let mut results = Vec::new();
    for (bin, args) in cmds {
        if let Ok(output) = Command::new(bin).args(&args).output() {
            if output.status.success() && !output.stdout.is_empty() {
                results.push(output.stdout);
                break;
            }
        }
    }
    results
}

/// pacman -Ql prints `pkgname /path`; dpkg/rpm print bare paths.
fn normalize_pm_file_line(line: &str) -> &str {
    let line = line.trim();
    if line.starts_with('/') {
        return line;
    }
    if let Some((_left, right)) = line.split_once(' ') {
        if right.starts_with('/') {
            return right.trim();
        }
    }
    line
}

fn prompt_and_fix_sandbox(
    sandbox_path: &Path,
    prompt_behavior: crate::cli::prompts::PromptBehavior,
) -> Result<()> {
    use crate::cli::prompts::Prompt;
    use crate::security::Security;

    let needs_fix = match check_sandbox_permissions(sandbox_path) {
        Ok(needs_fix) => needs_fix,
        Err(e) => {
            tracing::warn!("Failed to check sandbox permissions: {}", e);
            return Ok(());
        }
    };

    if !needs_fix {
        tracing::debug!("Sandbox permissions are correct, skipping prompt");
        return Ok(());
    }

    let is_root = Security::is_root();
    let prompt_msg = if is_root {
        format!(
            "Fix chrome-sandbox permissions for '{}'?",
            sandbox_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        )
    } else {
        format!(
            "Fix chrome-sandbox permissions for '{}'? (requires elevated privileges)",
            sandbox_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        )
    };
    let prompt = Prompt::new(prompt_msg).default_yes();

    let should_fix = match prompt.ask_behavior(prompt_behavior) {
        Ok(v) => v,
        Err(e) => {
            tracing::debug!("Sandbox fix prompt skipped: {}", e);
            println!(
                "    Skipped chrome-sandbox permission fix (non-interactive; use -y to auto-fix)."
            );
            return Ok(());
        }
    };

    if !should_fix {
        println!("    Skipped chrome-sandbox permission fix.");
        println!("    Note: Without this fix, the app may crash with a sandbox error.");
        return Ok(());
    }

    match fix_sandbox_permissions(sandbox_path) {
        Ok(()) => println!(
            "    Fixed chrome-sandbox: {} (root:root 4755)",
            sandbox_path.display()
        ),
        Err(e) => println!("    Warning: could not fix sandbox permissions: {}", e),
    }

    Ok(())
}

/// For Electron-based AppImages: extract chrome-sandbox and fix permissions.
///
/// AppImages bundle chrome-sandbox inside their embedded squashfs filesystem,
/// so the standard `detect_and_prompt_sandbox_fix` cannot find it by scanning
/// the filesystem directory tree. This function:
///
/// 1. Extracts the AppImage via its built-in `--appimage-extract` mechanism.
/// 2. Searches the extracted tree for a chrome-sandbox binary.
/// 3. Copies it to the install directory.
/// 4. Delegates to the standard sandbox permission fix (which will find it
///    there and prompt to fix if needed).
///
/// Extraction happens in a disposable temp directory that is cleaned up
/// automatically.
pub fn detect_appimage_sandbox_and_prompt(
    appimage_path: &Path,
    install_dir: &Path,
    prompt_behavior: crate::cli::prompts::PromptBehavior,
) {
    let temp_dir = match tempfile::tempdir() {
        Ok(d) => d,
        Err(e) => {
            tracing::warn!(
                "Failed to create temp dir for AppImage sandbox extraction: {}",
                e
            );
            return;
        }
    };

    // Use Command::current_dir so the AppImage's --appimage-extract creates
    // ./squashfs-root/ inside our temp dir without changing the parent cwd.
    let status = Command::new(appimage_path)
        .arg("--appimage-extract")
        .current_dir(temp_dir.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    match status {
        Ok(s) if s.success() => {
            let extracted_dir = temp_dir.path().join("squashfs-root");
            if !extracted_dir.exists() {
                tracing::debug!("AppImage extraction did not produce squashfs-root");
                return;
            }

            // Search for chrome-sandbox in the extracted tree.
            // AppImages nest files under usr/share/{appname}/ which can be
            // 3-4 levels deep, so use a generous depth limit.
            if let Some(sandbox_path) = find_sandbox_binary_with_depth(&extracted_dir, 6) {
                let filename = sandbox_path
                    .file_name()
                    .unwrap_or_else(|| OsStr::new("chrome-sandbox"));

                let dest = install_dir.join(filename);
                if let Err(e) = std::fs::copy(&sandbox_path, &dest) {
                    tracing::warn!("Failed to copy sandbox from AppImage: {}", e);
                    return;
                }
                tracing::info!(
                    "Extracted chrome-sandbox from AppImage to {}",
                    dest.display()
                );

                // Delegate to the standard fix which will find the copied
                // sandbox and prompt or auto-fix per prompt_behavior.
                let _ = detect_and_prompt_sandbox_fix(install_dir, prompt_behavior);
            }
        }
        Ok(s) => {
            tracing::debug!(
                "AppImage --appimage-extract failed with status: {:?}",
                s.code()
            );
        }
        Err(e) => {
            tracing::debug!("Failed to run AppImage extraction: {}", e);
        }
    }
    // TempDir drop cleans up the extracted tree.
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::TempDir;

    #[test]
    fn test_find_sandbox_binary_found() {
        let temp_dir = TempDir::new().unwrap();
        let sandbox_path = temp_dir.path().join("chrome-sandbox");
        fs::File::create(&sandbox_path).unwrap();

        let result = find_sandbox_binary(temp_dir.path());
        assert!(result.is_some());
        assert_eq!(result.unwrap(), sandbox_path);
    }

    #[test]
    fn test_find_sandbox_binary_not_found() {
        let temp_dir = TempDir::new().unwrap();
        let result = find_sandbox_binary(temp_dir.path());
        assert!(result.is_none());
    }

    #[test]
    fn test_find_sandbox_in_subdirectory() {
        let temp_dir = TempDir::new().unwrap();
        let sub_dir = temp_dir.path().join("app-dir");
        fs::create_dir(&sub_dir).unwrap();
        let sandbox_path = sub_dir.join("chrome-sandbox");
        fs::File::create(&sandbox_path).unwrap();

        let result = find_sandbox_binary(temp_dir.path());
        assert!(result.is_some());
    }

    #[test]
    fn test_check_sandbox_permissions_needs_fix() {
        let temp_dir = TempDir::new().unwrap();
        let sandbox_path = temp_dir.path().join("chrome-sandbox");
        fs::File::create(&sandbox_path).unwrap();

        // Set wrong permissions (644)
        let mut perms = fs::metadata(&sandbox_path).unwrap().permissions();
        perms.set_mode(0o644);
        fs::set_permissions(&sandbox_path, perms).unwrap();

        let needs_fix = check_sandbox_permissions(&sandbox_path).unwrap();
        assert!(needs_fix);
    }

    #[test]
    fn test_check_sandbox_permissions_correct() {
        let temp_dir = TempDir::new().unwrap();
        let sandbox_path = temp_dir.path().join("chrome-sandbox");
        fs::File::create(&sandbox_path).unwrap();

        // Set correct permissions (4755)
        let mut perms = fs::metadata(&sandbox_path).unwrap().permissions();
        perms.set_mode(SANDBOX_PERMISSIONS_MODE);
        fs::set_permissions(&sandbox_path, perms).unwrap();

        // Check what the actual mode is (setuid may not work as non-root)
        let metadata = fs::metadata(&sandbox_path).unwrap();
        let actual_mode = metadata.permissions().mode();
        let mode_without_file_type = actual_mode & 0o7777;
        println!("Actual mode after setting 0o4755: {:o}", actual_mode);

        let needs_fix = check_sandbox_permissions(&sandbox_path).unwrap();
        #[cfg(unix)]
        let owner_is_root = {
            use std::os::unix::fs::MetadataExt;
            metadata.uid() == 0
        };
        #[cfg(not(unix))]
        let owner_is_root = true;

        let expected_needs_fix =
            mode_without_file_type != SANDBOX_PERMISSIONS_MODE || !owner_is_root;
        assert_eq!(
            needs_fix, expected_needs_fix,
            "Mismatch for mode={:o}, owner_is_root={}",
            mode_without_file_type, owner_is_root
        );
    }

    #[test]
    fn test_find_sandbox_binary_respects_max_depth_limit() {
        let temp_dir = TempDir::new().unwrap();
        let deep_dir = temp_dir.path().join("level1/level2/level3");
        fs::create_dir_all(&deep_dir).unwrap();
        let sandbox_path = deep_dir.join("chrome-sandbox");
        fs::File::create(&sandbox_path).unwrap();

        // Default depth is 3, which should not reach level3 in this recursion model.
        let result = find_sandbox_binary(temp_dir.path());
        assert!(result.is_none());

        // Verify that increasing depth would find the same binary.
        let deeper_result = find_sandbox_binary_with_depth(temp_dir.path(), 4);
        assert_eq!(deeper_result, Some(sandbox_path));
    }
}
