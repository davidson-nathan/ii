//! Undo command handler

use crate::cli::output::Output;
use crate::cli::prompts::Prompt;
use crate::cli::render::history::{detail_timestamp, package_display, reverse_command};
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Undo an operation
pub async fn cmd_undo(
    config: &Config,
    history: &mut History,
    id: Option<i64>,
    auto_yes: bool,
    non_interactive: bool,
) -> Result<()> {
    let out = Output::new();
    let operation = history.get_undo_operation(id)?;

    out.blank();
    out.section_header(&format!("Undo transaction #{}?", operation.id));
    out.blank();
    out.key_value("Package", package_display(&operation));
    out.key_value("Reverse", reverse_command(&operation));
    out.key_value("Recorded", detail_timestamp(operation.timestamp));
    out.blank();
    out.print("  This creates a new history transaction.");
    out.blank();

    if non_interactive && !auto_yes {
        return Err(crate::core::errors::IiError::UnsupportedOperation(
            "Cannot prompt for confirmation in non-interactive mode. Use -y/--yes to auto-confirm."
                .to_string(),
        ));
    }

    // Ask for confirmation
    let confirmed = Prompt::new("Proceed?").default_no().ask(auto_yes, false)?;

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

    crate::app::workflow::undo(
        config,
        history,
        &operation,
        crate::cli::prompts::PromptBehavior::from_cli(auto_yes, non_interactive),
    )
    .await?;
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
