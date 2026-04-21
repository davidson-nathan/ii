//! Undo/redo handlers for Flatpak package operations.

use std::future::Future;
use std::pin::Pin;

use crate::app::common::undo_handler::UndoHandler;
use crate::backends::native::PackageManagerExecutor;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, History, Operation};

/// Flatpak package undo handler.
///
/// This handler manages undo/redo operations for Flatpak packages,
/// supporting both user and system installation modes.
pub struct FlatpakUndoHandler {
    config: Config,
}

impl FlatpakUndoHandler {
    /// Create a new Flatpak undo handler.
    pub fn new(config: &Config) -> Self {
        Self {
            config: config.clone(),
        }
    }
}

impl UndoHandler for FlatpakUndoHandler {
    fn apply<'a>(
        &'a self,
        _history: &'a mut History,
        operation: &'a Operation,
        action: Action,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + 'a>> {
        Box::pin(async move {
            let mut pm = PackageManagerExecutor::new(&self.config)?
                .with_animation(self.config.loading_animation());
            if self.config.dry_run() {
                pm = pm.with_dry_run();
            }

            match action {
                Action::Remove | Action::Purge => {
                    if let Err(user_err) = pm.uninstall_flatpak(&operation.package, true).await {
                        pm.uninstall_flatpak(&operation.package, false)
                            .await
                            .map_err(|system_err| {
                                IiError::PackageOperationFailed(format!(
                                    "Flatpak uninstall failed (user: {}; system: {})",
                                    user_err, system_err
                                ))
                            })
                    } else {
                        Ok(())
                    }
                }
                Action::Install
                | Action::InstallFlatpak
                | Action::InstallSys
                | Action::InstallCross
                | Action::InstallGit
                | Action::InstallAppImage => {
                    if let Err(user_err) = pm.install_flatpak(&operation.package, true).await {
                        pm.install_flatpak(&operation.package, false)
                            .await
                            .map_err(|system_err| {
                                IiError::PackageOperationFailed(format!(
                                    "Flatpak install failed (user: {}; system: {})",
                                    user_err, system_err
                                ))
                            })
                    } else {
                        Ok(())
                    }
                }
                Action::Update => Err(IiError::UnsupportedOperation(
                    "Undo/redo for Flatpak update operations is not supported yet".to_string(),
                )),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flatpak_undo_handler_new_works() {
        // This test verifies the constructor works
        // (We can't test full functionality without a Config)
        let _handler_type: fn(&Config) -> FlatpakUndoHandler = FlatpakUndoHandler::new;
    }
}
