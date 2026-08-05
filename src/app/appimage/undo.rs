//! AppImage-specific undo logic.

use std::future::Future;
use std::pin::Pin;

use super::types::AppImageHandler;
use crate::app::common::undo_handler::UndoHandler;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, History, Operation, OperationDetails};

pub struct AppImageUndoHandler {
    config: Config,
}

impl AppImageUndoHandler {
    pub fn new(config: &Config) -> Self {
        Self {
            config: config.clone(),
        }
    }

    fn source_url(operation: &Operation) -> Result<String> {
        if let Some(OperationDetails::AppImage(details)) = &operation.details {
            return Ok(details.url.clone());
        }

        Err(IiError::InvalidOperation(format!(
            "Operation {} is missing AppImage source URL in details",
            operation.id
        )))
    }
}

impl UndoHandler for AppImageUndoHandler {
    fn apply<'a>(
        &'a self,
        history: &'a mut History,
        operation: &'a Operation,
        action: Action,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + 'a>> {
        Box::pin(async move {
            match action {
                Action::Remove | Action::Purge => {
                    let slot = if operation.slot == "default" {
                        None
                    } else {
                        Some(operation.slot.as_str())
                    };
                    AppImageHandler::remove_installed_slot(history, &operation.package, slot)
                }
                Action::Install
                | Action::InstallAppImage
                | Action::InstallCross
                | Action::InstallSys
                | Action::InstallGit
                | Action::InstallFlatpak => {
                    let url = Self::source_url(operation)?;
                    let slot = if operation.slot == "default" {
                        None
                    } else {
                        Some(operation.slot.as_str())
                    };
                    let handler = AppImageHandler::new(
                        &self.config,
                        crate::security::Security::is_root(),
                        self.config.dry_run(),
                    );
                    let install_result = handler.install(&url, &operation.package, slot).await?;
                    let _row_id = history.record_package(
                        "appimage",
                        &install_result.package_name,
                        &install_result.version,
                        if crate::security::Security::is_root() {
                            "system"
                        } else {
                            "user"
                        },
                        Some(&install_result.install_path),
                        Some(&install_result.launcher_path),
                        Some(&install_result.desktop_entry_path),
                        "appimage",
                        slot.unwrap_or("default"),
                    )?;
                    Ok(())
                }
                Action::Update => Err(IiError::UnsupportedOperation(
                    "AppImage update undo/redo is handled by the replay workflow in app::workflow::undo; this handler only serves install/remove actions.".to_string(),
                )),
                Action::Unknown(ref s) => Err(IiError::UnsupportedOperation(format!(
                    "Cannot undo unknown action '{}'",
                    s
                ))),
            }
        })
    }
}
