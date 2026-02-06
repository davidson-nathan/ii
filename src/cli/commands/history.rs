//! History command handler

use crate::core::errors::Result;
use crate::core::history::History;

/// Show operation history
pub fn cmd_history(history: &History, limit: Option<usize>) -> Result<()> {
    let operations = history.list(limit)?;
    for op in &operations {
        println!(
            "[{}] {} - {} at {}",
            op.id, op.action, op.package, op.timestamp
        );
    }

    Ok(())
}
