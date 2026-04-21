//! Git undo handler for revert and redo operations.
//!
//! This module provides undo/redo functionality specifically for git packages.
//! For new code, prefer using [`crate::app::git::update::GitUndoHandler`] directly.

use std::future::Future;
use std::pin::Pin;

use crate::app::git::update::GitUndoHandler;
use crate::app::common::undo_handler::UndoHandler;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::{Action, History, Operation};

/// Git-specific undo handler for managing git package installation reversions.
///
/// This type is re-exported from the update module for backwards compatibility.
/// New code should use [`crate::app::git::update::GitUndoHandler`] directly.
pub type UndoHandlerImpl = GitUndoHandler;

/// Create a new git undo handler with the given configuration.
///
/// This function creates a handler that can undo and redo git package operations.
/// It delegates to [`GitUndoHandler::new`] in the update module.
///
/// # Arguments
///
/// * `config` - The application configuration
///
/// # Returns
///
/// A new `GitUndoHandler` instance
pub fn create_git_undo_handler(config: &Config) -> UndoHandlerImpl {
    GitUndoHandler::new(config)
}

/// Wrapper implementation of the UndoHandler trait for GitUndoHandler.
///
/// This implements the [`UndoHandler`] trait for [`GitUndoHandler`], allowing
/// it to be used in generic contexts that expect an undo handler.
impl UndoHandler for GitUndoHandler {
    fn apply<'a>(
        &'a self,
        history: &'a mut History,
        operation: &'a Operation,
        action: Action,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + 'a>> {
        // Delegate to the inherent impl in update module
        self.apply(history, operation, action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_git_undo_handler_returns_handler() {
        let config = Config::default();
        let _handler = create_git_undo_handler(&config);
        // Just verify it creates successfully - the actual functionality
        // is tested in the update module tests
        // Note: handler.config is private, so we just verify creation doesn't panic
    }
}
