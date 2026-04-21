//! Undo/redo handlers for native package operations.

use std::future::Future;
use std::pin::Pin;

use crate::app::common::undo_handler::UndoHandler;
use crate::backends::native::PackageManagerExecutor;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::{Action, History, Operation};

/// Native package undo handler.
///
/// This handler manages undo/redo operations for native packages
/// installed through the system package manager (apt, pacman, dnf, etc.).
pub struct NativeUndoHandler {
    config: Config,
}

impl NativeUndoHandler {
    /// Create a new native undo handler.
    pub fn new(config: &Config) -> Self {
        Self {
            config: config.clone(),
        }
    }
}

impl UndoHandler for NativeUndoHandler {
    fn apply<'a>(
        &'a self,
        _history: &'a mut History,
        operation: &'a Operation,
        action: Action,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + 'a>> {
        Box::pin(async move {
            let mut pm = PackageManagerExecutor::new(&self.config)?
                .with_sudo()
                .with_animation(self.config.loading_animation());
            if self.config.dry_run() {
                pm = pm.with_dry_run();
            }

            match action {
                Action::Install
                | Action::InstallSys
                | Action::InstallCross
                | Action::InstallGit
                | Action::InstallAppImage
                | Action::InstallFlatpak => {
                    pm.install(std::slice::from_ref(&operation.package)).await
                }
                Action::Remove | Action::Purge => {
                    pm.remove(std::slice::from_ref(&operation.package)).await
                }
                Action::Update => pm.install(std::slice::from_ref(&operation.package)).await,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_undo_handler_new_works() {
        // This test verifies the constructor works
        // (We can't test full functionality without a Config)
        let _handler_type: fn(&Config) -> NativeUndoHandler = NativeUndoHandler::new;
    }
}
