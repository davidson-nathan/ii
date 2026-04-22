//! History command handler

use std::collections::BTreeMap;

use crate::cli::output::Output;
use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, History};
use crate::core::source::PackageSource;

/// Convert an action to a human-readable label for display.
fn action_display_label(action: &Action) -> &'static str {
    match action {
        Action::Install => "install",
        Action::Remove => "remove",
        Action::InstallSys => "install (native)",
        Action::InstallCross => "install (cross)",
        Action::InstallGit => "install (git)",
        Action::InstallAppImage => "install (appimage)",
        Action::InstallFlatpak => "install (flatpak)",
        Action::Update => "update",
        Action::Purge => "purge",
    }
}

/// Convert a package source to a short display label.
fn source_display_label(source: &PackageSource) -> &'static str {
    match source {
        PackageSource::Native => "native",
        PackageSource::CrossDeb => "deb",
        PackageSource::CrossRpm => "rpm",
        PackageSource::CrossTar => "tar",
        PackageSource::GitHub => "git",
        PackageSource::GitLab => "git",
        PackageSource::AppImage => "appimage",
        PackageSource::Flatpak => "flatpak",
    }
}

/// Show operation history
pub fn cmd_history(
    history: &History,
    limit: Option<usize>,
    package: Option<&str>,
    operation: Option<&str>,
    source: Option<&str>,
) -> Result<()> {
    let out = Output::new();
    let operation_filter = operation
        .map(|value| value.parse::<Action>())
        .transpose()
        .map_err(|e| {
            IiError::ValidationError(format!(
                "Invalid operation '{}': {}",
                operation.unwrap_or_default(),
                e
            ))
        })?;
    let source_filter = source
        .map(|value| value.parse::<PackageSource>())
        .transpose()
        .map_err(|e| {
            IiError::ValidationError(format!(
                "Invalid source '{}': {}",
                source.unwrap_or_default(),
                e
            ))
        })?;

    let operations = history.list_filtered(limit, package, operation_filter, source_filter)?;

    if operations.is_empty() {
        out.section_header("Transaction History");
        out.print("No transactions recorded.");
        return Ok(());
    }

    out.section_header("Transaction History");
    out.blank();

    // Display header like dnf history
    out.print(format!(
        "{:<6} {:<20} {:<14} {:<12} {:<24} {}",
        "ID", "Date", "Action", "Type", "Package", "Command"
    ));
    out.separator_with('-', 110);

    for op in &operations {
        let slot = if op.slot == "default" {
            String::new()
        } else {
            format!("@{}", op.slot)
        };
        let version = op
            .version
            .as_deref()
            .map(|v| format!(" v{}", v))
            .unwrap_or_default();
        let undone_marker = if op.undone {
            " [undone]"
        } else {
            ""
        };

        let action_label = action_display_label(&op.action);
        let source_label = source_display_label(&op.source);
        let pkg_display = format!("{}{}{}{}", op.package, slot, version, undone_marker);

        let date_display = op.timestamp.format("%Y-%m-%d %H:%M:%S").to_string();
        let cmd_display = op
            .command
            .as_deref()
            .unwrap_or("-");

        out.print(format!(
            "{:<6} {:<20} {:<14} {:<12} {:<24} {}",
            op.id, date_display, action_label, source_label, pkg_display, cmd_display
        ));
    }

    // Summary
    let mut counts = BTreeMap::new();
    for op in &operations {
        *counts
            .entry(action_display_label(&op.action))
            .or_insert(0usize) += 1;
    }

    out.blank();
    out.separator_with('-', 110);
    out.print(format!("Transactions shown: {}", operations.len()));
    for (action, count) in counts {
        out.print(format!("  - {}: {}", action, count));
    }

    out.blank();
    out.print(":: Use 'ii undo <id>' to undo a transaction");
    out.print(":: Use 'ii redo <id>' to redo an undone transaction");

    Ok(())
}
