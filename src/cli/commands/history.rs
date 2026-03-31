//! History command handler

use std::collections::BTreeMap;

use crate::cli::output::Output;
use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, History};
use crate::core::source::PackageSource;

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

    out.section_header("Operation History");

    if operations.is_empty() {
        out.print("No operations recorded.");
        return Ok(());
    }

    out.blank();
    out.section_header("Recent operations");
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
        let undone = if op.undone { " [undone]" } else { "" };

        out.print(format!(
            "[#{:>4}] {:<16} {:<15} {}{}{} [{}]{}",
            op.id,
            op.timestamp.format("%Y-%m-%d %H:%M"),
            op.action,
            op.package,
            slot,
            version,
            op.source,
            undone
        ));
    }

    let mut counts = BTreeMap::new();
    for op in &operations {
        *counts.entry(op.action.as_str()).or_insert(0usize) += 1;
    }

    out.blank();
    out.section_header("Summary");
    out.print(format!("Total shown: {}", operations.len()));
    for (action, count) in counts {
        out.print(format!("{}: {}", action, count));
    }

    out.blank();
    out.print(":: Use 'ii undo <id>' to undo an operation");

    Ok(())
}
