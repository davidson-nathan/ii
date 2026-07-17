//! Undo command handler

use crate::cli::output::Output;
use crate::cli::prompts::Prompt;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::{Action, History};

/// Get a human-readable description of the reverse action.
///
/// Note: This is only called for undoable actions. Update operations
/// are filtered out by get_undo_operation() before reaching this.
fn reverse_action_description(action: &Action) -> &'static str {
    match action {
        Action::Install
        | Action::InstallSys
        | Action::InstallCross
        | Action::InstallGit
        | Action::InstallAppImage
        | Action::InstallFlatpak => "remove",
        Action::Remove | Action::Purge => "install",
        // Update operations are not undoable and will be rejected by get_undo_operation()
        Action::Update => {
            unreachable!("Update operations should not reach reverse_action_description")
        }
        Action::Unknown(_) => {
            unreachable!("Unknown actions should not reach reverse_action_description")
        }
    }
}

/// Get a human-readable label for an action.
fn action_label(action: &Action) -> &'static str {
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
        Action::Unknown(_) => "unknown",
    }
}

/// Undo an operation
pub async fn cmd_undo(
    config: &Config,
    history: &mut History,
    id: Option<i64>,
    auto_yes: bool,
    no_confirm: bool,
) -> Result<()> {
    let out = Output::new();
    let operation = history.get_undo_operation(id)?;

    let reverse_label = reverse_action_description(&operation.action);
    let action_label = action_label(&operation.action);

    // Show the operation that will be undone
    let slot = if operation.slot == "default" {
        String::new()
    } else {
        format!(" @{}", operation.slot)
    };
    let version = operation
        .version
        .as_deref()
        .map(|v| format!(" v{}", v))
        .unwrap_or_default();

    out.blank();
    out.section_header("Undo Operation");
    out.blank();

    // Show the original operation details
    out.print("  Original operation:");
    out.print(format!("    ID:        #{}", operation.id));
    out.print(format!(
        "    Date:      {}",
        operation.timestamp.format("%Y-%m-%d %H:%M:%S")
    ));
    out.print(format!("    Action:    {}", action_label));
    out.print(format!(
        "    Package:   {}{}{}",
        operation.package, slot, version
    ));
    out.print(format!("    Source:    {}", operation.source));
    if let Some(cmd) = &operation.command {
        out.print(format!("    Command:   {}", cmd));
    }

    out.blank();
    out.print(format!("  Reverse action: {}", reverse_label));

    // Build the reverse command for display
    // Note: Update operations are filtered out by get_undo_operation()
    let reverse_cmd = match operation.action {
        Action::Install
        | Action::InstallSys
        | Action::InstallCross
        | Action::InstallGit
        | Action::InstallAppImage
        | Action::InstallFlatpak => {
            format!("ii remove {}", operation.package)
        }
        Action::Remove | Action::Purge => {
            format!("ii install {}", operation.package)
        }
        // Update operations are not undoable and should never reach here
        Action::Update => {
            unreachable!("Update operations should be rejected by get_undo_operation()")
        }
        Action::Unknown(_) => {
            unreachable!("Unknown actions should be rejected by get_undo_operation()")
        }
    };
    out.print(format!("  Equivalent: {}", reverse_cmd));
    out.blank();

    // Ask for confirmation
    let confirmed = Prompt::new(format!(
        "Undo operation #{} ({})?",
        operation.id, operation.package
    ))
    .default_no()
    .ask(auto_yes, no_confirm)?;

    if !confirmed {
        out.print("Undo cancelled.");
        return Ok(());
    }

    tracing::info!(
        "Undoing operation {} ({}, package={})",
        operation.id,
        operation.action,
        operation.package
    );

    crate::app::workflow::undo(config, history, &operation).await?;
    let undo_id = history.record_undo(&operation)?;

    tracing::info!(
        "Successfully undid operation {} with undo operation id {}",
        operation.id,
        undo_id
    );
    out.success(format!(
        "Operation #{} undone successfully (undo op #{})",
        operation.id, undo_id
    ));
    out.print(format!(
        "Use 'ii redo {}' to redo this operation.",
        operation.id
    ));

    Ok(())
}
