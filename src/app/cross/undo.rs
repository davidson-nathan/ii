use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use crate::app::common::undo_handler::UndoHandler;
use crate::app::cross::{
    install::install_cross_package_direct, remove::remove_cross_package_direct,
    types::DirectInstallOptions,
};
use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, History, Operation, OperationDetails};
use crate::core::repository_service::RepositoryService;
use crate::core::source::PackageSource;

pub struct CrossUndoHandler {
    config: Config,
}

impl CrossUndoHandler {
    pub fn new(config: &Config) -> Self {
        Self {
            config: config.clone(),
        }
    }

    fn package_prefix(source: &PackageSource) -> Result<&'static str> {
        match source {
            PackageSource::CrossDeb => Ok("deb"),
            PackageSource::CrossRpm => Ok("rpm"),
            PackageSource::CrossZst => Ok("zst"),
            _ => Err(IiError::InvalidOperation(format!(
                "Unsupported source for cross undo handler: {}",
                source
            ))),
        }
    }

    fn repository_service(&self) -> Result<RepositoryService> {
        let db_conn = crate::core::db::open(&self.config.db_path)?;
        let db_arc = Arc::new(Mutex::new(db_conn));
        Ok(RepositoryService::new(Arc::clone(&db_arc)))
    }
}

impl UndoHandler for CrossUndoHandler {
    fn apply<'a>(
        &'a self,
        history: &'a mut History,
        operation: &'a Operation,
        action: Action,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + 'a>> {
        Box::pin(async move {
            let prefix = Self::package_prefix(&operation.source)?;
            let package_spec = format!("{}:{}", prefix, operation.package);

            match action {
                Action::Remove | Action::Purge => {
                    remove_cross_package_direct(&self.config, history, &package_spec, prefix).await
                }
                Action::Install
                | Action::InstallCross
                | Action::InstallSys
                | Action::InstallGit
                | Action::InstallAppImage
                | Action::InstallFlatpak => {
                    let repository_service = self.repository_service()?;
                    let git_options = crate::app::git::GitInstallOptions::default();
                    let slot = if operation.slot == "default" {
                        None
                    } else {
                        Some(operation.slot.as_str())
                    };
                    let options = DirectInstallOptions {
                        git_options: &git_options,
                        slot,
                        prompt_behavior: PromptBehavior::new(true, true),
                        component: None,      // No component on reinstall
                        link_all: false,      // No link-all on reinstall
                        create_desktop: None, // Ask interactively on reinstall
                    };
                    // Direct local-path installs record the artifact path in
                    // details.url; replay them as direct specs instead of a
                    // repository lookup that cannot resolve a path.
                    let package_spec = match &operation.details {
                        Some(OperationDetails::CrossDeb(details))
                            if !details.url.is_empty() && std::path::Path::new(&details.url).exists() =>
                        {
                            format!("{}:{}", prefix, details.url)
                        }
                        Some(OperationDetails::CrossRpm(details))
                            if !details.url.is_empty() && std::path::Path::new(&details.url).exists() =>
                        {
                            format!("{}:{}", prefix, details.url)
                        }
                        Some(OperationDetails::CrossZst(details))
                            if !details.url.is_empty() && std::path::Path::new(&details.url).exists() =>
                        {
                            format!("{}:{}", prefix, details.url)
                        }
                        _ => package_spec.clone(),
                    };
                    install_cross_package_direct(
                        &self.config,
                        history,
                        &package_spec,
                        prefix,
                        &repository_service,
                        options,
                    )
                    .await
                }
                Action::Update => Err(IiError::UnsupportedOperation(
                    "Cross-package update undo/redo is handled by the replay workflow in app::workflow::undo; this handler only serves install/remove actions.".to_string(),
                )),
                Action::Unknown(ref s) => Err(IiError::UnsupportedOperation(format!(
                    "Cannot undo unknown action '{}'",
                    s
                ))),
            }
        })
    }
}
