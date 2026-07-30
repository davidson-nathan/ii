//! Safe package-manager database lock inspection and stale-lock removal.
//!
//! After a package manager is interrupted (for example with Ctrl+C), lock
//! files such as `/var/lib/pacman/db.lck` can remain even though no process
//! holds them. Removing a lock while a real package manager still holds it
//! is unsafe. This module only removes paths from a fixed allowlist and only
//! when no process has the file open.

use std::fs;
use std::path::{Path, PathBuf};

use crate::core::errors::{IiError, Result};
use crate::security::Security;

/// A known package-manager lock file on the allowlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownLock {
    /// Package manager family label (pacman, dpkg, apt, ...).
    pub manager: &'static str,
    /// Absolute path of the lock file.
    pub path: PathBuf,
}

/// Process that currently holds a lock open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockHolder {
    pub pid: u32,
    pub command: String,
}

/// Inspection result for one known lock path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockStatus {
    /// Lock file is not present.
    Absent,
    /// Lock file exists and at least one process holds it open.
    Held { holders: Vec<LockHolder> },
    /// Lock file exists and no process holds it open (safe to remove).
    Stale,
}

/// Outcome of attempting to clear one lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockAction {
    SkippedAbsent,
    SkippedHeld { holders: Vec<LockHolder> },
    WouldRemove,
    Removed,
    NeedsRoot,
    Declined,
}

/// Built-in allowlist of package manager lock files.
///
/// Only these paths may ever be removed by `ii fix locks`.
pub fn known_locks() -> Vec<KnownLock> {
    vec![
        KnownLock {
            manager: "pacman",
            path: PathBuf::from("/var/lib/pacman/db.lck"),
        },
        KnownLock {
            manager: "dpkg",
            path: PathBuf::from("/var/lib/dpkg/lock"),
        },
        KnownLock {
            manager: "dpkg",
            path: PathBuf::from("/var/lib/dpkg/lock-frontend"),
        },
        KnownLock {
            manager: "apt",
            path: PathBuf::from("/var/cache/apt/archives/lock"),
        },
        KnownLock {
            manager: "rpm",
            path: PathBuf::from("/var/lib/rpm/.rpm.lock"),
        },
    ]
}

/// Return true when `path` is on the built-in allowlist.
pub fn is_allowlisted_lock(path: &Path) -> bool {
    known_locks().iter().any(|lock| lock.path == path)
}

/// Inspect a single lock path.
pub fn inspect_lock(path: &Path) -> Result<LockStatus> {
    if !path.exists() {
        return Ok(LockStatus::Absent);
    }
    let holders = find_holders(path)?;
    if holders.is_empty() {
        Ok(LockStatus::Stale)
    } else {
        Ok(LockStatus::Held { holders })
    }
}

/// Find processes that currently have `path` open via `/proc`.
///
/// Uses file descriptor symlinks under `/proc/<pid>/fd`. This does not require
/// external tools (`fuser`/`lsof`) and works for the common package manager
/// lock files.
pub fn find_holders(path: &Path) -> Result<Vec<LockHolder>> {
    let target = normalize_existing_path(path)?;
    let mut holders = Vec::new();

    let proc = fs::read_dir("/proc").map_err(IiError::IoError)?;
    for entry in proc.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Ok(pid) = name.parse::<u32>() else {
            continue;
        };
        // Skip self: the inspector may open paths transiently, but we only
        // care about other package-manager holders. Including self would make
        // any open-file probe during tests harder; self is never a PM.
        if pid == std::process::id() {
            continue;
        }

        let fd_dir = entry.path().join("fd");
        let Ok(fds) = fs::read_dir(&fd_dir) else {
            continue;
        };
        let mut holds = false;
        for fd in fds.flatten() {
            let Ok(link) = fs::read_link(fd.path()) else {
                continue;
            };
            if paths_match(&target, &link) {
                holds = true;
                break;
            }
        }
        if !holds {
            continue;
        }
        let command = read_cmdline(pid).unwrap_or_else(|| format!("pid {pid}"));
        holders.push(LockHolder { pid, command });
    }

    holders.sort_by_key(|h| h.pid);
    holders.dedup_by_key(|h| h.pid);
    Ok(holders)
}

