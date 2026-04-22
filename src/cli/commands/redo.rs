//! Redo command handler

use crate::cli::output::Output;
use crate::cli::prompts::Prompt;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::{Action, History};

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
    }
}

/// Redo an undone operation.
pub async fn cmd_redo(
    config: &Config,
    history: &mut History,
    id: Option<i64>,
    auto_yes: bool,
    no_confirm: bool,
) -> Result<()> {
    let out = Output::new();
    let operation = history.get_redo_operation(id)?;

    let action_label = action_label(&operation.action);

    // Show the operation that will be redone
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
    out.section_header("Redo Operation");
    out.blank();

    out.print(format!("  Operation to redo:"));
    out.print(format!(
        "    ID:        #{}",
        operation.id
    ));
    out.print(format!(
        "    Date:      {}",
        operation.timestamp.format("%Y-%m-%d %H:%M:%S")
    ));
    out.print(format!(
        "    Action:    {}",
        action_label
    ));
    out.print(format!(
        "    Package:   {}{}{}",
        operation.package, slot, version
    ));
    out.print(format!(
        "    Source:    {}",
        operation.source
    ));
    if let Some(cmd) = &operation.command {
        out.print(format!("    Command:   {}", cmd));
    }

    out.blank();

    // Ask for confirmation
    let confirmed = Prompt::new(&format!(
        "Redo operation #{} ({})?",
        operation.id, operation.package
    ))
    .default_no()
    .ask(auto_yes, no_confirm)?;

    if !confirmed {
        out.print("Redo cancelled.");
        return Ok(());
    }

    tracing::info!(
        "Redoing operation {} ({}, package={})",
        operation.id,
        operation.action,
        operation.package
    );

    crate::app::workflow::redo(config, history, &operation).await?;
    let redo_id = history.record_redo(&operation)?;

    tracing::info!(
        "Successfully redid operation {} with redo operation id {}",
        operation.id,
        redo_id
    );
    out.success(format!(
        "Operation #{} redone successfully (redo op #{})",
        operation.id, redo_id
    ));

    Ok(())
}
