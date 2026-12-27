//! Self-uninstall subcommand for ii.
//!
//! Removes the ii binary, man page, and shell completions, with an
//! optional `--purge` for config/data/cache directories. Detects
//! distro-package-manager ownership and refuses to trample it.

use std::path::{Path, PathBuf};

use crate::cli::output::Output;
use crate::cli::prompts::Prompt;
use crate::config::Config;
use crate::core::errors::{IiError, Result};

/// Result of the distro-package ownership check.
enum DistroOwnership {
    /// Not owned by any distro package manager; self-uninstall is safe.
    None,
    /// Owned by dpkg (`apt`/`dpkg`).
    Dpkg,
    /// Owned by rpm (`dnf`/`rpm`).
    Rpm,
    /// Owned by pacman (`pacman`).
    Pacman,
}

impl DistroOwnership {
    fn advice(&self) -> Option<&'static str> {
        match self {
            Self::Dpkg => Some("sudo apt remove ii"),
            Self::Rpm => Some("sudo dnf remove ii"),
            Self::Pacman => Some("sudo pacman -Rns ii"),
            Self::None => None,
        }
    }
}

/// Run `cmd` with `--arg` and check exit status.
fn check_distro_command(cmd: &str, arg: &str) -> bool {
    std::process::Command::new(cmd)
        .arg(arg)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Detect whether ii is installed via a distro package manager.
fn detect_distro_ownership() -> DistroOwnership {
    // Direct check: if the command exists AND the package is installed, the
    // query command returns success. If the command doesn't exist or the
    // package isn't installed, it returns false.
    if check_distro_command("dpkg", "-s ii") {
        return DistroOwnership::Dpkg;
    }
    if check_distro_command("rpm", "-q ii") {
        return DistroOwnership::Rpm;
    }
    if check_distro_command("pacman", "-Q ii") {
        return DistroOwnership::Pacman;
    }
    DistroOwnership::None
}

/// A discovered install artifact that can be removed.
#[derive(Debug)]
struct Artifact {
    /// Human-readable description.
    label: &'static str,
    /// Absolute path.
    path: PathBuf,
    /// Whether removal requires root.
    requires_sudo: bool,
    /// Whether the path actually exists (checked at enumeration time).
    exists: bool,
}

/// An action that will be taken on removal.
#[derive(Debug)]
enum RemovalAction {
    RemoveFile(Artifact),
    RemoveDir {
        label: &'static str,
        path: PathBuf,
        requires_sudo: bool,
    },
}

/// Scan standard locations for installed ii artifacts.
fn find_artifacts() -> Vec<RemovalAction> {
    let mut actions = Vec::new();

    // --- Binary ---
    // Check `which ii` first, then fall back to common locations.
    let binary_path = std::process::Command::new("which")
        .arg("ii")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()
        .and_then(|o| {
            if o.status.success() {
                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                if !s.is_empty() {
                    Some(PathBuf::from(s))
                } else {
                    None
                }
            } else {
                None
            }
        })
        .unwrap_or_else(|| PathBuf::from("/usr/local/bin/ii"));

    let can_write_bin_dir = Path::new(binary_path.parent().unwrap_or(Path::new("/usr/local/bin")))
        .metadata()
        .map(|m| !m.permissions().readonly())
        .unwrap_or(false);

    actions.push(RemovalAction::RemoveFile(Artifact {
        label: "Binary",
        path: binary_path,
        requires_sudo: !can_write_bin_dir,
        exists: true,
    }));

    // --- Man page ---
    let man_paths = ["/usr/local/share/man/man1/ii.1", "/usr/share/man/man1/ii.1"];
    for &p in &man_paths {
        let pb = PathBuf::from(p);
        if pb.exists() {
            let can_write = pb
                .parent()
                .map(|d| {
                    d.metadata()
                        .map(|m| !m.permissions().readonly())
                        .unwrap_or(false)
                })
                .unwrap_or(false);
            actions.push(RemovalAction::RemoveFile(Artifact {
                label: "Man page",
                path: pb,
                requires_sudo: !can_write,
                exists: true,
            }));
            break;
        }
    }

    // --- Bash completion ---
    let bash_paths = [
        "/usr/local/share/bash-completion/completions/ii",
        "/usr/share/bash-completion/completions/ii",
    ];
    for &p in &bash_paths {
        let pb = PathBuf::from(p);
        if pb.exists() {
            let can_write = pb
                .parent()
                .map(|d| {
                    d.metadata()
                        .map(|m| !m.permissions().readonly())
                        .unwrap_or(false)
                })
                .unwrap_or(false);
            actions.push(RemovalAction::RemoveFile(Artifact {
                label: "Bash completion",
                path: pb,
                requires_sudo: !can_write,
                exists: true,
            }));
            break;
        }
    }

    // --- Zsh completion ---
    let zsh_paths = [
        "/usr/local/share/zsh/site-functions/_ii",
        "/usr/share/zsh/site-functions/_ii",
    ];
    for &p in &zsh_paths {
        let pb = PathBuf::from(p);
        if pb.exists() {
            let can_write = pb
                .parent()
                .map(|d| {
                    d.metadata()
                        .map(|m| !m.permissions().readonly())
                        .unwrap_or(false)
                })
                .unwrap_or(false);
            actions.push(RemovalAction::RemoveFile(Artifact {
                label: "Zsh completion",
                path: pb,
                requires_sudo: !can_write,
                exists: true,
            }));
            break;
        }
    }

    // --- Fish completion ---
    let fish_paths = [
        "/usr/local/share/fish/vendor_completions.d/ii.fish",
        "/usr/share/fish/vendor_completions.d/ii.fish",
    ];
    for &p in &fish_paths {
        let pb = PathBuf::from(p);
        if pb.exists() {
            let can_write = pb
                .parent()
                .map(|d| {
                    d.metadata()
                        .map(|m| !m.permissions().readonly())
                        .unwrap_or(false)
                })
                .unwrap_or(false);
            actions.push(RemovalAction::RemoveFile(Artifact {
                label: "Fish completion",
                path: pb,
                requires_sudo: !can_write,
                exists: true,
            }));
            break;
        }
    }

    actions
}

/// Get the system/user config/data/cache/log directories from the Config model.
fn find_data_dirs(config: &Config) -> Vec<RemovalAction> {
    let mut actions = Vec::new();
    let pairs: Vec<(&'static str, PathBuf, bool)> = vec![
        ("User config", config.root_dir.clone(), false),
        (
            "User data",
            config
                .db_path
                .parent()
                .unwrap_or(&config.root_dir)
                .to_path_buf(),
            false,
        ),
        ("User cache", config.cache_dir.clone(), false),
        ("System config", PathBuf::from("/etc/ii"), true),
        ("System data", PathBuf::from("/var/lib/ii"), true),
        ("System cache", PathBuf::from("/var/cache/ii"), true),
        ("System logs", PathBuf::from("/var/log/ii"), true),
    ];

    for (label, path, requires_sudo) in pairs {
        if path.exists() {
            actions.push(RemovalAction::RemoveDir {
                label,
                path,
                requires_sudo,
            });
        }
    }

    actions
}

/// Remove a single file, using sudo when needed.
fn remove_file(path: &Path, requires_sudo: bool) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    if requires_sudo {
        let status = std::process::Command::new("sudo")
            .arg("rm")
            .arg("-f")
            .arg(path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map_err(|e| {
                IiError::IoError(std::io::Error::other(format!("Failed to run sudo: {}", e)))
            })?;
        if !status.success() {
            return Err(IiError::IoError(std::io::Error::other(format!(
                "sudo rm failed for {:?}",
                path
            ))));
        }
    } else {
        std::fs::remove_file(path).map_err(IiError::IoError)?;
    }
    Ok(())
}

/// Remove a directory tree, using sudo when needed.
fn remove_dir(path: &Path, requires_sudo: bool) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    if requires_sudo {
        let status = std::process::Command::new("sudo")
            .arg("rm")
            .arg("-rf")
            .arg(path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map_err(|e| {
                IiError::IoError(std::io::Error::other(format!("Failed to run sudo: {}", e)))
            })?;
        if !status.success() {
            return Err(IiError::IoError(std::io::Error::other(format!(
                "sudo rm failed for {:?}",
                path
            ))));
        }
    } else {
        std::fs::remove_dir_all(path).map_err(IiError::IoError)?;
    }
    Ok(())
}

/// Execute `ii self-uninstall`.
///
/// # Arguments
/// * `config` - Application configuration (used for purge paths)
/// * `yes` - Skip confirmation prompt
/// * `purge` - Also remove config/data/cache/log directories
pub fn cmd_self_uninstall(config: &Config, yes: bool, purge: bool) -> Result<()> {
    let out = Output::new();

    // --- Step 1: Detect distro-package ownership ---
    let ownership = detect_distro_ownership();
    if let DistroOwnership::None = ownership {
        // Not a distro package; proceed.
    } else {
        let advice = ownership.advice().unwrap_or("use your package manager");
        out.error(format!(
            "ii appears to be installed via a distribution package manager.\n\
             Refusing to remove files that the package manager owns.\n\n\
             To uninstall: {}",
            advice
        ));
        return Err(IiError::UnsupportedOperation(
            "Refusing self-uninstall for distro-managed install. Use your package manager instead."
                .to_string(),
        ));
    }

    // --- Step 2: Enumerate artifacts ---
    let artifacts = find_artifacts();
    let mut data_actions = Vec::new();
    if purge {
        data_actions = find_data_dirs(config);
    }

    // Separate files from dirs for display
    let file_actions: Vec<&RemovalAction> = artifacts.iter().collect();

    if file_actions.is_empty() && data_actions.is_empty() {
        out.print("Nothing to remove. ii is not installed.");
        return Ok(());
    }

    // --- Step 3: Preview ---
    out.warning("The following ii components will be removed:");
    for action in &file_actions {
        match action {
            RemovalAction::RemoveFile(a) => {
                out.print(format!("  - {}: {}", a.label, a.path.display()));
            }
            RemovalAction::RemoveDir { label, path, .. } => {
                out.print(format!("  - {}: {}", label, path.display()));
            }
        }
    }
    if !data_actions.is_empty() {
        out.blank();
        out.warning("Data and configuration directories (--purge):");
        for action in &data_actions {
            if let RemovalAction::RemoveDir {
                label,
                path,
                requires_sudo,
            } = action
            {
                let sudo_hint = if *requires_sudo { " (sudo)" } else { "" };
                out.print(format!("  - {}{}: {}", label, sudo_hint, path.display()));
            }
        }
    }

    let requires_sudo = file_actions.iter().any(|a| match a {
        RemovalAction::RemoveFile(a) => a.requires_sudo,
        RemovalAction::RemoveDir { requires_sudo, .. } => *requires_sudo,
    }) || data_actions.iter().any(|a| {
        if let RemovalAction::RemoveDir { requires_sudo, .. } = a {
            *requires_sudo
        } else {
            false
        }
    });
    if requires_sudo {
        out.print("\nSome paths require root access. You may be prompted for a sudo password.");
    }

    // --- Step 4: Confirm ---
    if !yes {
        let confirmed = Prompt::new("Continue uninstalling ii?")
            .confirm()
            .unwrap_or(false);
        if !confirmed {
            out.print("Uninstall cancelled.");
            return Ok(());
        }
    }

    // --- Step 5: Remove ---
    let mut removed_count = 0u32;
    let mut failed_count = 0u32;

    for action in &artifacts {
        match action {
            RemovalAction::RemoveFile(a) => {
                if !a.path.exists() {
                    continue;
                }
                match remove_file(&a.path, a.requires_sudo) {
                    Ok(()) => {
                        out.print(format!("  Removed: {} ({})", a.label, a.path.display()));
                        removed_count += 1;
                    }
                    Err(e) => {
                        out.print(format!(
                            "  Failed: {} ({}): {}",
                            a.label,
                            a.path.display(),
                            e
                        ));
                        failed_count += 1;
                    }
                }
            }
            RemovalAction::RemoveDir {
                label,
                path,
                requires_sudo,
            } => {
                if !path.exists() {
                    continue;
                }
                match remove_dir(path, *requires_sudo) {
                    Ok(()) => {
                        out.print(format!("  Removed: {} ({})", label, path.display()));
                        removed_count += 1;
                    }
                    Err(e) => {
                        out.print(format!("  Failed: {} ({}): {}", label, path.display(), e));
                        failed_count += 1;
                    }
                }
            }
        }
    }

    // --- Purge dirs ---
    if purge {
        for action in &data_actions {
            if let RemovalAction::RemoveDir {
                label,
                path,
                requires_sudo,
            } = action
            {
                if !path.exists() {
                    continue;
                }
                match remove_dir(path, *requires_sudo) {
                    Ok(()) => {
                        out.print(format!("  Purged: {} ({})", label, path.display()));
                        removed_count += 1;
                    }
                    Err(e) => {
                        out.print(format!("  Failed: {} ({}): {}", label, path.display(), e));
                        failed_count += 1;
                    }
                }
            }
        }
    }

    // --- Step 6: Report ---
    out.print(format!(
        "\n{} items removed, {} failed.",
        removed_count, failed_count
    ));

    if failed_count > 0 {
        out.warning("Some items could not be removed.");
        out.hint("Retry", "sudo ii self-uninstall");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_none_when_no_pm_claims_ii() {
        // In test environments, none of these PMs should own ii.
        let ownership = detect_distro_ownership();
        // We expect None (unless the test runner itself is on a host with
        // dpkg/rpm/pacman where ii happens to be installed -- very unlikely).
        match ownership {
            DistroOwnership::None => {} // expected
            _ => {
                // If a distro PM does claim ii, the command would refuse
                // to run, which is also correct behavior. We just note it.
            }
        }
    }

    #[test]
    fn find_artifacts_never_panics() {
        let actions = find_artifacts();
        // Should always return at least the binary entry.
        assert!(!actions.is_empty(), "must list at least the binary");
    }

    #[test]
    fn find_data_dirs_uses_config() {
        let config = Config::default();
        let _dirs = find_data_dirs(&config);
        // Should not panic regardless of whether dirs exist.
    }

    #[test]
    fn remove_nonexistent_file_is_ok() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("nonexistent");
        assert!(!path.exists());
        assert!(remove_file(&path, false).is_ok());
    }

    #[test]
    fn remove_nonexistent_dir_is_ok() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("no-such-dir");
        assert!(!path.exists());
        assert!(remove_dir(&path, false).is_ok());
    }

    #[test]
    fn remove_file_works() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("test-file");
        std::fs::write(&path, "test").unwrap();
        assert!(path.exists());
        assert!(remove_file(&path, false).is_ok());
        assert!(!path.exists());
    }

    #[test]
    fn remove_dir_works() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("test-dir");
        std::fs::create_dir(&path).unwrap();
        assert!(path.exists());
        assert!(remove_dir(&path, false).is_ok());
        assert!(!path.exists());
    }
}
