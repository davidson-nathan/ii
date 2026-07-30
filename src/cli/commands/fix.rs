//! Recovery commands (`ii fix ...`).

use crate::app::common::pm_locks::{
    inspect_all_locks, remove_stale_lock, KnownLock, LockAction, LockHolder, LockStatus,
};
use crate::cli::output::Output;
use crate::cli::prompts::{Prompt, PromptBehavior};
use crate::core::errors::{IiError, Result};
use crate::security::Security;

/// Inspect and optionally clear stale package-manager database locks.
///
/// Safety:
/// - Only allowlisted lock paths are considered.
/// - Locks held by a live process are never removed.
/// - Removal requires root and confirmation (unless `-y` / dry-run).
pub fn cmd_fix_locks(dry_run: bool, prompt_behavior: PromptBehavior) -> Result<()> {
    let out = Output::new();
    out.section_header("Package manager locks");

    let report = inspect_all_locks()?;
    let present: Vec<(KnownLock, LockStatus)> = report
        .into_iter()
        .filter(|(_, status)| !matches!(status, LockStatus::Absent))
        .collect();

    if present.is_empty() {
        out.success("No package manager lock files are present.");
        return Ok(());
    }

    let mut stale: Vec<KnownLock> = Vec::new();
    let mut held_count = 0usize;

    for (lock, status) in &present {
        match status {
            LockStatus::Absent => {}
            LockStatus::Stale => {
                out.print(format!(
                    "  {}  {}  STALE (no process holds this lock)",
                    lock.manager,
                    lock.path.display()
                ));
                stale.push(lock.clone());
            }
            LockStatus::Held { holders } => {
                held_count += 1;
                out.print(format!(
                    "  {}  {}  HELD",
                    lock.manager,
                    lock.path.display()
                ));
                for holder in holders {
                    out.print(format_holder(holder));
                }
            }
        }
    }

    if held_count > 0 {
        out.blank();
        out.warning(
            "Held locks are in use. Wait for the package manager to finish, or stop that process intentionally.",
        );
    }

    if stale.is_empty() {
        out.blank();
        out.info("No stale locks to remove.");
        return Ok(());
    }

    out.blank();
    if dry_run {
        out.info(format!(
            "Dry run: would remove {} stale lock(s).",
            stale.len()
        ));
        for lock in &stale {
            out.print(format!("  would remove: {}", lock.path.display()));
        }
        return Ok(());
    }

    if !Security::is_root() {
        out.warning(format!(
            "Found {} stale lock(s). Removal requires root.",
            stale.len()
        ));
        return Err(IiError::PrivilegeError(
            "Removing package manager locks requires root privileges.".to_string(),
        ));
    }

    let proceed = Prompt::new(format!(
        "Remove {} stale package manager lock(s)?",
        stale.len()
    ))
    .default_yes()
    .ask_behavior(prompt_behavior)?;

    if !proceed {
        out.info("No locks removed.");
        return Ok(());
    }

    let mut removed = 0usize;
    for lock in &stale {
        // Re-inspect immediately before delete to avoid races.
        match remove_stale_lock(&lock.path)? {
            LockAction::Removed => {
                removed += 1;
            }
            LockAction::SkippedAbsent => {}
            LockAction::SkippedHeld { holders } => {
                out.warning(format!(
                    "Refusing to remove {} (now held)",
                    lock.path.display()
                ));
                for holder in &holders {
                    out.print(format_holder(holder));
                }
            }
            LockAction::NeedsRoot => {
                return Err(IiError::PrivilegeError(
                    "Removing package manager locks requires root privileges.".to_string(),
                ));
            }
            LockAction::WouldRemove | LockAction::Declined => {}
        }
    }

    if removed > 0 {
        out.success(format!("Removed {removed} stale lock(s)."));
        out.info("Retry the previous command (for example: sudo ii refresh).");
    } else {
        out.info("No locks were removed.");
    }

    Ok(())
}

fn format_holder(holder: &LockHolder) -> String {
    format!("    holder: pid {}  {}", holder.pid, holder.command)
}
