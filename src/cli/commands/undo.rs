//! Undo command handler

use crate::cli::output::Output;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Undo an operation
pub async fn cmd_undo(config: &Config, history: &mut History, id: Option<i64>) -> Result<()> {
    let out = Output::new();
    let operation = history.get_undo_operation(id)?;
    let reverse_action = operation.action.reverse()?;

    tracing::info!(
        "Undoing operation {} ({}, package={})",
        operation.id,
        operation.action,
        operation.package
    );
    out.section_header(&format!(
        "Undoing operation #{} ({})",
        operation.id, operation.package
    ));

    crate::app::undo::execute_action(config, history, &operation, reverse_action).await?;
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