/// Remove a stale allowlisted lock file.
///
/// Refuses when:
/// - the path is not on the allowlist
/// - the lock is absent
/// - any process holds the lock open
/// - the process is not root (lock paths live under system directories)
pub fn remove_stale_lock(path: &Path) -> Result<LockAction> {
    if !is_allowlisted_lock(path) {
        return Err(IiError::InvalidOperation(format!(
            "Refusing to remove non-allowlisted path: {}",
            path.display()
        )));
    }

    match inspect_lock(path)? {
        LockStatus::Absent => Ok(LockAction::SkippedAbsent),
        LockStatus::Held { holders } => Ok(LockAction::SkippedHeld { holders }),
        LockStatus::Stale => {
            if !Security::is_root() {
                return Ok(LockAction::NeedsRoot);
            }
            fs::remove_file(path).map_err(IiError::IoError)?;
            // Re-check: if something recreated or raced, report clearly.
            if path.exists() {
                return Err(IiError::InvalidOperation(format!(
                    "Lock still present after removal: {}",
                    path.display()
                )));
            }
            Ok(LockAction::Removed)
        }
    }
}

/// Inspect every known lock path.
pub fn inspect_all_locks() -> Result<Vec<(KnownLock, LockStatus)>> {
    let mut out = Vec::new();
    for lock in known_locks() {
        let status = inspect_lock(&lock.path)?;
        out.push((lock, status));
    }
    Ok(out)
}

fn normalize_existing_path(path: &Path) -> Result<PathBuf> {
    // Prefer canonical form so /proc fd links match.
    match fs::canonicalize(path) {
        Ok(p) => Ok(p),
        Err(_) => Ok(path.to_path_buf()),
    }
}

fn paths_match(target: &Path, candidate: &Path) -> bool {
    if target == candidate {
        return true;
    }
    // fd links are sometimes absolute already; compare lossless string form.
    target.as_os_str() == candidate.as_os_str()
}

fn read_cmdline(pid: u32) -> Option<String> {
    let raw = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    if raw.is_empty() {
        return None;
    }
    let text = raw
        .split(|b| *b == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).into_owned())
        .collect::<Vec<_>>()
        .join(" ");
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    use std::process::{Command, Stdio};
    use std::thread;
    use std::time::Duration;
    use tempfile::TempDir;

    #[test]
    fn allowlist_includes_pacman_and_dpkg() {
        let locks = known_locks();
        assert!(locks.iter().any(|l| l.path.ends_with("pacman/db.lck")));
        assert!(locks
            .iter()
            .any(|l| l.path.ends_with("dpkg/lock-frontend")));
    }

    #[test]
    fn non_allowlisted_path_cannot_be_removed() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("evil.lck");
        File::create(&path).unwrap();
        let err = remove_stale_lock(&path).unwrap_err();
        assert!(err.to_string().contains("non-allowlisted"));
    }

    #[test]
    fn absent_lock_status() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("missing.lck");
        assert_eq!(inspect_lock(&path).unwrap(), LockStatus::Absent);
    }

    #[test]
    fn open_file_is_detected_as_holder_via_child() {
        // Spawn a child that holds the file open so the holder is not our
        // own PID (find_holders skips self).
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("held.lck");
        {
            let mut f = File::create(&path).unwrap();
            writeln!(f, "lock").unwrap();
        }

        let path_str = path.to_string_lossy().into_owned();
        let mut child = Command::new("bash")
            .arg("-c")
            .arg(format!("exec 3<\"{path_str}\"; sleep 30"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn holder");

        // Give the child time to open the fd.
        for _ in 0..50 {
            thread::sleep(Duration::from_millis(20));
            let holders = find_holders(&path).unwrap();
            if holders.iter().any(|h| h.pid == child.id()) {
                let _ = child.kill();
                let _ = child.wait();
                return;
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        panic!("child holder was not detected for {}", path.display());
    }

    #[test]
    fn stale_lock_has_no_holders() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("stale.lck");
        File::create(&path).unwrap();
        // Ensure world-readable for /proc inspection consistency.
        let mut perms = fs::metadata(&path).unwrap().permissions();
        perms.set_mode(0o644);
        fs::set_permissions(&path, perms).unwrap();

        assert_eq!(inspect_lock(&path).unwrap(), LockStatus::Stale);
    }
}
