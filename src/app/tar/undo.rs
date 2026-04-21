//! Undo handler for tar package installations.

use std::future::Future;
use std::pin::Pin;

use crate::app::common::undo_handler::UndoHandler;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, History, Operation};

/// Undo handler for tar package installations.
pub struct TarUndoHandler {
    config: Config,
}

impl TarUndoHandler {
    /// Create a new tar undo handler.
    pub fn new(config: &Config) -> Self {
        Self {
            config: config.clone(),
        }
    }
}

impl UndoHandler for TarUndoHandler {
    fn apply<'a>(
        &'a self,
        history: &'a mut History,
        operation: &'a Operation,
        action: Action,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + 'a>> {
        Box::pin(async move {
            match action {
                Action::Remove | Action::Purge => {
                    // Reinstall the tar package
                    Self::reinstall_tar_package(&self.config, history, operation).await
                }
                Action::Install => {
                    // Remove the tar package
                    Self::remove_tar_package(&self.config, history, operation).await
                }
                _ => Err(crate::core::errors::IiError::UnsupportedOperation(format!(
                    "Undo action {:?} not supported for tar packages",
                    action
                ))),
            }
        })
    }
}

impl TarUndoHandler {
    /// Reinstall a tar package that was previously removed.
    async fn reinstall_tar_package(
        _config: &Config,
        _history: &mut History,
        _operation: &Operation,
    ) -> Result<()> {
        // Note: Tar package reinstall would require having the original tar file
        // This is a simplified implementation - in practice, you'd need to:
        // 1. Check if the tar file is still available in cache
        // 2. Re-extract it to the slot directory
        // 3. Update the database

        // For now, return an error indicating this needs to be implemented
        Err(crate::core::errors::IiError::UnsupportedOperation(
            "Tar package reinstall is not yet supported - please re-install from the original tar file".to_string(),
        ))
    }

    /// Remove a tar package that was previously installed.
    async fn remove_tar_package(
        config: &Config,
        _history: &mut History,
        operation: &Operation,
    ) -> Result<()> {
        use crate::app::tar::cleanup::SlotCleanup;
        use crate::app::tar::slot_manager::SlotManager;

        let slot_name = if operation.slot == "default" {
            &operation.package
        } else {
            &operation.slot
        };

        // Open database connections
        let db_conn1 =
            rusqlite::Connection::open(&config.db_path).map_err(IiError::DatabaseError)?;
        let db_conn2 =
            rusqlite::Connection::open(&config.db_path).map_err(IiError::DatabaseError)?;

        // Remove the slot
        let slot_manager = SlotManager::new(db_conn1);
        let cleanup = SlotCleanup::new(db_conn2);

        // Remove the installed slot (requires package_name and slot_name)
        if let Err(e) = slot_manager.remove_slot(&operation.package, slot_name) {
            return Err(IiError::IoError(std::io::Error::new(
                std::io::ErrorKind::Other,
                e.to_string(),
            )));
        }

        // Clean up any remaining files (requires package_name and slot_name)
        cleanup
            .cleanup_slot(&operation.package, slot_name)
            .map_err(|e| IiError::IoError(std::io::Error::new(std::io::ErrorKind::Other, e)))?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tar_undo_handler_creation() {
        let config = Config::new().unwrap();
        let handler = TarUndoHandler::new(&config);
        // Just verify it can be created
        assert_eq!(handler.config.root_dir, config.root_dir);
    }
}
