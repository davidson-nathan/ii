use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use crate::app::cross_install::git::remove_git_package;
use crate::app::cross_install::{install_cross_package_direct, DirectInstallOptions};
use crate::app::undo::UndoHandler;
use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, History, Operation, OperationDetails};
use crate::core::repository_service::RepositoryService;

pub struct GitUndoHandler {
    config: Config,
}

impl GitUndoHandler {
    pub fn new(config: &Config) -> Self {
        Self {
            config: config.clone(),
        }
    }

    fn repository_service(&self) -> Result<RepositoryService> {
        let db_conn =
            rusqlite::Connection::open(&self.config.db_path).map_err(IiError::DatabaseError)?;
        let db_arc = Arc::new(Mutex::new(db_conn));
        Ok(RepositoryService::new(Arc::clone(&db_arc)))
    }

    fn git_source_url(operation: &Operation) -> Result<String> {
        if let Some(OperationDetails::Git(details)) = &operation.details {
            return Ok(details.url.clone());
        }

        Err(IiError::InvalidOperation(format!(
            "Operation {} is missing git source URL in details",
            operation.id
        )))
    }
}

impl UndoHandler for GitUndoHandler {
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
                    remove_git_package(history, &operation.package, slot)
                }
                Action::Install
                | Action::InstallGit
                | Action::InstallCross
                | Action::InstallSys
                | Action::InstallAppImage
                | Action::InstallFlatpak => {
                    let source_url = Self::git_source_url(operation)?;
                    let package_spec = format!("git:{}", source_url);
                    let repository_service = self.repository_service()?;
                    let git_options = crate::app::cross_install::git::GitInstallOptions::default();
                    let slot = if operation.slot == "default" {
                        None
                    } else {
                        Some(operation.slot.as_str())
                    };
                    let options = DirectInstallOptions {
                        git_options: &git_options,
                        slot,
                        prompt_behavior: PromptBehavior::new(true, true),
                        component: None, // No component on reinstall
                        link_all_binaries: false, // No link-all on reinstall
                        create_desktop: None, // Ask interactively on reinstall
                    };

                    install_cross_package_direct(
                        &self.config,
                        history,
                        &package_spec,
                        "git",
                        &repository_service,
                        options,
                    )
                    .await
                }
                Action::Update => Err(IiError::UnsupportedOperation(
                    "Undo/redo for git update operations is not supported yet".to_string(),
                )),
            }
        })
    }
}
