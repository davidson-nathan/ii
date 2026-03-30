//! Redo command handler

use crate::cli::output::Output;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Redo an undone operation.
pub async fn cmd_redo(config: &Config, history: &mut History, id: Option<i64>) -> Result<()> {
    let out = Output::new();
    let operation = history.get_redo_operation(id)?;

    tracing::info!(
        "Redoing operation {} ({}, package={})",
        operation.id,
        operation.action,
        operation.package
    );
    out.section_header(&format!(
        "Redoing operation #{} ({})",
        operation.id, operation.package
    ));

    crate::app::undo::execute_action(config, history, &operation, operation.action).await?;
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
