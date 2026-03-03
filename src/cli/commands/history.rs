//! History command handler

use crate::cli::output::Output;
use crate::core::errors::Result;
use crate::core::history::History;

/// Show operation history
pub fn cmd_history(history: &History, limit: Option<usize>) -> Result<()> {
    let out = Output::new();
    let operations = history.list(limit)?;
    for op in &operations {
        out.print(format!(
            "[{}] {} - {} at {}",
            op.id, op.action, op.package, op.timestamp
        ));
    }

    Ok(())
}
