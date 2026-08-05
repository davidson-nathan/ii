//! Redo command handler

use crate::cli::output::Output;
use crate::cli::prompts::Prompt;
use crate::cli::render::history::{detail_timestamp, package_display, recorded_command};
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Redo an undone operation.
pub async fn cmd_redo(
    config: &Config,
    history: &mut History,
    id: Option<i64>,
    auto_yes: bool,
    non_interactive: bool,
) -> Result<()> {
    let out = Output::new();
    let operation = history.get_redo_operation(id)?;

    out.blank();
    out.section_header(&format!("Redo transaction #{}?", operation.id));
    out.blank();
    out.key_value("Package", package_display(&operation));
    out.key_value("Replay", recorded_command(&operation));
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
        out.print("Redo cancelled.");
        return Ok(());
    }

    tracing::info!(
        "Redoing operation {} ({}, package={})",
        operation.id,
        operation.action,
        operation.package
    );

    crate::app::workflow::redo(
        config,
        history,
        &operation,
        crate::cli::prompts::PromptBehavior::from_cli(auto_yes, non_interactive),
    )
    .await?;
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
